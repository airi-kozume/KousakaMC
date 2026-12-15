//! Grow an orchard through the Survival protocol, then revisit it with a new connection.
use super::{
    environment::{held, p, supplies},
    *,
};
use crate::{config::Mode, inventory::Item, world::World};

#[tokio::test]
async fn plant_four_species_and_a_giant_jungle_tree_across_four_chunks() -> Result<()> {
    timeout(Duration::from_secs(38), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            supplies(
                &w,
                "grower",
                [13.5, 4., 8.5],
                &[(6, 1, 0), (6, 1, 1), (6, 1, 2), (6, 5, 3)],
            )?;
            supplies(&w, "helper", [14.5, 4., 10.5], &[(351, 5, 15)])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Grower").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        let mut original_vines = None;
        // A large oak limb can reach five blocks toward the spruce clearance.
        let roots = [(14, 8), (23, 8), (31, 8), (39, 8), (47, 15)];
        for (index, (x, z)) in roots.into_iter().enumerate() {
            let species = index.min(3) as u8;
            a.step([f64::from(x) - 1.5, 4., f64::from(z) + 0.5], true)
                .await?;
            b.step([f64::from(x) + 0.5, 4., f64::from(z) + 2.5], true)
                .await?;
            held(&mut a, species, 6, species.into()).await?;
            held(&mut b, 0, 351, 15).await?;
            let width = if index == 4 { 2 } else { 1 };
            for dx in 0..width {
                for dz in 0..width {
                    a.use_face(x + dx, 3, z + dz, 1).await?;
                    b.expect_change([x + dx, 4, z + dz], 6, species).await?;
                }
            }
            b.use_face(x + width - 1, 4, z + width - 1, 1).await?;
            for peer in [&mut a, &mut b] {
                for dx in 0..width {
                    for dz in 0..width {
                        peer.expect_change([x + dx, 4, z + dz], 17, species).await?;
                    }
                }
                peer.fence().await?;
                let trunk = (0..32)
                    .take_while(|dy| peer.at(x, 4 + dy, z).id == 17)
                    .count();
                assert!(trunk >= if width == 2 { 12 } else { 4 });
                assert_eq!(peer.at(x, 3, z).id, 3);
                // The crown can arrive in a later column update than the trunk.
                if species == 1 {
                    peer.expect_change([x, 4 + trunk as i32, z], 18, 9).await?;
                    verify_spruce(peer, x, z, trunk as u8);
                } else {
                    peer.expect_change([x + 1, 4 + trunk as i32 - 1, z], 18, species | 8)
                        .await?;
                }
                let leaves = (4..=40)
                    .filter(|&y| {
                        let v = peer.at(x + 1, y, z);
                        v.id == 18 && v.meta & 3 == species
                    })
                    .count();
                if width == 2 {
                    let vines = trunk_vines(peer);
                    assert!(!vines.is_empty());
                    assert_eq!(original_vines.get_or_insert_with(|| vines.clone()), &vines);
                } else {
                    for dy in 0..trunk {
                        for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                            assert_ne!(peer.at(x + dx, 4 + dy as u8, z + dz).id, 106);
                        }
                    }
                }
                assert!(leaves >= 1, "missing species {species} canopy");
            }
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut reader = Peer::join(game.addr, "Grower").await?;
        reader.fence().await?;
        assert_eq!(Some(trunk_vines(&reader)), original_vines);
        for x in [47, 48] {
            for z in [15, 16] {
                let v = reader.at(x, 13, z);
                assert_eq!((v.id, v.meta), (17, 3));
            }
        }
        reader.step([23.5, 4., 11.5], true).await?;
        reader.fence().await?;
        for (species, (x, z)) in roots[..4].iter().enumerate() {
            let v = reader.at(*x, 5, *z);
            assert_eq!((v.id, v.meta), (17, species as u8));
        }
        game.stop().await?;
        let w = World::open(dir.path())?;
        assert!(
            w.player("grower")?.unwrap().1.slots[36..40]
                .iter()
                .all(Option::is_none)
        );
        assert_eq!(w.player("helper")?.unwrap().1.slots[36], None);
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn a_shaded_sapling_keeps_its_roof_while_a_daylit_one_matures_and_grows() -> Result<()> {
    timeout(Duration::from_secs(33), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[
                (p(12, 6, 8), 4, 0),
                (p(11, 3, 8), 4, 0),
                // Grass can spread onto dirt mid-dig and invalidate the mined block.
                // Start with grass so this test isolates loss of sapling support.
                (p(10, 4, 9), 2, 0),
            ])?;
            supplies(&w, "gardener", [12.5, 4., 10.5], &[(6, 3, 2), (351, 2, 15)])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Gardener").await?;
        let mut b = Peer::join(game.addr, "Neighbor").await?;
        held(&mut a, 0, 6, 2).await?;
        a.use_face(11, 3, 8, 1).await?;
        a.fence().await?;
        a.use_face(12, 3, 8, 1).await?;
        b.expect_change([12, 4, 8], 6, 2).await?;
        a.use_face(15, 3, 8, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([15, 4, 8], 6, 2).await?;
        }
        a.use_face(10, 4, 9, 1).await?;
        b.expect_change([10, 5, 9], 6, 2).await?;
        a.dig(10, 4, 9).await?;
        tokio::time::sleep(Duration::from_millis(950)).await;
        a.dig_status(10, 4, 9, 2).await?;
        b.expect_change([10, 5, 9], 0, 0).await?;
        b.spawned_item((6, 1, 2)).await?;
        held(&mut a, 1, 351, 15).await?;
        a.use_face(12, 4, 8, 1).await?;
        a.fence().await?;
        // Accelerate the production random-tick sampler with a recorded seed sequence.
        for seed in 0..1000 {
            let srv = game.state.upgrade().unwrap();
            srv.replay_plant_ticks(12613 + seed)?;
            if seed % 32 == 31 {
                a.fence().await?;
                if a.at(15, 4, 8).id == 17 {
                    break;
                }
            }
        }
        for peer in [&mut a, &mut b] {
            peer.expect_change([15, 4, 8], 6, 10).await?;
            peer.expect_change([15, 4, 8], 17, 2).await?;
            peer.fence().await?;
            assert_eq!(peer.at(12, 6, 8).id, 4);
            assert_eq!(peer.at(12, 4, 8).id, 6);
        }
        game.stop().await?;
        let w = World::open(dir.path())?;
        assert_eq!(
            w.player("gardener")?.unwrap().1.slots[37],
            Some(Item::new(351, 1, 15))
        );
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn grass_spreading_mid_dig_corrects_the_miner_and_keeps_the_birch() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        let soil = p(10, 4, 9);
        let birch = p(10, 5, 9);
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[(p(11, 3, 8), 4, 0), (soil, 3, 0), (birch, 6, 2)])?;
            // Keep ambient grass ticks from changing the target before mining starts.
            w.save_time(18000)?;
            supplies(&w, "gardener", [12.5, 4., 10.5], &[])?;
        }
        let game = Running::with_operators(dir.path(), &["Neighbor"]).await?;
        let mut a = Peer::join(game.addr, "Gardener").await?;
        let mut b = Peer::join(game.addr, "Neighbor").await?;
        assert_eq!(a.at(10, 4, 9).id, 3);
        a.dig(10, 4, 9).await?;
        a.fence().await?;
        b.chat("/time set 6000").await?;
        b.fence().await?;
        game.state.upgrade().unwrap().replay_plant_ticks(13)?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([10, 4, 9], 2, 0).await?;
        }
        tokio::time::sleep(Duration::from_millis(830)).await;
        a.dig_status(10, 4, 9, 2).await?;
        // The original grass update was consumed above. Only the miner needs a correction.
        a.expect_change([10, 4, 9], 2, 0).await?;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            assert!(!peer.queued_change([10, 4, 9], 2));
            assert_eq!(peer.at(10, 4, 9).id, 2);
            let tree = peer.at(10, 5, 9);
            assert_eq!((tree.id, tree.meta & 3), (6, 2));
            assert!(!peer.saw_drop(6));
        }
        game.stop().await?;
        let mut w = World::open(dir.path())?;
        w.load(soil.column())?;
        assert_eq!(w.block(soil), (2, 0));
        let (id, stage) = w.block(birch);
        assert_eq!((id, stage & 3), (6, 2));
        Ok(())
    })
    .await?
}

