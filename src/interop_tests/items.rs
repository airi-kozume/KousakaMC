//! Multiplayer trajectories, pickup and interactions between loose entities and blocks.
use super::*;

#[tokio::test]
async fn loose_items_survive_restart_and_chest_destruction_and_reach_one_inventory() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut donor = Peer::join(game.addr, "Donor").await?;
        let mut receiver = Peer::join(game.addr, "Carrier").await?;
        receiver.travel([14.5, 4., 8.5], false).await?;
        let diamond = (264, 1, 0);
        donor.select(264, 0).await?;
        donor
            .socket
            .write_all(&[0x0e, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])
            .await?;
        donor.packet(0x67).await?;
        assert_eq!(donor.socket.read_u8().await?, 0);
        assert_eq!(donor.socket.read_i16().await?, 36);
        assert_eq!(donor.socket.read_i16().await?, -1);
        donor.travel([5.5, 4., 8.5], false).await?;
        let first = donor.spawned_item(diamond).await?;
        assert_eq!(receiver.spawned_item(diamond).await?.0, first.0);
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut donor = Peer::join(game.addr, "Donor").await?;
        let mut receiver = Peer::join(game.addr, "Carrier").await?;
        let mut watch = Peer::join(game.addr, "Watcher").await?;
        watch.travel([5.5, 4., 8.5], false).await?;
        let item = donor.spawned_item(diamond).await?;
        assert!(item.1[2] >= first.1[2]);
        assert_eq!(receiver.spawned_item(diamond).await?.0, item.0);
        assert_eq!(watch.spawned_item(diamond).await?.0, item.0);
        tokio::time::sleep(Duration::from_millis(2200)).await;
        watch.fence().await?;
        let landing = watch.movement[&item.0];
        assert_eq!(landing[1], 132);
        receiver
            .travel(
                [landing[0] as f64 / 32., 4., landing[2] as f64 / 32.],
                false,
            )
            .await?;
        let actor = receiver.entity;
        for p in [&mut donor, &mut receiver, &mut watch] {
            p.collected(item.0, actor).await?;
        }
        receiver.packet(0x68).await?;
        assert_eq!(receiver.contents(0).await?[41], Some(diamond));
        receiver.travel([10.5, 4., 9.5], false).await?;
        receiver.select(54, 0).await?;
        receiver.use_face(10, 3, 9, 1).await?;
        for p in [&mut receiver, &mut donor, &mut watch] {
            p.expect_change([10, 4, 9], 54, 2).await?;
        }
        let (w, _) = receiver.open_container([10, 4, 9], 0, 27).await?;
        assert_eq!(
            receiver.click(w, 59, 1, Some(diamond), false).await?.2,
            Some(diamond)
        );
        assert!(receiver.click(w, 0, 2, None, false).await?.0);
        receiver.socket.write_all(&[0x65, w]).await?;
        receiver.dig(10, 4, 9).await?;
        for p in [&mut receiver, &mut donor, &mut watch] {
            p.expect_change([10, 4, 9], 0, 0).await?;
        }
        receiver.travel([14.5, 4., 9.5], false).await?;
        let freed = watch.spawned_item(diamond).await?;
        assert_eq!((freed.1[0], freed.1[2]), (336, 304));
        assert!((132..=136).contains(&freed.1[1]));
        assert_eq!(donor.spawned_item(diamond).await?.0, freed.0);
        assert_eq!(receiver.spawned_item(diamond).await?.0, freed.0);
        donor.travel([10.5, 4., 9.5], false).await?;
        let actor = donor.entity;
        for p in [&mut donor, &mut receiver, &mut watch] {
            p.collected(freed.0, actor).await?;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let donor = Peer::join(game.addr, "Donor").await?;
        assert_eq!(donor.hotbar, 264);
        let mut receiver = Peer::join(game.addr, "Carrier").await?;
        assert!(receiver.click(0, 41, 1, None, false).await?.0);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn thrown_stack_crosses_region_in_flight_then_lands_and_is_collected() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut thrower = Peer::join(game.addr, "Pitcher").await?;
        let mut watch = Peer::join(game.addr, "Umpire").await?;
        thrower.travel([8.5, 14., -1.5], true).await?;
        thrower.travel([8.5, 24., -1.5], true).await?;
        watch.travel([12.5, 14., -0.5], true).await?;
        watch.travel([12.5, 24., -0.5], true).await?;
        watch.fence().await?;
        thrower.select(264, 0).await?;
        thrower
            .socket
            .write_all(&[14, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])
            .await?;
        let stack = (264, 1, 0);
        let shot = watch.spawned_item(stack).await?;
        let actor = thrower.spawned_item(stack).await?;
        assert_eq!(shot.0, actor.0);
        for peer in [&watch, &thrower] {
            assert!(peer.drop_velocity[&shot.0][2] > 25);
        }
        assert!((24 * 32..26 * 32).contains(&shot.1[1]));
        game.stop().await?;

        let game = Running::start(dir.path()).await?;
        let mut watch = Peer::join(game.addr, "Umpire").await?;
        let mut thrower = Peer::join(game.addr, "Pitcher").await?;
        let item = watch.spawned_item(stack).await?;
        assert_eq!(item.0, thrower.spawned_item(stack).await?.0);
        assert!(item.1[1] > 20 * 32);
        tokio::time::sleep(Duration::from_millis(4500)).await;
        for peer in [&mut watch, &mut thrower] {
            peer.fence().await?;
        }
        let landing = watch.movement[&item.0];
        assert_eq!(thrower.movement[&item.0], landing);
        assert_eq!(landing[1], 4 * 32 + 4);
        assert!(landing[2] > 0);
        game.stop().await?;

        let game = Running::start(dir.path()).await?;
        let mut watch = Peer::join(game.addr, "Umpire").await?;
        let saved = watch.spawned_item(stack).await?;
        assert_eq!(saved.1, landing);
        assert_eq!(watch.drop_velocity[&saved.0], [0; 3]);
        let mut visitor = Peer::join(game.addr, "Outfielder").await?;
        visitor
            .travel(
                [landing[0] as f64 / 32., 4., landing[2] as f64 / 32.],
                false,
            )
            .await?;
        assert_eq!(visitor.spawned_item(stack).await?, saved);
        let id = visitor.entity;
        watch.collected(saved.0, id).await?;
        visitor.collected(saved.0, id).await?;
        visitor.packet(0x68).await?;
        assert!(visitor.contents(0).await?.contains(&Some(stack)));
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_thrown_diamond_holds_a_wooden_plate_and_pigs_operate_stone() -> Result<()> {
    timeout(Duration::from_secs(23), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Keeper").await?;
        let mut b = Peer::join(game.addr, "Farmhand").await?;
        a.select(264, 0).await?;
        a.socket
            .write_all(&[14, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])
            .await?;
        let item = b.spawned_item((264, 1, 0)).await?;
        a.spawned_item((264, 1, 0)).await?;
        tokio::time::sleep(Duration::from_millis(2150)).await;
        b.fence().await?;
        let landing = b.movement[&item.0];
        let x = landing[0].div_euclid(32);
        let z = landing[2].div_euclid(32);
        assert_eq!(landing[1], 132);
        for player in [&mut a, &mut b] {
            player
                .travel([x as f64 + 3.5, 4., z as f64 + 0.5], false)
                .await?;
        }
        let p = [x, 4, z];
        let door = [x + 1, 4, z];
        a.select(330, 0).await?;
        a.use_face(x + 1, 3, z, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change(door, 71, 1).await?;
        }
        a.select(70, 0).await?;
        a.use_face(x, 3, z, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change(p, 70, 0).await?;
        }
        tokio::time::sleep(Duration::from_millis(1050)).await;
        let guest = Peer::join(game.addr, "Inspector").await?;
        assert_eq!((guest.at(x, 4, z).meta, guest.at(x + 1, 4, z).meta), (0, 1));
        a.dig(x, 4, z).await?;
        a.expect_change(p, 0, 0).await?;
        a.select(72, 0).await?;
        a.use_face(x, 3, z, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change(p, 72, 0).await?;
            peer.expect_change(p, 72, 1).await?;
            peer.expect_change(door, 71, 5).await?;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut b = Peer::join(game.addr, "Farmhand").await?;
        let mut a = Peer::join(game.addr, "Keeper").await?;
        assert_eq!((a.at(x, 4, z).meta, a.at(x + 1, 4, z).meta), (1, 5));
        let saved = b.spawned_item((264, 1, 0)).await?;
        b.travel([x as f64 + 0.5, 4., z as f64 + 0.5], false)
            .await?;
        b.collected(saved.0, b.entity).await?;
        b.travel([x as f64 + 3.5, 4., z as f64 + 0.5], false)
            .await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change(p, 72, 0).await?;
            peer.expect_change(door, 71, 1).await?;
        }
        a.dig(x, 4, z).await?;
        a.expect_change(p, 0, 0).await?;
        // A pig stands over the plate while both people remain outside the sensor.
        a.select(383, 90).await?;
        a.use_face(x, 3, z, 1).await?;
        let pig = b.mob().await?;
        a.select(70, 0).await?;
        a.use_face(x, 3, z, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change(p, 70, 0).await?;
            peer.expect_change(p, 70, 1).await?;
            peer.expect_change(door, 71, 5).await?;
        }
        // A closer empty-handed keeper would prevent the farmer's wheat lure.
        a.travel([x as f64 - 5.5, 4., z as f64 + 6.5], false)
            .await?;
        b.select(296, 0).await?;
        b.travel([x as f64 + 3.5, 4., z as f64 - 5.5], false)
            .await?;
        b.east_of(pig.id, (x + 1) * 32).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change(p, 70, 0).await?;
            peer.expect_change(door, 71, 1).await?;
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_pig_can_walk_clear_when_a_plate_releases_the_door_across_its_flank() -> Result<()> {
    use environment::{p, supplies};
    timeout(Duration::from_secs(8), async {
        let dir = tempfile::tempdir()?;
        // Recorded on tick 43 of the thrown-diamond plate scenario. The
        // pig is north of the plate trigger but its flank still overlaps
        // the north edge of the closing door by just over 0.08 block.
        let origin = [8.91152663120695, 4., 11.63052768527113];
        encounters::seed_entities(dir.path(), vec![encounters::native_mob("Pig", origin, &[])])?;
        {
            let mut world = crate::world::World::open(dir.path())?;
            world.fixture_blocks(&[
                (p(8, 4, 12), 70, 0),
                (p(9, 4, 12), 71, 1),
                (p(9, 5, 12), 71, 8),
            ])?;
            supplies(&world, "farmhand", [11.5, 4., 6.5], &[])?;
            supplies(&world, "keeper", [2.5, 4., 18.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Farmhand").await?;
        let mut b = Peer::join(game.addr, "Keeper").await?;
        let pig = a.mob().await?;
        assert_eq!(b.mob().await?.id, pig.id);
        assert_eq!(pig.pos, origin.map(|n| (n * 32.).floor() as i32));
        a.select(296, 0).await?;
        for peer in [&mut a, &mut b] {
            peer.mob_position(pig.id, |pos| pos[0] >= 9 * 32 && pos[2] < 11 * 32)
                .await?;
            assert!(!peer.queued_change([9, 4, 12], 71));
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn delayed_observer_sees_sheared_fern_before_collection() -> Result<()> {
    timeout(Duration::from_secs(12), async {
        let dir = tempfile::tempdir()?;
        {
            let mut world =
                crate::world::World::open_mode(dir.path(), Some(crate::config::Mode::Survival))?;
            world.fixture_blocks(&[(environment::p(8, 4, 8), 31, 2)])?;
            environment::supplies(&world, "forager", [8.5, 4., 8.5], &[(359, 1, 0)])?;
            environment::supplies(&world, "logger", [11.5, 4., 8.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Forager").await?;
        let mut b = Peer::join(game.addr, "Logger").await?;
        environment::held(&mut a, 0, 359, 0).await?;
        game.state.upgrade().unwrap().pause_ground_updates(b.entity);
        b.fence().await?;
        a.dig(8, 4, 8).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([8, 4, 8], 0, 0).await?;
        }
        let fern = (31, 1, 2);
        let spawn = a.spawned_item(fern).await?;
        a.collected(spawn.0, a.entity).await?;
        b.collected(spawn.0, a.entity).await?;
        assert!(b.saw_drop(31), "observer collected an unknown entity");
        assert_eq!(b.spawned_item(fern).await?, spawn);
        game.state.upgrade().unwrap().pause_ground_updates(0);
        tokio::time::sleep(Duration::from_millis(400)).await;
        b.fence().await?;
        assert!(!b.saw_drop(31));
        game.stop().await
    })
    .await?
}
