//! Build and prime TNT over TCP. Follow the flying entity, explosion and saved crater.
use super::*;
use crate::{config::Mode, world::World};
use environment::{held, p, supplies};

#[tokio::test]
async fn two_miners_salvage_unlit_tnt_light_a_second_block_and_compare_the_blast() -> Result<()> {
    timeout(Duration::from_secs(23), async {
        let dir = tempfile::tempdir()?;
        {
            let world = World::open_mode(dir.path(), Some(Mode::Survival))?;
            supplies(&world, "miner", [13.5, 4., 8.5], &[(259, 1, 0), (46, 2, 0)])?;
            supplies(&world, "lookout", [15.5, 4., 15.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Miner").await?;
        let mut b = Peer::join(game.addr, "Lookout").await?;
        let cell = [15, 4, 9];
        held(&mut a, 1, 46, 0).await?;
        a.use_face(15, 3, 9, 1).await?;
        b.expect_change(cell, 46, 0).await?;
        a.dig(15, 4, 9).await?;
        b.expect_change(cell, 0, 0).await?;
        assert_eq!(
            a.spawned_item((46, 1, 0)).await?.0,
            b.spawned_item((46, 1, 0)).await?.0
        );
        a.use_face(15, 3, 9, 1).await?;
        b.expect_change(cell, 46, 0).await?;
        held(&mut a, 0, 259, 0).await?;
        a.use_face(15, 4, 9, 1).await?;
        let shot = b.object_at(50, [496, 144, 304]).await?;
        assert_eq!(a.object(50, 0).await?, shot);
        let v = b.velocity(shot.id).await?;
        assert_eq!(v[1], 1600);
        assert!((150.0..=161.).contains(&f64::from(v[0]).hypot(f64::from(v[2]))));
        assert_eq!(a.velocity(shot.id).await?, v);
        a.travel([5.5, 4., 9.5], false).await?;
        let t = std::time::Instant::now();
        let c = Peer::join(game.addr, "Witness").await?;
        let mut c = c;
        assert_eq!(c.object(50, 0).await?.id, shot.id);
        let blast = b.blast().await?;
        assert!((Duration::from_millis(3550)..Duration::from_millis(4900)).contains(&t.elapsed()));
        assert_eq!(blast, a.blast().await?);
        assert_eq!(blast, c.blast().await?);
        assert_eq!(blast.radius, 4.);
        assert!((blast.center[1] - 4.49).abs() < 0.005);
        assert!(blast.cells.len() > 80);
        for peer in [&mut a, &mut b, &mut c] {
            peer.wait_destroyed(shot.id).await?;
        }
        b.fence().await?;
        assert!(matches!(b.vitals.unwrap().0, 1..=19));
        a.fence().await?;
        assert_eq!(a.vitals.unwrap().0, 20);
        game.stop().await?;
        let mut world = World::open(dir.path())?;
        world.load((0, 0))?;
        assert_eq!(world.block(p(15, 3, 9)).0, 0);
        assert_eq!(
            world.player("miner")?.unwrap().1.slots[36]
                .as_ref()
                .unwrap()
                .damage,
            0
        );
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn builders_craft_tnt_trigger_a_chain_across_a_chunk_border_and_restart_mid_fuse()
-> Result<()> {
    timeout(Duration::from_secs(24), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Observer").await?;
        a.travel([15.5, 4., 7.5], false).await?;
        b.travel([17.5, 4., 7.5], false).await?;
        a.select(58, 0).await?;
        a.use_face(15, 3, 6, 1).await?;
        b.expect_change([15, 4, 6], 58, 0).await?;
        redstone::craft(&mut a, &[(289, &[1, 3, 5, 7, 9]), (12, &[2, 4, 6, 8])], 46).await?;
        for x in 15..18 {
            a.use_face(x, 3, 10, 1).await?;
            b.expect_change([x, 4, 10], 46, 0).await?;
        }
        a.select(69, 0).await?;
        a.use_face(15, 3, 9, 1).await?;
        b.change_at([15, 4, 9], 69).await?;
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_TNT_YARD") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        b.use_face(15, 4, 9, 1).await?;
        let shot = b.object_at(50, [496, 144, 336]).await?;
        assert_eq!(a.object(50, 0).await?, shot);
        tokio::time::sleep(Duration::from_millis(710)).await;
        game.stop().await?;
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_PRIMED") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Observer").await?;
        for peer in [&mut a, &mut b] {
            assert_eq!(
                (
                    peer.at(15, 4, 10).id,
                    peer.at(16, 4, 10).id,
                    peer.at(17, 4, 10).id
                ),
                (0, 46, 46)
            );
            peer.object(50, 0).await?;
        }
        let start = std::time::Instant::now();
        let first = b.blast().await?;
        assert_eq!(first, a.blast().await?);
        assert!((Duration::from_secs(2)..Duration::from_millis(3875)).contains(&start.elapsed()));
        let start = std::time::Instant::now();
        for x in [16, 17] {
            let fixed = [32 * x + 16, 144, 336];
            assert_eq!(a.object_at(50, fixed).await?, b.object_at(50, fixed).await?);
        }
        for _ in 0..2 {
            let blast = b.blast().await?;
            assert_eq!(blast.radius, 4.);
            assert_eq!(blast, a.blast().await?);
        }
        assert!(start.elapsed() < Duration::from_millis(1980));
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        a.fence().await?;
        for x in 15..18 {
            assert_eq!(a.at(x, 4, 10).id, 0);
        }
        assert!(a.objects.iter().all(|o| o.kind != 50));
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_submerged_charge_explodes_without_opening_the_floor_under_the_swimmers() -> Result<()> {
    timeout(Duration::from_secs(19), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Diver").await?;
        let mut b = Peer::join(game.addr, "Swimmer").await?;
        a.travel([9.5, 4., 7.5], false).await?;
        b.travel([11.5, 4., 7.5], false).await?;
        a.select(46, 0).await?;
        a.use_face(9, 3, 9, 1).await?;
        b.expect_change([9, 4, 9], 46, 0).await?;
        a.select(9, 0).await?;
        a.use_face(9, 4, 9, 1).await?;
        b.expect_change([9, 5, 9], 9, 0).await?;
        a.select(259, 0).await?;
        a.use_face(9, 4, 9, 1).await?;
        let t = b.object(50, 0).await?;
        assert_eq!(a.object(50, 0).await?, t);
        let blast = a.blast().await?;
        assert_eq!(blast, b.blast().await?);
        assert_eq!(blast.radius, 4.);
        assert!(
            blast.cells.is_empty(),
            "underwater blast {:?} changed {} cells",
            blast.center,
            blast.cells.len()
        );
        for p in [&mut a, &mut b] {
            p.wait_destroyed(t.id).await?;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let a = Peer::join(game.addr, "Diver").await?;
        assert_eq!(a.at(9, 3, 9).id, 2);
        assert!(matches!(a.at(9, 4, 9).id, 8 | 9));
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn players_open_a_native_primed_tnt_save_and_watch_its_remaining_fuse() -> Result<()> {
    use fastnbt::Value;
    timeout(Duration::from_secs(17), async {
        let temp = tempfile::tempdir()?;
        let dir = temp.path().join("native");
        let origin = if let Some(path) = std::env::var_os("KOUSAKA_QA_ORIGINAL_TNT") {
            export_region_fixture(Path::new(&path), &dir)?;
            1032
        } else {
            std::fs::create_dir(&dir)?;
            encounters::seed_entities(
                &dir,
                vec![encounters::native_mob(
                    "PrimedTnt",
                    [8.4829634196278, 4.82902293044361, 8.3871207830146],
                    &[
                        (
                            "Motion",
                            Value::List(
                                [-0.0026440155, -0.046580444, -0.017518445]
                                    .map(Value::Double)
                                    .to_vec(),
                            ),
                        ),
                        ("Fuse", Value::Byte(74)),
                        ("OnGround", Value::Byte(0)),
                    ],
                )],
            )?;
            8
        };
        {
            let w = World::open(&dir)?;
            for (name, dx) in [("ranger", 2.5), ("surveyor", 3.5)] {
                supplies(
                    &w,
                    name,
                    [f64::from(origin) + dx, 4., f64::from(origin) - 1.5],
                    &[],
                )?;
            }
        }
        let game = Running::start(&dir).await?;
        let mut a = Peer::join(game.addr, "Ranger").await?;
        let mut b = Peer::join(game.addr, "Surveyor").await?;
        let charge = a.object(50, 0).await?;
        assert_eq!(charge.id, b.object(50, 0).await?.id);
        let start = std::time::Instant::now();
        let blast = b.blast().await?;
        assert_eq!(blast, a.blast().await?);
        assert!((Duration::from_millis(2850)..Duration::from_secs(4)).contains(&start.elapsed()));
        assert_eq!(blast.radius, 4.);
        assert!((blast.center[1] - 4.49).abs() < 0.001);
        assert!((blast.center[0] - f64::from(origin) - 0.47).abs() < 0.025);
        assert!((blast.center[2] - f64::from(origin) - 0.30).abs() < 0.025);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_flame_arrow_lodges_in_unprimed_tnt_and_both_players_find_it_after_restart() -> Result<()>
{
    timeout(Duration::from_secs(16), async {
        let temp = tempfile::tempdir()?;
        {
            let mut world = World::open_mode(temp.path(), Some(Mode::Survival))?;
            world.fixture_blocks(&[(p(9, 4, 9), 46, 0)])?;
            enchanted_tools::equip(
                &world,
                "archer",
                [9.5, 4., 4.5],
                vec![
                    enchanted_tools::tool(261, &[(50, 1)])?,
                    crate::inventory::Item::new(262, 1, 0),
                ],
            )?;
            supplies(&world, "spotter", [11.5, 4., 7.5], &[])?;
        }
        let game = Running::start(temp.path()).await?;
        let mut a = Peer::join(game.addr, "Archer").await?;
        let mut b = Peer::join(game.addr, "Spotter").await?;
        archery::draw(&mut a, 12., 1050).await?;
        let arrow = a.object(60, a.entity).await?;
        assert_eq!(arrow, b.object(60, a.entity).await?);
        for p in [&mut a, &mut b] {
            p.field(arrow.id, 0, 1).await?;
            p.mob_position(arrow.id, |at| at[2] == 9 * 32 - 2).await?;
        }
        let embedded = b.movement[&arrow.id];
        game.stop().await?;
        let game = Running::start(temp.path()).await?;
        let mut a = Peer::join(game.addr, "Archer").await?;
        let mut b = Peer::join(game.addr, "Spotter").await?;
        for p in [&mut a, &mut b] {
            p.object_at(60, embedded).await?;
            assert_eq!(p.at(9, 4, 9).id, 46);
            assert!(p.objects.iter().all(|o| o.kind != 50));
        }
        game.stop().await
    })
    .await?
}