fn trunk_vines(peer: &Peer) -> Vec<(i32, u8, i32, u8)> {
    let mut vines = vec![];
    for t in [0, 1] {
        for (dx, dz, mask) in [(-1, t, 8), (2, t, 2), (t, -1, 1), (t, 2, 4)] {
            for y in 4..36 {
                let cell = peer.at(47 + dx, y, 15 + dz);
                if cell.id == 106 {
                    assert!(y > 4);
                    assert_eq!(cell.meta, mask);
                    assert_eq!(peer.at(47 + dx.clamp(0, 1), y, 15 + dz.clamp(0, 1)).id, 17);
                    vines.push((dx, y, dz, mask));
                }
            }
        }
    }
    vines
}

/// Compare persistent species, excluding the transitory decay-check bit.
fn giant_shape(peer: &Peer) -> Vec<(i32, u8, i32, u16)> {
    let mut shape = vec![];
    for dx in -8..=9 {
        for dz in -8..=9 {
            for dy in 0..35 {
                let v = peer.at(15 + dx, 4 + dy, 15 + dz);
                if matches!(v.id, 17 | 18) {
                    assert_eq!(v.meta & 7, 3);
                    shape.push((dx, dy, dz, v.id));
                }
            }
        }
    }
    let height = |x, z| {
        (0..35)
            .take_while(|&y| shape.contains(&(x, y, z, 17)))
            .count() as u8
    };
    let h = height(0, 0);
    assert!((12..=31).contains(&h));
    assert_eq!([height(0, 1), height(1, 0), height(1, 1)], [h - 1; 3]);
    let tip = shape
        .iter()
        .filter_map(|&(x, y, z, id)| {
            (id == 17 && (!(0..2).contains(&x) || !(0..2).contains(&z))).then_some(y)
        })
        .max()
        .unwrap();
    assert!((3..=6).contains(&(h - tip)));
    let leaves = |level| {
        shape
            .iter()
            .filter(|&&(_, y, _, id)| id == 18 && y == level)
            .count()
    };
    assert_eq!(leaves(h + 1), 0);
    assert!(leaves(h) >= 13 && leaves(h - 1) >= 28 && leaves(h - 2) >= 45);
    shape
}

