//! Original fishing float object data is zero. Verify launch and ownership with separate peers.
use super::{
    environment::{held, p, supplies},
    *,
};
use crate::{config::Mode, world::World};

async fn cast(a: &mut Peer, b: &mut Peer, pitch: f32) -> Result<i32> {
    let mut look = vec![12];
    look.extend(0f32.to_be_bytes());
    look.extend(pitch.to_be_bytes());
    look.push(1);
    a.socket.write_all(&look).await?;
    a.use_face(-1, 255, -1, 255).await?;
    let origin = [a.pos[0] - 0.16, a.pos[1] + 1.52, a.pos[2]].map(|v| (v * 32.).floor() as i32);
    eprintln!("angler {} casting at {origin:?}", a.entity);
    let obj = a.object_at(90, origin).await?;
    assert_eq!(obj.owner, 0);
    assert_eq!(obj, b.object_at(90, origin).await?);
    assert!(obj.motion.is_none());
    let speed = a.velocity(obj.id).await?;
    assert_eq!(speed, b.velocity(obj.id).await?);
    let launch = 1.5 * 8000.;
    for (v, expected) in
        speed
            .into_iter()
            .zip([0., -pitch.to_radians().sin(), pitch.to_radians().cos()])
    {
        assert!((f32::from(v) - launch * expected).abs() < 240.);
    }
    b.animation(a.entity, 1).await?;
    eprintln!(
        "observer {} confirmed float {} and velocity {speed:?}",
        b.entity, obj.id
    );
    Ok(obj.id)
}

async fn reel(a: &mut Peer, b: &mut Peer, id: i32) -> Result<()> {
    a.use_face(-1, 255, -1, 255).await?;
    a.wait_destroyed(id).await?;
    b.wait_destroyed(id).await?;
    b.animation(a.entity, 1).await
}

