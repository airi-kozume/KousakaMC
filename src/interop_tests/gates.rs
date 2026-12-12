//! Manual hinges and shared redstone control at a chunk boundary.
use super::*;

async fn pair(a: &mut Peer, b: &mut Peer, pos: [i32; 3], id: u8, meta: u8) -> Result<()> {
    for peer in [a, b] {
        peer.expect_change(pos, id, meta).await?;
    }
    Ok(())
}

#[tokio::test]
async fn builders_reverse_each_gate_and_remove_the_floor_before_rejoining() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        a.travel([15.5, 4., 7.5], false).await?;
        b.travel([16.5, 4., 7.5], false).await?;
        for i in 0..4u8 {
            let x = 14 + i32::from(i);
            redstone::face(&mut a, f32::from(i) * 90.).await?;
            redstone::place(&mut a, 107, [x, 3, 6], 1).await?;
            pair(&mut a, &mut b, [x, 4, 6], 107, i).await?;
            redstone::face(&mut b, f32::from(i) * 90. + 180.).await?;
            b.use_face(x, 4, 6, 1).await?;
            pair(&mut a, &mut b, [x, 4, 6], 107, (i ^ 2) | 4).await?;
            a.use_face(x, 4, 6, 1).await?;
            pair(&mut a, &mut b, [x, 4, 6], 107, i ^ 2).await?;
            a.dig(x, 3, 6).await?;
            pair(&mut a, &mut b, [x, 3, 6], 0, 0).await?;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let late = Peer::join(game.addr, "Helper").await?;
        for i in 0..4u8 {
            let gate = late.at(14 + i32::from(i), 4, 6);
            assert_eq!((gate.id, gate.meta), (107, i ^ 2));
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn both_hinges_follow_one_lever_and_the_trapdoor_loses_its_post() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        a.travel([14.5, 4., 8.5], false).await?;
        b.travel([17.5, 4., 8.5], false).await?;
        redstone::place(&mut a, 96, [16, 3, 7], 1).await?;
        a.fence().await?;
        assert_eq!(a.at(16, 4, 7).id, 0);
        redstone::place(&mut a, 1, [15, 3, 7], 1).await?;
        pair(&mut a, &mut b, [15, 4, 7], 1, 0).await?;
        redstone::place(&mut a, 96, [15, 4, 7], 5).await?;
        pair(&mut a, &mut b, [16, 4, 7], 96, 3).await?;
        for meta in [7, 3] {
            b.use_face(16, 4, 7, 1).await?;
            pair(&mut a, &mut b, [16, 4, 7], 96, meta).await?;
        }
        redstone::face(&mut a, 90.).await?;
        redstone::place(&mut a, 107, [16, 3, 5], 1).await?;
        pair(&mut a, &mut b, [16, 4, 5], 107, 1).await?;
        redstone::place(&mut a, 69, [16, 3, 6], 1).await?;
        b.change_at([16, 4, 6], 69).await?;
        for power in [4, 0, 4] {
            b.use_face(16, 4, 6, 1).await?;
            pair(&mut a, &mut b, [16, 4, 5], 107, 1 | power).await?;
            pair(&mut a, &mut b, [16, 4, 7], 96, 3 | power).await?;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        for peer in [&a, &b] {
            assert_eq!(peer.at(16, 4, 5).meta, 5);
            assert_eq!(peer.at(16, 4, 7).meta, 7);
        }
        a.dig(15, 4, 7).await?;
        pair(&mut a, &mut b, [16, 4, 7], 0, 0).await?;
        assert_eq!(
            a.spawned_item((96, 1, 0)).await?,
            b.spawned_item((96, 1, 0)).await?
        );
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn ladders_keep_wall_faces_across_restart_and_detach_as_individual_items() -> Result<()> {
    use crate::{config::Mode, world::World};
    use environment::{held, p, supplies};
    timeout(Duration::from_secs(24), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[
                (p(15, 4, 6), 5, 0),
                (p(13, 4, 8), 20, 0),
                (p(17, 4, 8), 44, 0),
            ])?;
            supplies(&w, "builder", [15.5, 4., 9.5], &[(65, 5, 0)])?;
            supplies(&w, "helper", [16.5, 4., 9.5], &[(258, 1, 0)])?;
        }
        let walls = [(15, 5, 2), (15, 7, 3), (14, 6, 4), (16, 6, 5)];
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        held(&mut a, 0, 65, 0).await?;
        a.use_face(15, 3, 8, 1).await?;
        for x in [13, 17] {
            a.use_face(x, 4, 8, 2).await?;
        }
        for (x, z, face) in walls {
            if face == 2 {
                a.use_face(x, 3, z, 1).await?;
            } else {
                a.use_face(15, 4, 6, face).await?;
            }
            pair(&mut a, &mut b, [x, 4, z], 65, face).await?;
        }
        game.stop().await?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        assert_eq!(a.initial_inventory[36], Some((65, 1, 0)));
        for peer in [&a, &b] {
            for (x, z, face) in walls {
                let ladder = peer.at(x, 4, z);
                assert_eq!((ladder.id, ladder.meta), (65, face));
            }
            for (x, z) in [(15, 8), (13, 7), (17, 7)] {
                assert_eq!(peer.at(x, 4, z).id, 0);
            }
        }
        held(&mut b, 0, 258, 0).await?;
        for (x, z) in [(16, 6), (15, 6)] {
            b.dig(x, 4, z).await?;
            tokio::time::sleep(Duration::from_millis(690)).await;
            b.dig_status(x, 4, z, 2).await?;
            pair(&mut a, &mut b, [x, 4, z], 0, 0).await?;
        }
        for (x, z, _) in &walls[..3] {
            pair(&mut a, &mut b, [*x, 4, *z], 0, 0).await?;
        }
        let mut seen = std::collections::HashSet::new();
        for _ in 0..4 {
            let drop = a.spawned_item((65, 1, 0)).await?;
            assert_eq!(drop, b.spawned_item((65, 1, 0)).await?);
            assert!(seen.insert(drop.0));
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn ladder_floor_click_finds_each_remaining_wall_in_order() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        let supports = [(8, 7, 2), (8, 5, 3), (9, 6, 4), (7, 6, 5)];
        for (x, z, _) in supports {
            redstone::place(&mut a, 1, [x, 3, z], 1).await?;
            pair(&mut a, &mut b, [x, 4, z], 1, 0).await?;
        }
        for (x, z, face) in supports {
            redstone::place(&mut a, 65, [8, 3, 6], 1).await?;
            pair(&mut a, &mut b, [8, 4, 6], 65, face).await?;
            b.dig(x, 4, z).await?;
            pair(&mut a, &mut b, [8, 4, 6], 0, 0).await?;
            assert_eq!(
                a.spawned_item((65, 1, 0)).await?,
                b.spawned_item((65, 1, 0)).await?
            );
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn hanging_vines_remember_their_wall_and_lose_only_unsupported_faces() -> Result<()> {
    use crate::{config::Mode, world::World};
    use environment::p;
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Creative))?;
            w.fixture_blocks(&[
                (p(15, 4, 6), 1, 0),
                (p(15, 5, 6), 1, 0),
                (p(16, 4, 5), 1, 0),
                (p(16, 4, 6), 106, 6),
                (p(14, 4, 6), 106, 8),
            ])?;
        }
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_VINES") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        a.travel([15.5, 4., 9.5], false).await?;
        b.travel([16.5, 4., 9.5], false).await?;
        redstone::place(&mut a, 106, [15, 5, 6], 5).await?;
        pair(&mut a, &mut b, [16, 5, 6], 106, 2).await?;
        b.dig(15, 4, 6).await?;
        pair(&mut a, &mut b, [14, 4, 6], 0, 0).await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        for peer in [&a, &b] {
            assert_eq!(peer.at(16, 4, 6).meta, 6);
            assert_eq!(peer.at(16, 5, 6).meta, 2);
        }
        a.dig(16, 5, 6).await?;
        pair(&mut a, &mut b, [16, 4, 6], 106, 4).await?;
        b.dig(16, 4, 5).await?;
        pair(&mut a, &mut b, [16, 4, 6], 0, 0).await?;
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn vines_change_faces_and_only_shears_recover_an_item() -> Result<()> {
    use crate::{config::Mode, world::World};
    use environment::{held, p, supplies};
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[
                (p(15, 4, 6), 1, 0),
                (p(16, 4, 7), 18, 4),
                (p(13, 4, 6), 20, 0),
                (p(17, 4, 6), 44, 0),
            ])?;
            supplies(&w, "builder", [15.5, 4., 9.5], &[(106, 6, 0)])?;
            supplies(&w, "helper", [16.5, 4., 9.5], &[(359, 1, 0)])?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        held(&mut a, 0, 106, 0).await?;
        for x in [13, 17] {
            a.use_face(x, 4, 6, 3).await?;
        }
        for (x, z, face, meta) in [(15, 5, 2, 1), (15, 7, 3, 4), (14, 6, 4, 8), (16, 6, 5, 2)] {
            a.use_face(15, 4, 6, face).await?;
            pair(&mut a, &mut b, [x, 4, z], 106, meta).await?;
        }
        a.use_face(16, 4, 7, 4).await?;
        pair(&mut a, &mut b, [15, 4, 7], 106, 8).await?;
        held(&mut b, 0, 359, 0).await?;
        for (peer, x) in [(&mut a, 14), (&mut b, 16)] {
            peer.dig(x, 4, 6).await?;
            tokio::time::sleep(Duration::from_millis(370)).await;
            peer.dig_status(x, 4, 6, 2).await?;
        }
        for x in [14, 16] {
            pair(&mut a, &mut b, [x, 4, 6], 0, 0).await?;
        }
        let drop = a.spawned_item((106, 1, 0)).await?;
        assert_eq!(drop, b.spawned_item((106, 1, 0)).await?);
        assert_eq!(drop.1[0].div_euclid(32), 16);
        game.stop().await?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let a = Peer::join(game.addr, "Builder").await?;
        let b = Peer::join(game.addr, "Helper").await?;
        assert_eq!(a.initial_inventory[36], Some((106, 1, 0)));
        assert_eq!(b.initial_inventory[36], Some((359, 1, 1)));
        for peer in [&a, &b] {
            assert_eq!(peer.at(15, 4, 7).meta, 8);
            for x in [13, 17] {
                assert_eq!(peer.at(x, 4, 7).id, 0);
            }
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn walls_grow_hanging_strands_above_air_and_stop_at_stone() -> Result<()> {
    use crate::{config::Mode, world::World};
    use environment::p;
    timeout(Duration::from_secs(35), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Creative))?;
            let mut field = vec![];
            for x in 1..31 {
                for z in [1, 4, 7, 10, 13] {
                    for y in [7, 12, 17, 22, 27, 32] {
                        field.push((p(x, y, z), 1, 0));
                        if y >= 17 {
                            field.push((p(x, y, z + 2), 1, 0));
                        }
                        field.push((p(x, y, z + 1), 106, if y >= 17 { 5 } else { 4 }));
                        if x % 5 == 0 {
                            field.push((p(x, y - 1, z + 1), 1, 0));
                        }
                    }
                }
            }
            w.fixture_blocks(&field)?;
            environment::supplies(&w, "builder", [15.5, 4., 9.5], &[])?;
            environment::supplies(&w, "watcher", [16.5, 4., 9.5], &[])?;
        }
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_HANG") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        for seed in 121219..121227 {
            game.state.upgrade().unwrap().replay_plant_ticks(seed)?;
        }
        let mut samples = vec![];
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            let mut hanging = vec![];
            for x in 1..31 {
                for z in [2, 5, 8, 11, 14] {
                    for y in [6, 11, 16, 21, 26, 31] {
                        let v = peer.at(x, y, z);
                        if x % 5 == 0 {
                            assert_eq!(v.id, 1);
                        } else if v.id == 106 {
                            if y < 16 {
                                assert_eq!(v.meta, 4);
                            } else {
                                assert!(matches!(v.meta, 1 | 4 | 5));
                            }
                            hanging.push((x, y, z, v.meta));
                        }
                    }
                }
            }
            assert!(hanging.iter().any(|v| v.1 < 16));
            for mask in [1, 4, 5] {
                assert!(hanging.iter().any(|v| v.1 >= 16 && v.3 == mask));
            }
            samples.push(hanging);
        }
        // More growth can happen between fences. The second viewer must
        // still have every supported face already seen by the first.
        for sample in &samples[0] {
            assert!(samples[1].contains(sample));
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let reader = Peer::join(game.addr, "Watcher").await?;
        for (x, y, z, mask) in samples.remove(0) {
            let v = reader.at(x, y, z);
            assert_eq!((v.id, v.meta), (106, mask));
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn isolated_vines_climb_and_spread_on_panels_but_not_through_air() -> Result<()> {
    use crate::{config::Mode, world::World};
    use environment::p;
    timeout(Duration::from_secs(45), async {
        let dir = tempfile::tempdir()?;
        let mut roots = vec![];
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Creative))?;
            let mut field = vec![];
            for x in (2..31).step_by(8) {
                for z in [2, 12] {
                    for y in (7..72).step_by(4).chain((79..215).step_by(4)) {
                        if y >= 79 {
                            // Extra faces behind the test panel vary local density.
                            for dx in -2..=1 {
                                if y < 147 && dx == 1 {
                                    continue;
                                }
                                field.push((p(x + dx, y, z + 2), 106, 1));
                                field.push((p(x + dx, y, z + 3), 1, 0));
                            }
                        }
                        let panel = z != 12;
                        roots.push((x, y, z, panel));
                        field.push((p(x, y, z - 1), 1, 0));
                        field.push((p(x, y, z), 106, 4));
                        if panel {
                            for (dx, dy) in [(-1, 0), (1, 0), (0, 1)] {
                                field.push((p(x + dx, y + dy, z - 1), 1, 0));
                            }
                        }
                    }
                }
            }
            w.fixture_blocks(&field)?;
            environment::supplies(&w, "builder", [15.5, 4., 9.5], &[])?;
            environment::supplies(&w, "watcher", [16.5, 4., 9.5], &[])?;
        }
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_PANEL") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        for seed in 121380..121396 {
            game.state.upgrade().unwrap().replay_plant_ticks(seed)?;
        }
        let mut recorded = vec![];
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            for (dx, dy, dz, mask) in [
                (-1, 0, 0, 4),
                (1, 0, 0, 4),
                (0, 1, 0, 4),
                (-1, 0, -1, 8),
                (1, 0, -1, 2),
            ] {
                let mut found = vec![];
                for &(x, y, z, panel) in &roots {
                    let v = peer.at(x + dx, y + dy, z + dz);
                    if v.id == 106 {
                        // A longer strand can descend from the next tier.
                        if !panel && dy == 1 && y < 211 {
                            continue;
                        }
                        if dy == 0 {
                            assert!(y < 147, "crowded growth at {x} {y} {z}");
                        }
                        assert_eq!(panel, dz == 0);
                        assert_eq!(v.meta, mask);
                        found.push((x + dx, y + dy, z + dz, mask));
                    }
                }
                assert!(!found.is_empty(), "No growth toward {dx} {dy} {dz}");
                recorded.push(found);
            }
        }
        for i in 0..5 {
            assert!(recorded[i].iter().all(|p| recorded[i + 5].contains(p)));
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let reader = Peer::join(game.addr, "Builder").await?;
        for &(x, y, z, mask) in recorded[..5].iter().flatten() {
            let v = reader.at(x, y, z);
            assert_eq!((v.id, v.meta), (106, mask));
        }
        game.stop().await
    })
    .await?
}