#[tokio::test]
async fn giant_jungle_saplings_survive_a_blocked_attempt_before_growing_branches() -> Result<()> {
    timeout(Duration::from_secs(30), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[(p(15, 6, 16), 4, 0)])?;
            supplies(&w, "grower", [13.5, 4., 15.5], &[(6, 4, 3), (278, 1, 0)])?;
            supplies(&w, "helper", [15.5, 4., 13.5], &[(351, 2, 15)])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Grower").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        held(&mut a, 0, 6, 3).await?;
        held(&mut b, 0, 351, 15).await?;
        let sites = [[15, 4, 15], [15, 4, 16], [16, 4, 15], [16, 4, 16]];
        for [x, y, z] in sites {
            a.use_face(x, 3, z, 1).await?;
            b.expect_change([x, y, z], 6, 3).await?;
        }
        b.use_face(16, 4, 16, 1).await?;
        b.fence().await?;
        game.stop().await?;
        {
            let w = World::open(dir.path())?;
            assert_eq!(
                w.player("helper")?.unwrap().1.slots[36],
                Some(Item::new(351, 1, 15))
            );
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Grower").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        held(&mut a, 1, 278, 0).await?;
        held(&mut b, 0, 351, 15).await?;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            for [x, _, z] in sites {
                let v = peer.at(x, 4, z);
                assert_eq!((v.id, v.meta & 3), (6, 3));
            }
            assert_eq!(peer.at(15, 6, 16).id, 4);
        }
        enchanted_tools::mine(&mut a, [15, 6, 16]).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([15, 6, 16], 0, 0).await?;
        }
        b.use_face(16, 4, 16, 1).await?;
        for peer in [&mut a, &mut b] {
            for pos in sites {
                peer.expect_change(pos, 17, 3).await?;
            }
            peer.fence().await?;
        }
        let shape = giant_shape(&a);
        assert_eq!(shape, giant_shape(&b));
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut reader = Peer::join(game.addr, "Grower").await?;
        reader.fence().await?;
        assert_eq!(shape, giant_shape(&reader));
        game.stop().await?;
        Ok(())
    })
    .await?
}

fn verify_spruce(peer: &Peer, x: i32, z: i32, trunk: u8) {
    let mut tiers = vec![];
    for dy in 0..=10 {
        let mut leaves = vec![];
        for dx in -3_i32..=3 {
            for dz in -3_i32..=3 {
                let v = peer.at(x + dx, 4 + dy, z + dz);
                if v.id == 18 && v.meta & 3 == 1 {
                    assert_eq!(v.meta & 7, 1);
                    leaves.push((dx, dz));
                }
            }
        }
        if !leaves.is_empty() {
            let radius = leaves
                .iter()
                .map(|(i, j)| i.abs().max(j.abs()))
                .max()
                .unwrap();
            assert!(
                radius == 0
                    || leaves
                        .iter()
                        .all(|(i, j)| i.abs() != radius || j.abs() != radius)
            );
            let n = leaves.len() + usize::from(dy < trunk);
            assert_eq!(n, [1, 5, 21, 45][radius as usize]);
            tiers.push((dy, radius));
        }
    }
    let (top, apex) = *tiers.last().unwrap();
    assert!((6..=9).contains(&top) && top - trunk <= 2 && apex <= 1);
    assert!((1..=2).contains(&tiers[0].0));
    assert!(tiers.iter().any(|&(_, r)| r == 2));
    // A bare log can occupy an entire radius-zero level.
    let second = tiers
        .iter()
        .find(|(y, _)| *y == top - 1)
        .map_or(0, |(_, r)| *r);
    assert_eq!(second, 1 - apex);
}

