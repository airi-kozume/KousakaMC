//! Multiplayer reproductions for water, vegetation and light-dependent spawning.
use super::*;
use crate::{
    config::Mode,
    inventory::{Item, PlayerState},
    play::Pose,
    world::{BlockPos, World},
};

pub(super) fn p(x: i32, y: u8, z: i32) -> BlockPos {
    BlockPos { x, y, z }
}
pub(super) fn supplies(
    w: &World,
    name: &str,
    pos: [f64; 3],
    items: &[(i16, i8, i16)],
) -> Result<()> {
    let mut inv = PlayerState::empty();
    for (i, &(id, n, m)) in items.iter().enumerate() {
        inv.slots[36 + i] = Some(Item::new(id, n, m));
    }
    w.save_player(name, &Pose { pos, look: [0.; 2] }, &inv)
}

#[tokio::test]
async fn water_landing_drowning_and_resurfacing() -> Result<()> {
    timeout(Duration::from_secs(47), async {
        let dir = tempfile::tempdir()?;
        {
            let mut world = World::open_mode(dir.path(), Some(Mode::Survival))?;
            world.fixture_blocks(&(4..=6).map(|y| (p(10, y, 8), 9, 0)).collect::<Vec<_>>())?;
            supplies(&world, "diver", [9.5, 14., 8.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Diver").await?;
        let mut b = Peer::join(game.addr, "Observer").await?;
        tokio::time::sleep(Duration::from_millis(3100)).await;
        for y in (5..14).rev() {
            a.step([10.5, y as f64, 8.5], false).await?;
        }
        a.step([10.5, 4., 8.5], true).await?;
        let start = std::time::Instant::now();
        a.fence().await?;
        assert_eq!(a.vitals.unwrap().0, 20);
        assert_eq!(a.health().await?.0, 18);
        assert!((15.3..17.0).contains(&start.elapsed().as_secs_f64()));
        b.status(a.entity, 2).await?;
        assert_eq!(a.health().await?.0, 16);
        a.step([10.5, 6., 8.5], false).await?;
        b.field(a.entity, 1, 300).await?;
        tokio::time::sleep(Duration::from_millis(1200)).await;
        a.fence().await?;
        game.stop().await?;
        let world = World::open(dir.path())?;
        let (_, state) = world.player("diver")?.unwrap();
        assert_eq!((state.life.health, state.life.air), (16, 300));
        Ok(())
    })
    .await?
}
pub(super) async fn held(peer: &mut Peer, slot: u8, item: i16, damage: i16) -> Result<()> {
    peer.hotbar = item;
    peer.hotbar_damage = damage;
    peer.socket.write_all(&[0x10, 0, slot]).await?;
    peer.fence().await
}
#[tokio::test]
async fn harvest_sow_grow_and_shear_across_a_chunk_edge() -> Result<()> {
    timeout(Duration::from_secs(55), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[
                (p(13, 3, 8), 9, 0),
                (p(12, 3, 8), 60, 7),
                (p(12, 4, 8), 59, 7),
                (p(15, 4, 9), 17, 0),
                (p(16, 4, 9), 18, 2),
                (p(16, 5, 9), 18, 2),
                (p(15, 4, 11), 17, 0),
                (p(16, 4, 11), 18, 0),
                (p(15, 5, 11), 18, 0),
                (p(17, 4, 8), 18, 4),
                (p(14, 4, 7), 18, 2),
            ])?;
            supplies(
                &w,
                "farmer",
                [13.5, 4., 9.5],
                &[
                    (292, 1, 0),
                    (295, 2, 0),
                    (351, 1, 15),
                    (359, 1, 0),
                    (258, 1, 0),
                ],
            )?;
            supplies(&w, "helper", [14.5, 4., 8.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Farmer").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        a.dig(12, 4, 8).await?;
        b.expect_change([12, 4, 8], 0, 0).await?;
        b.spawned_item((296, 1, 0)).await?;
        a.use_face(13, 3, 9, 1).await?;
        b.expect_change([13, 3, 9], 60, 0).await?;
        held(&mut a, 1, 295, 0).await?;
        a.use_face(13, 3, 9, 1).await?;
        b.expect_change([13, 4, 9], 59, 0).await?;
        held(&mut a, 2, 351, 15).await?;
        a.use_face(13, 4, 9, 1).await?;
        b.expect_change([13, 4, 9], 59, 7).await?;
        held(&mut a, 1, 295, 0).await?;
        a.use_face(12, 3, 8, 1).await?;
        b.expect_change([12, 4, 8], 59, 0).await?;
        held(&mut a, 3, 359, 0).await?;
        a.dig(14, 4, 7).await?;
        b.expect_change([14, 4, 7], 0, 0).await?;
        b.spawned_item((18, 1, 2)).await?;
        held(&mut a, 5, -1, 0).await?;
        a.dig(15, 5, 11).await?;
        tokio::time::sleep(Duration::from_millis(275)).await;
        a.dig_status(15, 5, 11, 2).await?;
        b.expect_change([15, 5, 11], 0, 0).await?;
        held(&mut a, 4, 258, 0).await?;
        a.dig(15, 4, 9).await?;
        tokio::time::sleep(Duration::from_millis(620)).await;
        a.dig_status(15, 4, 9, 2).await?;
        b.expect_change([15, 4, 9], 0, 0).await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Farmer").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        // Replay random ticks from a recorded sequence through the normal broadcast path.
        for seed in 0..300 {
            game.state
                .upgrade()
                .unwrap()
                .replay_plant_ticks(12529 + seed)?;
        }
        for peer in [&mut a, &mut b] {
            // Live ticks can hydrate the tilled soil, remove leaves or grow wheat before reconnect.
            // A snapshot that already contains the result needs no subsequent change packet.
            if peer.at(16, 4, 9).id != 0 {
                peer.expect_change([16, 4, 9], 0, 0).await?;
            }
            if peer.at(12, 4, 8).meta == 0 {
                peer.expect_change([12, 4, 8], 59, 1).await?;
            }
            if peer.at(13, 3, 9).meta != 7 {
                peer.expect_change([13, 3, 9], 60, 7).await?;
            }
        }
        game.stop().await?;
        let mut w = World::open(dir.path())?;
        w.load((1, 0))?;
        assert_eq!(w.block(p(16, 4, 9)).0, 0);
        w.load((0, 0))?;
        assert!(matches!(w.block(p(12, 4, 8)), (59, 1..=7)));
        assert_eq!(w.block(p(13, 3, 9)), (60, 7));
        assert_eq!(w.block(p(16, 4, 11)), (18, 0));
        // The nearby log marked this placed leaf without making it decay.
        assert_eq!(w.block(p(17, 4, 8)), (18, 12));
        let (_, inv) = w.player("farmer")?.unwrap();
        assert_eq!(inv.slots[36].as_ref().unwrap().damage, 1);
        assert_eq!(inv.slots[39].as_ref().unwrap().damage, 1);
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn daylight_cave_spawns_use_the_light_at_each_birth() -> Result<()> {
    timeout(Duration::from_secs(49), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            let mut roof = Vec::new();
            // Both bays have an opaque roof. The eastern bay has floor torches
            // every four blocks, so even its darkest walkable tile is bright.
            for x in 32..=79 {
                for z in -16..=31 {
                    roof.push((p(x, 8, z), 4, 0));
                    if x >= 56 && x % 4 == 0 && z % 4 == 0 {
                        roof.push((p(x, 4, z), 50, 5));
                    }
                }
            }
            w.fixture_blocks(&roof)?;
            w.save_time(6000)?;
            for name in ["scout", "witness"] {
                supplies(&w, name, [25.5, 4., 8.5], &[])?;
            }
        }
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_LIGHT_FIXTURE") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let mut cfg: Config = toml::from_str(include_str!("../../server.example.toml"))?;
        cfg.spawn_protection = 0;
        cfg.world = dir.path().to_owned();
        cfg.view_distance = 4;
        cfg.spawn_animals = false;
        cfg.spawn_monsters = false;
        let game = Running::listen(cfg).await?;
        let mut a = Peer::join(game.addr, "Scout").await?;
        let mut b = Peer::join(game.addr, "Witness").await?;
        assert!(a.at(60, 4, 8).light >= 8 && b.at(60, 4, 8).light >= 8);
        for seed in 0..100 {
            game.state.upgrade().unwrap().replay_hostile_spawns(seed)?;
        }
        let mut checked = std::collections::HashSet::new();
        while checked.len() < 4 {
            let m = a.mob().await?;
            let [x, y, z] = m.pos.map(|v| v.div_euclid(32));
            if m.kind == 55 {
                assert!(y < 40);
                continue;
            }
            assert!(matches!(m.kind, 50..=52 | 54 | 58));
            let seen = a.at(x, y as u8, z);
            assert!(
                seen.sky.max(seen.light) <= 7,
                "midday mob {} spawned at {x},{y},{z} with sky {}, block {}",
                m.kind,
                seen.sky,
                seen.light
            );
            assert!(
                x < 56 && y == 4,
                "unexpected birth outside dark bay at {x},{y},{z}"
            );
            checked.insert(m.id);
        }
        while !checked.is_empty() {
            checked.remove(&b.mob().await?.id);
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn craft_a_hoe_shears_and_bone_meal_in_survival() -> Result<()> {
    timeout(Duration::from_secs(14), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[(p(9, 4, 8), 58, 0)])?;
            supplies(
                &w,
                "maker",
                [8.5, 4., 8.5],
                &[
                    (5, 2, 0),
                    (280, 2, 0),
                    (265, 2, 0),
                    (352, 1, 0),
                    (265, 3, 0),
                ],
            )?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Maker").await?;
        let (w, _) = a.open_container([9, 4, 8], 1, 9).await?;
        let mut seq = 0;
        for (source, id, target) in [(37, 5, [1, 2]), (38, 280, [4, 7]), (39, 265, [3, 5])] {
            seq += 1;
            assert!(a.click(w, source, seq, Some((id, 2, 0)), false).await?.0);
            for cell in target {
                seq += 1;
                assert!(a.click(w, cell, seq, None, true).await?.0);
            }
            let result = match id {
                280 => 290,
                265 => 359,
                _ => continue,
            };
            seq += 1;
            assert_eq!(
                a.click(w, 0, seq, Some((result, 1, 0)), false).await?.2,
                Some((result, 1, 0))
            );
            seq += 1;
            assert!(a.click(w, source, seq, None, false).await?.0);
        }
        seq += 1;
        assert!(a.click(w, 40, seq, Some((352, 1, 0)), false).await?.0);
        seq += 1;
        assert!(a.click(w, 2, seq, None, false).await?.0);
        seq += 1;
        assert_eq!(
            a.click(w, 0, seq, Some((351, 3, 15)), false).await?.2,
            Some((351, 3, 15))
        );
        seq += 1;
        assert!(a.click(w, 40, seq, None, false).await?.0);
        seq += 1;
        assert!(a.click(w, 41, seq, Some((265, 3, 0)), false).await?.0);
        for cell in [1, 3, 5] {
            seq += 1;
            assert!(a.click(w, cell, seq, None, true).await?.0);
        }
        seq += 1;
        assert_eq!(
            a.click(w, 0, seq, Some((325, 1, 0)), false).await?.2,
            Some((325, 1, 0))
        );
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn noon_burns_an_exposed_zombie_and_spares_a_torch_lit_shelter() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open(dir.path())?;
            let mut cage = vec![(p(7, 6, 8), 4, 0), (p(7, 5, 9), 50, 4)];
            for x in [7, 11] {
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    for y in 4..=5 {
                        if (x + dx, y, 8 + dz) != (7, 5, 9) {
                            cage.push((p(x + dx, y, 8 + dz), 20, 0));
                        }
                    }
                }
            }
            w.fixture_blocks(&cage)?;
            w.save_time(18000)?;
        }
        let game = Running::with_operators(dir.path(), &["Keeper"]).await?;
        let mut k = Peer::join(game.addr, "Keeper").await?;
        let mut observer = Peer::join(game.addr, "Witness").await?;
        k.select(383, 54).await?;
        let mut ids = Vec::new();
        for x in [7, 11] {
            k.use_face(x, 3, 8, 1).await?;
            let m = k.mob().await?;
            assert_eq!((m.kind, m.meta[&0] & 1), (54, 0));
            assert_eq!(observer.mob().await?.id, m.id);
            ids.push(m.id);
        }
        assert!(observer.at(7, 4, 8).light >= 11);
        k.chat("/time set 6000").await?;
        observer.field(ids[1], 0, 1).await?;
        tokio::time::sleep(Duration::from_millis(1000)).await;
        let mut late = Peer::join(game.addr, "Visitor").await?;
        let mut fields = std::collections::HashMap::new();
        for _ in 0..2 {
            let m = late.mob().await?;
            fields.insert(m.id, m.meta[&0] & 1);
        }
        assert_eq!((fields[&ids[0]], fields[&ids[1]]), (0, 1));
        game.stop().await
    })
    .await?
}

pub(super) async fn aim_bucket(peer: &mut Peer, pitch: f32, item: i16) -> Result<()> {
    let mut look = vec![0x0c];
    look.extend((-90_f32).to_be_bytes());
    look.extend(pitch.to_be_bytes());
    look.push(1);
    peer.socket.write_all(&look).await?;
    peer.hotbar = item;
    peer.use_face(-1, 255, -1, 255).await
}

#[tokio::test]
async fn bucket_stream_crosses_a_chunk_resumes_after_restart_and_drains() -> Result<()> {
    timeout(Duration::from_secs(52), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            supplies(&w, "dipper", [13.5, 4., 8.5], &[(326, 1, 0)])?;
            supplies(&w, "watcher", [14.5, 4., 12.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Dipper").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        a.hotbar = 326;
        a.use_face(14, 3, 8, 1).await?;
        a.fence().await?;
        assert_eq!(a.at(14, 4, 8).id, 0);
        aim_bucket(&mut a, 55., 326).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([14, 4, 8], 8, 0).await?;
            peer.expect_change([15, 4, 8], 8, 1).await?;
        }
        game.stop().await?;
        {
            let w = World::open(dir.path())?;
            assert_eq!(
                w.player("dipper")?.unwrap().1.slots[36],
                Some(Item::new(325, 1, 0))
            );
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Dipper").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        for peer in [&mut a, &mut b] {
            if peer.at(21, 4, 8).meta != 7 {
                peer.expect_change([21, 4, 8], 8, 7).await?;
            }
        }
        let mut c = Peer::join(game.addr, "Visitor").await?;
        c.fence().await?;
        for d in 0..=7 {
            let cell = c.at(14 + d, 4, 8);
            assert!(matches!(cell.id, 8 | 9));
            assert_eq!(cell.meta, d as u8);
        }
        assert_eq!(c.at(22, 4, 8).id, 0);
        aim_bucket(&mut a, 40., 325).await?;
        for peer in [&mut a, &mut b, &mut c] {
            peer.expect_change([14, 4, 8], 0, 0).await?;
            peer.expect_change([21, 4, 8], 0, 0).await?;
        }
        game.stop().await?;
        let mut w = World::open(dir.path())?;
        for d in 0..=8 {
            let pos = p(14 + d, 4, 8);
            w.load(pos.column())?;
            assert_eq!(w.block(pos), (0, 0));
        }
        assert_eq!(
            w.player("dipper")?.unwrap().1.slots[36],
            Some(Item::new(326, 1, 0))
        );
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn two_bucket_users_make_cobblestone_and_obsidian_from_overworld_lava() -> Result<()> {
    timeout(Duration::from_secs(36), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            supplies(&w, "smith", [13.5, 4., 8.5], &[(327, 1, 0)])?;
            supplies(&w, "mason", [13.5, 4., 11.5], &[(326, 1, 0), (326, 1, 0)])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Smith").await?;
        let mut b = Peer::join(game.addr, "Mason").await?;
        aim_bucket(&mut a, 55., 327).await?;
        for peer in [&mut a, &mut b] {
            for d in 0..=3 {
                peer.expect_change([14 + d, 4, 8], 10, (2 * d) as u8)
                    .await?;
            }
        }
        aim_bucket(&mut b, 55., 326).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([14, 4, 10], 4, 0).await?;
        }
        held(&mut b, 1, 326, 0).await?;
        b.step([13.5, 4., 9.5], true).await?;
        aim_bucket(&mut b, 55., 326).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([14, 4, 8], 49, 0).await?;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut c = Peer::join(game.addr, "Smith").await?;
        c.fence().await?;
        assert_eq!(c.at(14, 4, 8).id, 49);
        assert_eq!(c.at(14, 4, 10).id, 4);
        game.stop().await?;
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn channel_water_descends_through_a_hole_and_two_sources_refill_a_bucket() -> Result<()> {
    timeout(Duration::from_secs(30), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            let mut blocks = Vec::new();
            for x in 11..=21 {
                for z in 6..=10 {
                    if (x, z) != (17, 8) {
                        blocks.push((p(x, 5, z), 1, 0));
                    }
                    if matches!(z, 7 | 9) {
                        blocks.push((p(x, 6, z), 20, 0));
                    }
                }
            }
            blocks.push((p(11, 6, 8), 20, 0));
            w.fixture_blocks(&blocks)?;
            supplies(&w, "dipper", [14.5, 6., 8.5], &[(326, 1, 0)])?;
            supplies(&w, "helper", [12.5, 6., 8.5], &[(326, 1, 0)])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Dipper").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        aim_bucket(&mut a, 55., 326).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([17, 5, 8], 8, 10).await?;
            peer.expect_change([17, 4, 8], 8, 10).await?;
        }
        aim_bucket(&mut b, 55., 326).await?;
        for peer in [&mut a, &mut b] {
            loop {
                if peer.change_at([14, 6, 8], 8).await? == 0 {
                    break;
                }
            }
        }
        a.step([13.5, 6., 8.5], true).await?;
        aim_bucket(&mut a, 40., 325).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([14, 6, 8], 0, 0).await?;
            loop {
                if peer.change_at([14, 6, 8], 8).await? == 0 {
                    break;
                }
            }
        }
        game.stop().await?;
        let w = World::open(dir.path())?;
        assert_eq!(
            w.player("dipper")?.unwrap().1.slots[36],
            Some(Item::new(326, 1, 0))
        );
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn survival_lava_burns_after_exit_and_water_extinguishes_after_a_restart() -> Result<()> {
    timeout(Duration::from_secs(27), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[(p(10, 3, 8), 11, 0), (p(6, 3, 8), 9, 0)])?;
            let mut diver = PlayerState::empty();
            // Keep natural healing from masking a burn tick during the restart and swim.
            diver.life.food = 17;
            w.save_player(
                "diver",
                &Pose {
                    pos: [8.5, 4., 8.5],
                    look: [0.; 2],
                },
                &diver,
            )?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Diver").await?;
        let mut b = Peer::join(game.addr, "Spotter").await?;
        tokio::time::sleep(Duration::from_millis(3100)).await;
        // Drain both login streams before timing the dive. Reading Spotter's
        // queued metadata between hits would also time the observer's socket.
        tokio::try_join!(a.fence(), b.fence())?;
        a.step([10.5, 3., 8.5], true).await?;
        let start = std::time::Instant::now();
        assert_eq!(a.health().await?.0, 16);
        let first = start.elapsed();
        assert_eq!(a.health().await?.0, 12);
        let second = start.elapsed();
        assert!(
            second < Duration::from_millis(1300),
            "lava damage after entry: first hit {first:?}, second hit {second:?}"
        );
        a.step([8.5, 4., 8.5], true).await?;
        b.field(a.entity, 0, 1).await?;
        b.status(a.entity, 2).await?;
        let mut c = Peer::join(game.addr, "Onlooker").await?;
        c.field(a.entity, 0, 1).await?;
        assert_eq!(a.health().await?.0, 11);
        game.stop().await?;
        {
            let w = World::open(dir.path())?;
            let (_, state) = w.player("diver")?.unwrap();
            assert!(state.life.fire > 0 && state.life.fire < 300);
            assert_eq!(state.life.health, 11);
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Diver").await?;
        a.field(a.entity, 0, 1).await?;
        let mut b = Peer::join(game.addr, "Spotter").await?;
        b.field(a.entity, 0, 1).await?;
        a.step([6.5, 3., 8.5], true).await?;
        a.field(a.entity, 0, 0).await?;
        b.field(a.entity, 0, 0).await?;
        tokio::time::sleep(Duration::from_millis(2200)).await;
        a.fence().await?;
        assert_eq!(a.vitals.unwrap().0, 11);
        game.stop().await?;
        let w = World::open(dir.path())?;
        assert_eq!(w.player("diver")?.unwrap().1.life.fire, 0);
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn a_netherrack_hearth_burns_a_player_while_a_stone_hearth_goes_out() -> Result<()> {
    timeout(Duration::from_secs(48), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[(p(10, 4, 8), 87, 0), (p(12, 4, 8), 1, 0)])?;
            supplies(&w, "tender", [10.5, 4., 10.5], &[(265, 1, 0), (318, 1, 0)])?;
            supplies(&w, "spotter", [10.5, 4., 11.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        // Hold the stone fire through the afterburn trial.
        game.state.upgrade().unwrap().seed_fire(341);
        let mut a = Peer::join(game.addr, "Tender").await?;
        let mut b = Peer::join(game.addr, "Spotter").await?;
        for (seq, (slot, predicted)) in [
            (36, Some((265, 1, 0))),
            (1, None),
            (37, Some((318, 1, 0))),
            (4, None),
            (0, Some((259, 1, 0))),
            (36, None),
        ]
        .into_iter()
        .enumerate()
        {
            assert!(
                a.click(0, slot, (seq + 1) as i16, predicted, false)
                    .await?
                    .0
            );
        }
        held(&mut a, 0, 259, 0).await?;
        for x in [10, 12] {
            a.use_face(x, 4, 8, 1).await?;
            b.expect_change([x, 5, 8], 51, 0).await?;
            a.hotbar_damage += 1;
        }
        tokio::time::sleep(Duration::from_millis(3100)).await;
        a.step([10.5, 5., 8.5], true).await?;
        b.field(a.entity, 0, 1).await?;
        assert_eq!(a.health().await?.0, 19);
        a.step([10.5, 4., 10.5], true).await?;
        let start = std::time::Instant::now();
        assert_eq!(a.health().await?.0, 18);
        b.field(a.entity, 0, 0).await?;
        assert!((7.3..9.2).contains(&start.elapsed().as_secs_f64()));
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        // Advance both ages on each of the next four scheduled passes.
        game.state.upgrade().unwrap().seed_fire(3691);
        let mut a = Peer::join(game.addr, "Tender").await?;
        let mut b = Peer::join(game.addr, "Spotter").await?;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            assert_eq!(peer.at(10, 5, 8).id, 51);
            assert_eq!(peer.at(12, 5, 8).id, 51);
        }
        tokio::try_join!(
            a.expect_change([12, 5, 8], 0, 0),
            b.expect_change([12, 5, 8], 0, 0)
        )?;
        b.dig(10, 4, 8).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([10, 5, 8], 0, 0).await?;
        }
        game.stop().await?;
        let mut w = World::open(dir.path())?;
        w.load((0, 0))?;
        assert_eq!(w.block(p(10, 4, 8)), (87, 0));
        assert_eq!(w.block(p(10, 5, 8)), (0, 0));
        assert_eq!(
            w.player("tender")?.unwrap().1.slots[36],
            Some(Item::new(259, 1, 2))
        );
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn night_census_includes_endermen_only_with_headroom() -> Result<()> {
    timeout(Duration::from_secs(45), async {
        for ceiling in [6, 7] {
            let dir = tempfile::tempdir()?;
            {
                let mut w = World::open_mode(dir.path(), Some(Mode::Creative))?;
                // Seed 121248 tries this cave column second.
                w.fixture_blocks(&[(p(-24, ceiling, -38), 1, 0)])?;
                w.save_time(15500)?;
                for name in ["ranger", "watcher"] {
                    supplies(&w, name, [8.5, 4., 8.5], &[])?;
                }
            }
            let game = Running::settings(dir.path(), &[], None, 4, false).await?;
            let mut a = Peer::join(game.addr, "Ranger").await?;
            let mut b = Peer::join(game.addr, "Watcher").await?;
            game.state
                .upgrade()
                .unwrap()
                .replay_hostile_spawns(121248)?;
            let mut ids = vec![];
            for peer in [&mut a, &mut b] {
                let mut group = vec![];
                for _ in 0..4 {
                    let m = peer.mob().await?;
                    assert_eq!(m.kind, 58);
                    let [x, y, z] = m.pos.map(|v| v.div_euclid(32));
                    assert_eq!(y, 4);
                    group.push((m.id, x, z));
                }
                assert_eq!(
                    group.iter().any(|&(_, x, z)| (x, z) == (-24, -38)),
                    ceiling == 7,
                    "{group:?}"
                );
                group.sort();
                ids.push(group);
            }
            assert_eq!(ids[0], ids[1]);
            game.stop().await?;
            let game = Running::settings(dir.path(), &[], None, 4, false).await?;
            let mut late = Peer::join(game.addr, "Visitor").await?;
            for _ in 0..4 {
                assert_eq!(late.mob().await?.kind, 58);
            }
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn daylight_slime_births_stop_below_forty_and_reopen_in_both_views() -> Result<()> {
    timeout(Duration::from_secs(35), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Creative))?;
            let mut pads = vec![];
            for (x, y, z) in [(17, 38, -44), (46, 39, -34)] {
                for dx in -2..=2 {
                    for dz in -2..=2 {
                        pads.push((p(x + dx, y, z + dz), 1, 0));
                    }
                }
            }
            w.fixture_blocks(&pads)?;
            w.save_time(6000)?;
            for name in ["ranger", "watcher"] {
                supplies(&w, name, [8.5, 4., 8.5], &[])?;
            }
        }
        let game = Running::settings(dir.path(), &[], None, 4, false).await?;
        let mut a = Peer::join(game.addr, "Ranger").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        assert_eq!(a.at(17, 39, -44).sky, 15);
        assert_eq!(b.at(46, 40, -34).sky, 15);
        game.state
            .upgrade()
            .unwrap()
            .replay_hostile_spawns(121211)?;
        let mut ids = vec![];
        for peer in [&mut a, &mut b] {
            loop {
                let m = peer.mob().await?;
                assert_eq!(m.kind, 55);
                assert!(matches!(m.meta[&16], 1 | 2 | 4));
                assert!(m.pos[1] < 40 * 32);
                if m.pos[1] >= 39 * 32 {
                    ids.push((m.id, m.meta[&16]));
                    break;
                }
            }
        }
        assert_eq!(ids[0], ids[1]);
        game.stop().await?;
        let records = pets::native_pets(dir.path(), "Slime")?;
        assert!(!records.is_empty());
        for record in records {
            let fastnbt::Value::List(pos) = &record["Pos"] else {
                unreachable!()
            };
            assert_ne!(
                (
                    pos[0].as_f64().unwrap().floor() as i32,
                    pos[2].as_f64().unwrap().floor() as i32
                ),
                (46, -34)
            );
        }
        let game = Running::settings(dir.path(), &[], None, 4, false).await?;
        let mut late = Peer::join(game.addr, "Watcher").await?;
        loop {
            let m = late.mob().await?;
            if m.id == ids[0].0 {
                assert_eq!((m.kind, m.meta[&16]), (55, ids[0].1));
                break;
            }
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn paired_miners_watch_disconnected_lava_recede() -> Result<()> {
    timeout(Duration::from_secs(110), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            let mut cells = vec![];
            for x in 0..=14 {
                for z in 0..=14 {
                    let (id, m) = match (x % 2, z % 4) {
                        (1, n @ 1..=3) if z <= 11 => (10, 2 * n as u8),
                        (1, 1) if z == 13 => (10, 2),
                        _ => (1, 0),
                    };
                    cells.push((p(x, 4, z), id, m));
                }
            }
            w.fixture_blocks(&cells)?;
            supplies(&w, "miner", [6.5, 5., 8.5], &[])?;
            supplies(&w, "reader", [8.5, 5., 8.5], &[])?;
        }
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_DRAIN") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let g = Running::settings(dir.path(), &[], Some(Mode::Survival), 2, false).await?;
        g.state.upgrade().unwrap().seed_lava(12529);
        let (mut a, mut b) =
            tokio::try_join!(Peer::join(g.addr, "Miner"), Peer::join(g.addr, "Reader"))?;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            assert_eq!(peer.at(1, 4, 1).meta, 2);
            assert_eq!(peer.at(1, 4, 2).meta, 4);
            assert_eq!(peer.at(1, 4, 3).meta, 6);
        }
        for peer in [&mut a, &mut b] {
            for x in (1..14).step_by(2) {
                peer.expect_change([x, 4, 13], 0, 0).await?;
            }
        }
        tokio::time::sleep(Duration::from_secs(4)).await;
        tokio::try_join!(a.fence(), b.fence())?;
        let heads = |peer: &Peer| {
            (1..14)
                .step_by(2)
                .flat_map(|x| {
                    [1, 5, 9].map(|z| {
                        let cell = peer.at(x, 4, z);
                        (cell.id, cell.meta)
                    })
                })
                .collect::<Vec<_>>()
        };
        let states = heads(&a);
        assert_eq!(states, heads(&b));
        assert!(
            states.contains(&(0, 0)) && states.contains(&(10, 2)),
            "{states:?}"
        );
        g.stop().await?;
        let g = Running::settings(dir.path(), &[], Some(Mode::Survival), 2, false).await?;
        let mut c = Peer::join(g.addr, "Reader").await?;
        c.fence().await?;
        assert_eq!(states, heads(&c));
        for seed in 0..240 {
            g.state
                .upgrade()
                .unwrap()
                .replay_plant_ticks(seed + 12529)?;
        }
        c.fence().await?;
        assert!(!heads(&c).contains(&(10, 2)));
        g.stop().await
    })
    .await?
}