#[tokio::test]
async fn anglers_craft_both_rods_share_a_snag_and_reconnect() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        {
            let mut world = World::open_mode(dir, Some(Mode::Survival))?;
            world.fixture_blocks(&[(p(6, 4, 7), 58, 0)])?;
            supplies(
                &world,
                "angler",
                [8.5, 4., 8.5],
                &[(280, 6, 0), (287, 4, 0)],
            )?;
            supplies(&world, "watcher", [10.5, 4., 8.5], &[])?;
        }
        let game = Running::start(dir).await?;
        let mut a = Peer::join(game.addr, "Angler").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        let (w, _) = a.open_container([6, 4, 7], 1, 9).await?;
        let mut seq = 0;
        for (hand, cells) in [[3, 5, 7, 6, 9], [1, 5, 9, 4, 7]].into_iter().enumerate() {
            let mut actions = vec![];
            for (slot, id, indices) in [(37, 280, &cells[..3]), (38, 287, &cells[3..])] {
                actions.push((
                    slot,
                    Some((id, ((2 - hand) * indices.len()) as i8, 0)),
                    false,
                ));
                for &cell in indices {
                    actions.push((cell, None, true));
                }
                if hand == 0 {
                    actions.push((slot, None, false));
                }
            }
            actions.push((0, Some((346, 1, 0)), false));
            actions.push((45 - hand as i16, None, false));
            for (slot, stack, right) in actions {
                seq += 1;
                assert!(a.click(w, slot, seq, stack, right).await?.0);
            }
        }
        a.socket.write_all(&[0x65, w]).await?;
        held(&mut a, 8, 346, 0).await?;
        let id = cast(&mut a, &mut b, 0.).await?;
        let landing = a.mob_position(id, |pos| pos[1] <= 140).await?;
        assert_eq!(landing, b.mob_position(id, |pos| pos[1] <= 140).await?);
        assert!((560..=685).contains(&landing[2]));
        tokio::time::sleep(Duration::from_millis(190)).await;
        reel(&mut a, &mut b, id).await?;
        b.equipped(a.entity, 0, (346, 2)).await?;
        let airborne = cast(&mut a, &mut b, -50.).await?;
        reel(&mut a, &mut b, airborne).await?;
        let id = cast(&mut a, &mut b, 60.).await?;
        held(&mut a, 7, 346, 0).await?;
        tokio::time::sleep(Duration::from_millis(400)).await;
        let mut late = Peer::join(game.addr, "Late").await?;
        let spot = late.object(90, 0).await?;
        assert_eq!(spot.id, id);
        assert!(spot.pos[1] < 176);
        drop(a);
        b.wait_destroyed(id).await?;
        late.wait_destroyed(id).await?;
        game.stop().await?;
        let game = Running::start(dir).await?;
        let mut a = Peer::join(game.addr, "Angler").await?;
        a.fence().await?;
        assert_eq!(a.initial_inventory[44], Some((346, 1, 2)));
        assert_eq!(a.initial_inventory[43], Some((346, 1, 0)));
        assert!(a.objects.iter().all(|obj| obj.kind != 90));
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn each_angler_has_a_float_and_switching_away_cancels_only_their_cast() -> Result<()> {
    timeout(Duration::from_secs(16), async {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        {
            let mut w = World::open_mode(dir, Some(Mode::Survival))?;
            let mut pond = vec![];
            for x in 6..=13 {
                for z in 9..=30 {
                    for y in 2..=3 {
                        pond.push((p(x, y, z), 9, 0));
                    }
                }
            }
            w.fixture_blocks(&pond)?;
            supplies(&w, "angler", [8.5, 4., 8.5], &[(346, 1, 0)])?;
            supplies(&w, "watcher", [10.5, 4., 8.5], &[(346, 1, 0)])?;
        }
        let game = Running::start(dir).await?;
        let mut a = Peer::join(game.addr, "Angler").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        held(&mut a, 0, 346, 0).await?;
        held(&mut b, 0, 346, 0).await?;
        game.state.upgrade().unwrap().seed_fishing(12529);
        let first = cast(&mut a, &mut b, 0.).await?;
        let second = cast(&mut b, &mut a, 25.).await?;
        assert_ne!(first, second);
        let underwater = |pos: [i32; 3]| pos[1] < 124;
        for (peer, id) in [(&mut a, first), (&mut b, second)] {
            let low = peer.mob_position(id, underwater).await?;
            assert!(low[1] > 64);
            let up = peer
                .mob_position(id, |pos| pos[2] > low[2] && pos[1] >= 120)
                .await?;
            assert!((120..=134).contains(&up[1]));
        }
        held(&mut a, 1, -1, 0).await?;
        eprintln!("switched away from {first}");
        a.wait_destroyed(first).await?;
        b.wait_destroyed(first).await?;
        assert!(!b.removed.contains(&second));
        reel(&mut b, &mut a, second).await?;
        game.stop().await?;
        let w = World::open(dir)?;
        for player in ["angler", "watcher"] {
            assert_eq!(
                w.player(player)?.unwrap().1.slots[36]
                    .as_ref()
                    .unwrap()
                    .damage,
                0
            );
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn crossing_a_nether_portal_retires_the_overworld_float() -> Result<()> {
    timeout(Duration::from_secs(45), async {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        {
            let mut w = World::open_mode(dir, Some(Mode::Survival))?;
            let mut gate = vec![];
            for x in 7..=10 {
                for y in 4..=8 {
                    gate.push((
                        p(x, y, 10),
                        if x == 7 || x == 10 || y == 4 || y == 8 {
                            49
                        } else {
                            90
                        },
                        0,
                    ));
                }
            }
            w.fixture_blocks(&gate)?;
            supplies(&w, "angler", [8.5, 4., 8.5], &[(346, 1, 0)])?;
            supplies(&w, "watcher", [10.5, 4., 8.5], &[])?;
        }
        let game = Running::start(dir).await?;
        let mut a = Peer::join(game.addr, "Angler").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        held(&mut a, 0, 346, 0).await?;
        let id = cast(&mut a, &mut b, 60.).await?;
        a.step([8.5, 5., 10.5], true).await?;
        a.arrive(-1, "flat").await?;
        b.wait_destroyed(id).await?;
        a.fence().await?;
        assert!(a.objects.iter().all(|obj| obj.kind != 90));
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_visible_dip_yields_one_raw_fish_only_if_reeled_in_time() -> Result<()> {
    timeout(Duration::from_secs(24), async {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        {
            let mut world = World::open_mode(dir, Some(Mode::Survival))?;
            let mut pond = vec![];
            for x in 6..=13 {
                for z in 9..=30 {
                    for y in 2..=3 {
                        pond.push((p(x, y, z), 9, 0));
                    }
                }
            }
            world.fixture_blocks(&pond)?;
            supplies(&world, "angler", [8.5, 4., 8.5], &[(346, 1, 0)])?;
            supplies(&world, "watcher", [10.5, 4., 8.5], &[])?;
        }
        let game = Running::start(dir).await?;
        let mut a = Peer::join(game.addr, "Angler").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        held(&mut a, 0, 346, 0).await?;
        for missed in [true, false] {
            // The 40th submerged tick starts a 24-tick bite.
            game.state.upgrade().unwrap().seed_fishing(12836);
            let id = cast(&mut a, &mut b, 0.).await?;
            for peer in [&mut a, &mut b] {
                peer.mob_position(id, |pos| pos[2] > 690 && pos[1] >= 121)
                    .await?;
                peer.mob_position(id, |pos| pos[1] < 118).await?;
            }
            if missed {
                tokio::time::sleep(Duration::from_millis(1500)).await;
                reel(&mut a, &mut b, id).await?;
                b.fence().await?;
                assert!(!b.saw_drop(349));
            } else {
                reel(&mut a, &mut b, id).await?;
                let (fish, pos) = a.spawned_item((349, 1, 0)).await?;
                assert_eq!(b.spawned_item((349, 1, 0)).await?, (fish, pos));
                assert!(pos[2] > 690 && pos[1] < 124);
                let speed = a.velocity(fish).await?;
                assert_eq!(speed, b.velocity(fish).await?);
                // Recover the long-cast velocity from a signed byte that wrapped.
                assert_eq!(a.drop_velocity[&fish], b.drop_velocity[&fish]);
                assert!(a.drop_velocity[&fish][2] > 0);
                assert!(speed[2] < -10000 && (2000..3400).contains(&speed[1]));
                assert!((i32::from(speed[2]) - (272 - pos[2]) * 25).abs() <= 26);
                b.equipped(a.entity, 0, (346, 1)).await?;
                a.collected(fish, a.entity).await?;
                b.collected(fish, a.entity).await?;
                let last = b.movement[&fish];
                assert!(last[2] < pos[2] && last[1] > pos[1]);
                assert!(b.orbs.is_empty());
            }
        }
        game.stop().await?;
        let game = Running::start(dir).await?;
        let late = Peer::join(game.addr, "Angler").await?;
        assert_eq!(late.initial_inventory[36], Some((346, 1, 1)));
        assert_eq!(late.initial_inventory[37], Some((349, 1, 0)));
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn the_line_passes_through_a_player_then_tugs_a_one_hp_pig() -> Result<()> {
    use fastnbt::Value;
    timeout(Duration::from_secs(18), async {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        encounters::seed_entities(
            dir,
            vec![encounters::native_mob(
                "Pig",
                [8.5, 4., 12.5],
                &[("Health", Value::Short(1)), ("OnGround", Value::Byte(1))],
            )],
        )?;
        {
            let mut world = World::open_mode(dir, Some(Mode::Survival))?;
            let mut pen = vec![];
            for y in [4, 5] {
                for (x, z) in [(7, 12), (9, 12), (8, 13)] {
                    pen.push((p(x, y, z), 1, 0));
                }
            }
            world.fixture_blocks(&pen)?;
            supplies(&world, "angler", [8.5, 4., 8.5], &[(346, 1, 0)])?;
            supplies(&world, "watcher", [8.5, 4., 11.5], &[])?;
        }
        let game = Running::configured(dir, &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Angler").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        let pig = a.mob().await?.id;
        assert_eq!(b.mob().await?.id, pig);
        held(&mut a, 0, 346, 0).await?;
        let id = cast(&mut a, &mut b, 10.).await?;
        for peer in [&mut a, &mut b] {
            peer.status(pig, 2).await?;
            let push = peer.velocity(pig).await?;
            assert!(push[1] > 0 && push[2] > 0, "{push:?}");
            let point = peer.mob_position(id, |pos| pos[2] >= 395).await?;
            assert!((144..=184).contains(&point[1]), "{point:?}");
        }
        eprintln!("Hooked pig {pig} behind player {}", b.entity);
        reel(&mut a, &mut b, id).await?;
        b.equipped(a.entity, 0, (346, 3)).await?;
        let player = b.entity;
        for peer in [&mut a, &mut b] {
            assert!(!peer.statuses.contains(&(player, 2)));
            assert!(!peer.statuses.contains(&(pig, 3)));
            let pull = peer.mob_position(pig, |pos| pos[2] < 395).await?;
            eprintln!("Observer {} saw pig at {pull:?}", peer.entity);
        }
        game.stop().await?;
        let game = Running::start(dir).await?;
        let mut a = Peer::join(game.addr, "Angler").await?;
        assert_eq!(a.initial_inventory[36], Some((346, 1, 3)));
        assert_eq!(a.mob().await?.kind, 90);
        game.stop().await
    })
    .await?
}