#[tokio::test]
async fn spruce_clearance_across_chunk_edge_blocks_near_stone_but_allows_far_stone() -> Result<()> {
    timeout(Duration::from_secs(27), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            for y in 4..=6 {
                w.fixture_blocks(&[(p(17, y, 8), 4, 0), (p(19, y, 16), 4, 0)])?;
            }
            supplies(&w, "grower", [12.5, 4., 8.5], &[(6, 2, 1)])?;
            supplies(&w, "helper", [15.5, 4., 5.5], &[(351, 2, 15)])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Grower").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        held(&mut a, 0, 6, 1).await?;
        held(&mut b, 0, 351, 15).await?;
        for z in [8, 16] {
            if z == 16 {
                a.step([12.5, 4., 16.5], true).await?;
                b.step([15.5, 4., 13.5], true).await?;
            }
            a.use_face(15, 3, z, 1).await?;
            b.expect_change([15, 4, z], 6, 1).await?;
            b.use_face(15, 4, z, 1).await?;
            b.fence().await?;
        }
        for peer in [&mut a, &mut b] {
            peer.expect_change([15, 4, 16], 17, 1).await?;
            peer.fence().await?;
            assert_eq!(peer.at(15, 4, 8).id, 6);
            assert_eq!(peer.at(17, 6, 8).id, 4);
            assert_eq!(peer.at(19, 6, 16).id, 4);
            let trunk = (0..10)
                .take_while(|n| peer.at(15, 4 + n, 16).id == 17)
                .count();
            verify_spruce(peer, 15, 16, trunk as u8);
        }
        game.stop().await?;
        let w = World::open(dir.path())?;
        assert!(w.player("helper")?.unwrap().1.slots[36].is_none());
        assert!(w.player("grower")?.unwrap().1.slots[36].is_none());
        Ok(())
    })
    .await?
}

fn oak_branch_map(peer: &Peer) -> Vec<(i32, u8, i32, u16)> {
    let mut shape = vec![];
    for dx in -8..=8 {
        for dz in -8..=8 {
            for y in 4..=20 {
                let v = peer.at(15 + dx, y, 15 + dz);
                if matches!(v.id, 17 | 18) {
                    assert_eq!(v.meta & 7, 0);
                    shape.push((dx, y - 4, dz, v.id));
                }
            }
        }
    }
    let top = shape.iter().map(|p| p.1).max().unwrap();
    let branches = shape
        .iter()
        .filter(|&&(x, _, z, id)| id == 17 && (x != 0 || z != 0))
        .count();
    let leaves = shape.iter().filter(|&&(_, _, _, id)| id == 18).count();
    eprintln!("Recorded oak top {top}, branches {branches}, leaves {leaves}");
    assert_eq!(top, 14);
    assert!(branches >= 10 && leaves >= 300);
    assert_eq!(shape.iter().filter(|p| p.1 == top).count(), 5);
    for height in 0..12 {
        assert!(shape.contains(&(0, height, 0, 17)));
    }
    shape
}

#[tokio::test]
async fn two_players_watch_an_oak_form_rising_branches_then_revisit_after_restart() -> Result<()> {
    timeout(Duration::from_secs(30), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            supplies(&w, "grower", [13.5, 4., 15.5], &[(6, 1, 0)])?;
            supplies(&w, "helper", [15.5, 4., 13.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Grower").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        held(&mut a, 0, 6, 0).await?;
        a.use_face(15, 3, 15, 1).await?;
        a.expect_change([15, 4, 15], 6, 0).await?;
        b.expect_change([15, 4, 15], 6, 0).await?;
        // Two selected natural growth pulses at this site, the first
        // setting the maturity flag and the second producing a large oak.
        for _ in 0..2 {
            game.state.upgrade().unwrap().replay_plant_ticks(13841)?;
        }
        for peer in [&mut a, &mut b] {
            peer.expect_change([15, 4, 15], 6, 8).await?;
            peer.expect_change([15, 4, 15], 17, 0).await?;
            peer.expect_change([15, 16, 15], 18, 8).await?;
            peer.fence().await?;
        }
        let oak = oak_branch_map(&a);
        assert_eq!(oak, oak_branch_map(&b));
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut reader = Peer::join(game.addr, "Helper").await?;
        reader.fence().await?;
        assert_eq!(oak, oak_branch_map(&reader));
        game.stop().await?;
        Ok(())
    })
    .await?
}
