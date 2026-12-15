//! Build real obsidian frames across region seams and verify both players' worlds.
use super::*;
use crate::{config::Mode, world::World};

#[tokio::test]
async fn two_builders_restore_a_cross_region_nether_frame_and_lose_the_portal_together()
-> Result<()> {
    timeout(Duration::from_secs(34), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Creative))?;
            environment::supplies(&w, "mason", [511.5, 4., 5.5], &[])?;
            environment::supplies(&w, "lighter", [512.5, 4., 10.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Mason").await?;
        let mut b = Peer::join(game.addr, "Lighter").await?;
        a.select(49, 0).await?;
        b.select(49, 0).await?;
        for x in 510..=513 {
            a.use_face(x, 3, 8, 1).await?;
            b.expect_change([x, 4, 8], 49, 0).await?;
        }
        for y in 5..=8 {
            for (p, x) in [(&mut a, 510), (&mut b, 513)] {
                p.use_face(x, y - 1, 8, 1).await?;
                p.expect_change([x, i32::from(y), 8], 49, 0).await?;
            }
        }
        for x in 511..=512 {
            a.use_face(x - 1, 8, 8, 5).await?;
            b.expect_change([x, 8, 8], 49, 0).await?;
        }
        b.select(259, 0).await?;
        b.use_face(512, 4, 8, 1).await?;
        for p in [&mut a, &mut b] {
            for y in 5..=7 {
                for x in 511..=512 {
                    p.expect_change([x, y, 8], 90, 0).await?;
                }
            }
            p.fence().await?;
            assert_eq!(p.at(512, 6, 8).light, 11);
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Mason").await?;
        let mut b = Peer::join(game.addr, "Lighter").await?;
        for p in [&mut a, &mut b] {
            for y in 5..=7 {
                for x in 511..=512 {
                    assert_eq!(p.at(x, y, 8).id, 90);
                }
            }
        }
        for (x, y) in [(510, 4), (510, 8), (513, 4), (513, 8)] {
            a.dig(x, y, 8).await?;
            b.expect_change([x, i32::from(y), 8], 0, 0).await?;
        }
        b.fence().await?;
        assert_eq!(b.at(511, 6, 8).id, 90);
        a.dig(510, 6, 8).await?;
        for p in [&mut a, &mut b] {
            for y in 5..=7 {
                for x in 511..=512 {
                    p.expect_change([x, y, 8], 0, 0).await?;
                }
            }
            p.fence().await?;
            assert_eq!(p.at(512, 6, 8).light, 0);
        }
        a.select(49, 0).await?;
        a.use_face(510, 5, 8, 1).await?;
        b.expect_change([510, 6, 8], 49, 0).await?;
        b.use_face(511, 4, 8, 1).await?;
        for p in [&mut a, &mut b] {
            p.expect_change([512, 7, 8], 90, 0).await?;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let c = Peer::join(game.addr, "Mason").await?;
        assert_eq!((c.at(510, 4, 8).id, c.at(512, 7, 8).id), (0, 90));
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn an_incomplete_z_frame_lights_a_fire_then_survival_players_complete_it() -> Result<()> {
    timeout(Duration::from_secs(22), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            let mut edges = Vec::new();
            for y in 5..=7 {
                for z in [-2, 1] {
                    edges.push((environment::p(8, y, z), 49, 0));
                }
            }
            for z in [-1, 0] {
                edges.push((environment::p(8, 4, z), 49, 0));
            }
            w.fixture_blocks(&edges)?;
            environment::supplies(&w, "smith", [5.5, 4., -0.5], &[(259, 1, 0)])?;
            environment::supplies(&w, "mason", [10.5, 4., -0.5], &[(49, 3, 0)])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Smith").await?;
        let mut b = Peer::join(game.addr, "Mason").await?;
        a.use_face(8, 4, -1, 1).await?;
        b.expect_change([8, 5, -1], 51, 0).await?;
        // Extinguish the failed attempt before completing the top.
        a.dig_status(8, 4, -1, 0).await?;
        b.expect_change([8, 5, -1], 0, 0).await?;
        // Use a corner to support the two upper edge blocks.
        b.use_face(8, 7, -2, 1).await?;
        b.expect_change([8, 8, -2], 49, 0).await?;
        b.use_face(8, 8, -2, 3).await?;
        b.expect_change([8, 8, -1], 49, 0).await?;
        b.use_face(8, 8, -1, 3).await?;
        a.expect_change([8, 8, 0], 49, 0).await?;
        a.use_face(8, 4, 0, 1).await?;
        for p in [&mut a, &mut b] {
            p.expect_change([8, 7, -1], 90, 0).await?;
        }
        game.stop().await?;
        let w = World::open(dir.path())?;
        assert_eq!(
            w.player("smith")?.unwrap().1.slots[36]
                .as_ref()
                .unwrap()
                .damage,
            2
        );
        assert!(w.player("mason")?.unwrap().1.slots[36].is_none());
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn survival_party_uses_one_linked_nether_portal_and_returns_after_restart() -> Result<()> {
    use crate::world::BlockPos;
    timeout(Duration::from_secs(75), async {
        let dir = tempfile::tempdir()?;
        let source = [327i32, 5, -169];
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            let mut edges = vec![];
            for u in -1..=2 {
                for y in -1..=3 {
                    if !(0..=1).contains(&u) || !(0..=2).contains(&y) {
                        edges.push((
                            BlockPos {
                                x: source[0] + u,
                                y: (source[1] + y) as u8,
                                z: source[2],
                            },
                            49,
                            0,
                        ));
                    }
                }
            }
            w.fixture_blocks(&edges)?;
            for (name, dx) in [("scout", 0.), ("mason", 1.), ("resident", 2.)] {
                environment::supplies(
                    &w,
                    name,
                    [327.5 + dx, 4., -171.5],
                    &[(259, 1, 0), (20, 3, 0)],
                )?;
            }
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Scout").await?;
        let mut b = Peer::join(game.addr, "Mason").await?;
        let mut home = Peer::join(game.addr, "Resident").await?;
        a.use_face(327, 4, -169, 1).await?;
        for p in [&mut a, &mut b, &mut home] {
            p.expect_change(source, 90, 0).await?;
        }
        let entrance = [327.5, 5., -168.5];
        b.step(entrance, true).await?;
        a.step(entrance, true).await?;
        tokio::time::sleep(Duration::from_secs(2)).await;
        b.step([328.5, 4., -171.5], true).await?;
        a.arrive(-1, "flat").await?;
        b.fence().await?;
        assert_eq!(b.at(327, 5, -169).id, 90);
        let landing = a.pos;
        let [x, y, z] = landing.map(|v| v.floor() as i32);
        assert!((x - 41).abs() <= 17 && (z + 22).abs() <= 17 && (1..=123).contains(&y));
        assert_eq!(
            (a.at(x, 0, z).id, a.at(x, 127, z).id, a.at(x, 128, z).id),
            (7, 7, 0)
        );
        assert_eq!((a.at(x, y as u8, z).id, a.at(x, y as u8, z).sky), (90, 0));
        assert_eq!(a.at(x, y as u8 - 1, z).id, 49);
        assert!(a.at(x, y as u8, z).light >= 11);
        let along_x = landing[0].fract() == 0.;
        let (dx, dz) = if along_x { (0, 1) } else { (1, 0) };
        let outside = [
            f64::from(x + dx) + 0.5,
            f64::from(y),
            f64::from(z + dz) + 0.5,
        ];
        a.step(outside, true).await?;
        b.step(entrance, true).await?;
        b.arrive(-1, "flat").await?;
        assert_eq!(b.pos, landing);
        environment::held(&mut a, 1, 20, 0).await?;
        a.use_face(x + dx, y as u8 - 1, z + dz, 1).await?;
        for p in [&mut a, &mut b] {
            p.expect_change([x + dx, y, z + dz], 20, 0).await?;
        }
        home.fence().await?;
        assert_eq!(home.at(327, 5, -169).id, 90);
        b.step(
            [
                outside[0] + f64::from(dx),
                outside[1],
                outside[2] + f64::from(dz),
            ],
            true,
        )
        .await?;
        b.fence().await?;
        game.stop().await?;
        assert!(dir.path().join("DIM-1/region").is_dir());
        assert!(!dir.path().join("DIM-1/level.dat").exists());
        if let Some(dest) = std::env::var_os("KOUSAKA_EXPORT_NETHER_PORTAL") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join_dimension(game.addr, "Scout", "flat", -1).await?;
        let mut b = Peer::join_dimension(game.addr, "Mason", "flat", -1).await?;
        assert!(
            (b.pos[0] - landing[0])
                .abs()
                .max((b.pos[2] - landing[2]).abs())
                >= 1.5,
            "observer rejoined at {:?}",
            b.pos
        );
        for p in [&mut a, &mut b] {
            assert_eq!(p.at(x + dx, y as u8, z + dz).id, 20);
        }
        a.step(landing, true).await?;
        a.arrive(0, "flat").await?;
        assert_eq!(a.pos, [328., 5.5, -168.5]);
        assert_eq!(a.at(327, 5, -169).id, 90);
        let mut home = Peer::join(game.addr, "Resident").await?;
        let marker = [326, 4, -171];
        environment::held(&mut a, 1, 20, 0).await?;
        a.use_face(marker[0], 3, marker[2], 1).await?;
        home.expect_change(marker, 20, 0).await?;
        game.stop().await?;
        let w = World::open(dir.path())?;
        let (_, inv) = w.player("scout")?.unwrap();
        assert_eq!(inv.dimension, crate::world::Dimension::Overworld);
        assert_eq!(inv.slots[37].as_ref().unwrap().count, 1);
        assert_eq!(
            w.player("mason")?.unwrap().1.dimension,
            crate::world::Dimension::Nether
        );
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn two_nether_miners_empty_water_spread_lava_and_try_a_bed() -> Result<()> {
    use crate::{
        inventory::{Item, PlayerState},
        play::Pose,
        world::Dimension,
    };
    timeout(Duration::from_secs(50), async {
        let dir = tempfile::tempdir()?;
        {
            let root = World::open_mode(dir.path(), Some(Mode::Survival))?;
            let mut realm = World::open_realm(dir.path(), Some(Mode::Survival), Dimension::Nether)?;
            let mut room = Vec::new();
            for x in 0..=25 {
                for z in 0..=20 {
                    for y in 69..=74 {
                        room.push((environment::p(x, y, z), if y == 69 { 49 } else { 0 }, 0));
                    }
                }
            }
            realm.fixture_blocks(&room)?;
            for (name, x) in [("miner", 9.5), ("witness", 11.5)] {
                let mut inv = PlayerState::empty();
                inv.dimension = Dimension::Nether;
                for (i, item) in [326, 327, 355].into_iter().enumerate() {
                    inv.slots[36 + i] = Some(Item::new(item, 1, 0));
                }
                root.save_player(
                    name,
                    &Pose {
                        pos: [x, 70., 10.5],
                        look: [0.; 2],
                    },
                    &inv,
                )?;
            }
        }
        if let Some(dest) = std::env::var_os("KOUSAKA_EXPORT_NETHER_RANGE") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join_dimension(game.addr, "Miner", "flat", -1).await?;
        let mut b = Peer::join_dimension(game.addr, "Witness", "flat", -1).await?;
        environment::aim_bucket(&mut a, 55., 326).await?;
        a.fence().await?;
        b.fence().await?;
        assert_eq!((a.at(10, 70, 10).id, b.at(10, 70, 10).id), (0, 0));
        environment::held(&mut a, 1, 327, 0).await?;
        environment::aim_bucket(&mut a, 55., 327).await?;
        for p in [&mut a, &mut b] {
            p.step([5.5, 70., 2.5], true).await?;
            p.fence().await?;
        }
        for p in [&mut a, &mut b] {
            p.expect_change([17, 70, 10], 10, 7).await?;
            p.fence().await?;
            for x in 10..=17 {
                let v = p.at(x, 70, 10);
                assert!(matches!(v.id, 10 | 11));
                assert_eq!(v.meta, (x - 10) as u8);
            }
            assert_eq!(p.at(18, 70, 10).id, 0);
        }
        a.step([5.5, 70., 2.5], true).await?;
        environment::held(&mut a, 2, 355, 0).await?;
        a.use_face(4, 69, 2, 1).await?;
        b.expect_change([4, 70, 2], 26, 0).await?;
        a.use_face(4, 70, 2, 1).await?;
        let blast = a.blast().await?;
        assert_eq!(blast.radius, 5.);
        assert_eq!(b.blast().await?, blast);
        game.stop().await?;
        let root = World::open(dir.path())?;
        let (_, inv) = root.player("miner")?.unwrap();
        if inv.life.health > 0 {
            assert!(
                inv.slots[..]
                    .iter()
                    .flatten()
                    .filter(|s| s.id == 325)
                    .count()
                    == 2
            );
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn nether_explorers_sample_the_bedrock_caverns_and_three_native_species() -> Result<()> {
    use crate::{inventory::PlayerState, play::Pose, world::Dimension};
    timeout(Duration::from_secs(55), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Creative))?;
            let mut n = World::open_realm(dir.path(), Some(Mode::Creative), Dimension::Nether)?;
            n.load((0, 0))?;
            let floor = (34..110)
                .find(|&y| {
                    n.block(environment::p(8, y, 8)).0 == 0
                        && n.block(environment::p(8, y + 1, 8)).0 == 0
                })
                .unwrap();
            for (name, x) in [("scout", 8.5), ("watcher", 9.5)] {
                let mut inv = PlayerState::empty();
                inv.dimension = Dimension::Nether;
                w.save_player(
                    name,
                    &Pose {
                        pos: [x, f64::from(floor), 8.5],
                        look: [0.; 2],
                    },
                    &inv,
                )?;
            }
        }
        let game = Running::settings(dir.path(), &[], Some(Mode::Creative), 3, false).await?;
        let mut a = Peer::join_dimension(game.addr, "Scout", "flat", -1).await?;
        let mut b = Peer::join_dimension(game.addr, "Watcher", "flat", -1).await?;
        let mut materials = std::collections::HashSet::new();
        for x in (-42..56).step_by(3) {
            for z in (-42..56).step_by(3) {
                assert_eq!(
                    (a.at(x, 0, z).id, b.at(x, 127, z).id, b.at(x, 128, z).id),
                    (7, 7, 0)
                );
                for y in 1..127 {
                    let v = a.at(x, y, z);
                    assert_eq!(v.sky, 0);
                    materials.insert(v.id);
                }
            }
        }
        for id in [0, 7, 11, 13, 87, 88, 89] {
            assert!(materials.contains(&id), "missing Nether material {id}");
        }
        for seed in 0..50 {
            game.state.upgrade().unwrap().replay_hostile_spawns(seed)?;
        }
        let mut seen = std::collections::HashMap::new();
        while seen.len() < 3 {
            let m = a.mob().await?;
            assert!(matches!(m.kind, 56 | 57 | 62));
            seen.entry(m.kind).or_insert(m.id);
        }
        let mut confirmed = std::collections::HashSet::new();
        while confirmed.len() < 3 {
            let m = b.mob().await?;
            assert!(matches!(m.kind, 56 | 57 | 62));
            if seen.get(&m.kind) == Some(&m.id) {
                confirmed.insert(m.kind);
            }
        }
        for (x, z) in [
            (20., 9.),
            (34., 16.),
            (48., 16.),
            (34., 16.),
            (20., 9.),
            (8., 9.),
        ] {
            a.travel([x, a.pos[1], z], true).await?;
            a.fence().await?;
            assert_eq!(a.at(x as i32, 127, z as i32).id, 7);
        }
        game.stop().await?;
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn soul_sand_gardeners_harvest_and_replant_wart_and_observe_its_stages() -> Result<()> {
    use crate::{
        inventory::{Item, PlayerState},
        play::Pose,
        world::Dimension,
    };
    timeout(Duration::from_secs(75), async {
        let dir = tempfile::tempdir()?;
        {
            let mut root = World::open_mode(dir.path(), Some(Mode::Survival))?;
            let mut n = World::open_realm(dir.path(), Some(Mode::Survival), Dimension::Nether)?;
            let mut garden = vec![];
            for x in 0..32 {
                for z in 0..32 {
                    for (y, id, m) in [
                        (69, 88, 0),
                        (70, 115, if (x, z) == (9, 10) { 3 } else { 0 }),
                        (71, 0, 0),
                        (72, 0, 0),
                    ] {
                        garden.push((environment::p(x, y, z), id, m));
                    }
                }
            }
            for w in [&mut root, &mut n] {
                w.fixture_blocks(&garden)?;
            }
            for (name, dimension, x) in [
                ("grower", Dimension::Nether, 9.5),
                ("watcher", Dimension::Nether, 11.5),
                ("surface", Dimension::Overworld, 9.5),
            ] {
                let mut inv = PlayerState::empty();
                inv.dimension = dimension;
                inv.slots[36] = Some(Item::new(372, 3, 0));
                root.save_player(
                    name,
                    &Pose {
                        pos: [x, 70., 8.5],
                        look: [0.; 2],
                    },
                    &inv,
                )?;
            }
        }
        if let Some(dest) = std::env::var_os("KOUSAKA_EXPORT_WART_GARDENS") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join_dimension(game.addr, "Grower", "flat", -1).await?;
        let mut b = Peer::join_dimension(game.addr, "Watcher", "flat", -1).await?;
        let mut surface = Peer::join(game.addr, "Surface").await?;
        assert_eq!(a.at(9, 70, 10).meta, 3);
        a.dig(9, 70, 10).await?;
        for p in [&mut a, &mut b] {
            p.expect_change([9, 70, 10], 0, 0).await?;
        }
        let mut drops = std::collections::HashSet::new();
        for _ in 0..2 {
            let (eid, loot) = a.drop_of_kind(372).await?;
            assert_eq!(loot, (372, 1, 0));
            drops.insert(eid);
            assert_eq!(b.drop_of_kind(372).await?.0, eid);
        }
        assert_eq!(drops.len(), 2);
        a.use_face(9, 69, 10, 1).await?;
        b.expect_change([9, 70, 10], 115, 0).await?;
        for seed in 0..8 {
            game.state.upgrade().unwrap().replay_plant_ticks(seed)?;
        }
        for p in [&mut a, &mut b, &mut surface] {
            p.fence().await?;
        }
        // A running garden can grow between two clients' chat round trips.
        // Both clients must receive every stage already seen by either peer.
        let mut observed = Vec::new();
        for x in 0..32 {
            for z in 0..32 {
                let first = a.at(x, 70, z);
                let second = b.at(x, 70, z);
                assert_eq!((first.id, second.id), (115, 115));
                let stage = first.meta.max(second.meta);
                assert!(stage <= 3);
                if stage > 0 {
                    observed.push((x, z, stage));
                }
                assert_eq!(
                    surface.at(x, 70, z).meta,
                    if (x, z) == (9, 10) { 3 } else { 0 }
                );
            }
        }
        assert!(observed.len() > 8);
        for peer in [&mut a, &mut b] {
            while observed.iter().any(|&(x, z, m)| peer.at(x, 70, z).meta < m) {
                peer.fence().await?;
            }
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let p = Peer::join_dimension(game.addr, "Watcher", "flat", -1).await?;
        for (x, z, stage) in observed {
            assert!(p.at(x, 70, z).meta >= stage);
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn walk_a_generated_nether_fortress_from_its_garden_to_a_working_blaze_balcony() -> Result<()>
{
    use crate::{inventory::PlayerState, play::Pose, world::Dimension};
    timeout(Duration::from_secs(60), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Creative))?;
            for (name, x) in [("explorer", -64.5), ("builder", -63.5)] {
                let mut inv = PlayerState::empty();
                inv.dimension = Dimension::Nether;
                w.save_player(
                    name,
                    &Pose {
                        pos: [x, 58., -98.5],
                        look: [0.; 2],
                    },
                    &inv,
                )?;
            }
        }
        let game = Running::settings(dir.path(), &[], Some(Mode::Creative), 3, true).await?;
        let mut a = Peer::join_dimension(game.addr, "Explorer", "flat", -1).await?;
        let mut b = Peer::join_dimension(game.addr, "Builder", "flat", -1).await?;
        for p in [&mut a, &mut b] {
            for x in [-67, -66, -62, -61] {
                for z in -98..=-94 {
                    assert_eq!((p.at(x, 57, z).id, p.at(x, 58, z).id), (88, 115));
                }
            }
            assert_eq!(p.at(-64, 58, -95).id, 114);
            assert_eq!(p.at(-64, 62, -96).id, 112);
        }
        for z in [-92., -84., -76., -68., -63.5] {
            for p in [&mut a, &mut b] {
                p.travel([p.pos[0], 58., z], false).await?;
                p.fence().await?;
            }
        }
        // Mark the crossing where both world axes pass through a chunk edge.
        a.select(20, 0).await?;
        a.use_face(-65, 57, -65, 1).await?;
        b.expect_change([-65, 58, -65], 20, 0).await?;
        for x in [-70., -78., -86., -94., -98., -101.] {
            let y = if x <= -98. { 60. } else { 58. };
            for p in [&mut a, &mut b] {
                p.travel([x, y, -63.5], false).await?;
                p.fence().await?;
            }
        }
        let cage = [-105, 60, -64];
        for p in [&mut a, &mut b] {
            assert_eq!(p.at(cage[0], 60, cage[2]).id, 52);
            assert_eq!(p.cages.get(&cage), Some(&61));
            assert_eq!(p.at(-105, 61, -67).id, 113);
        }
        let blaze = loop {
            let m = a.mob().await?;
            if m.kind == 61 {
                break m.id;
            }
        };
        loop {
            let m = b.mob().await?;
            if m.id == blaze {
                assert_eq!(m.kind, 61);
                break;
            }
        }
        game.stop().await?;
        if let Some(dest) = std::env::var_os("KOUSAKA_EXPORT_FORTRESS") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join_dimension(game.addr, "Explorer", "flat", -1).await?;
        let mut b = Peer::join_dimension(game.addr, "Builder", "flat", -1).await?;
        assert_eq!(a.at(-65, 58, -65).id, 20);
        a.dig(-105, 60, -64).await?;
        b.expect_change(cage, 0, 0).await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let b = Peer::join_dimension(game.addr, "Builder", "flat", -1).await?;
        assert_eq!(b.at(-105, 60, -64).id, 0);
        assert!(!b.cages.contains_key(&cage));
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn creative_nether_entry_preserves_personal_flight_without_repeating_login_packets()
-> Result<()> {
    timeout(Duration::from_secs(45), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Creative))?;
            let mut frame = Vec::new();
            for x in 7..=10 {
                for y in 4..=8 {
                    if x == 7 || x == 10 || y == 4 || y == 8 {
                        frame.push((environment::p(x, y, 10), 49, 0));
                    }
                }
            }
            w.fixture_blocks(&frame)?;
            environment::supplies(&w, "pilot", [8.5, 4., 8.5], &[])?;
            environment::supplies(&w, "walker", [9.5, 4., 8.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Pilot").await?;
        let mut b = Peer::join(game.addr, "Walker").await?;
        a.select(259, 0).await?;
        a.use_face(8, 4, 10, 1).await?;
        b.expect_change([8, 5, 10], 90, 0).await?;
        a.travel([8.5, 5.25, 10.5], true).await?;
        a.arrive(-1, "flat").await?;
        b.wait_destroyed(a.entity).await?;
        b.fence().await?;
        assert_eq!(b.at(8, 5, 10).id, 90);
        b.step([9.5, 5., 10.5], true).await?;
        b.arrive(-1, "flat").await?;
        let positions = [a.pos, b.pos];
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        for (name, flight, pos) in [
            ("Pilot", true, positions[0]),
            ("Walker", false, positions[1]),
        ] {
            let p = Peer::join_dimension(game.addr, name, "flat", -1).await?;
            assert_eq!(p.flying, flight);
            assert_eq!(p.pos, pos);
        }
        game.stop().await
    })
    .await?
}
