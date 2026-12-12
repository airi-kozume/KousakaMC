//! Matched native drops with different health above five landing surfaces.
use super::*;
use crate::{inventory::Item, world::World};
use environment::{p, supplies};
use fastnbt::Value;

fn field(dir: &Path, durable: bool) -> Result<()> {
    let mut w = World::open(dir)?;
    let mut terrain = Vec::new();
    let mut drops = Vec::new();
    for (x, block) in [(2, 0), (5, 81), (8, 51), (11, 11), (14, 9)] {
        let health = if block == 11 && !durable {
            [1, 2, 4, 5]
        } else {
            [1, 5, 10, 60]
        };
        for (z, hp) in [3, 6, 9, 12].into_iter().zip(health) {
            if block == 81 {
                terrain.push((p(x, 3, z), 12, 0));
            }
            if block == 51 {
                terrain.push((p(x, 3, z), 87, 0));
            }
            if matches!(block, 9 | 11) {
                for side in 2..6 {
                    terrain.push((p(x, 4, z).adjacent(side).unwrap(), 1, 0));
                }
            }
            terrain.push((p(x, 4, z), block, 0));
            drops.push(encounters::native_mob(
                "Item",
                [f64::from(x) + 0.5, 60., f64::from(z) + 0.5],
                &[
                    ("Motion", Value::List(vec![Value::Double(0.); 3])),
                    ("Rotation", Value::List(vec![Value::Float(0.); 2])),
                    (
                        "Item",
                        Value::Compound(Item::new(264, 1, 0).native_stack()?),
                    ),
                    ("Health", Value::Short(hp)),
                    ("Age", Value::Short(30)),
                ],
            ));
        }
    }
    w.fixture_blocks(&terrain)?;
    supplies(&w, "builder", [2.5, 4., 0.5], &[])?;
    supplies(&w, "watcher", [5.5, 4., 0.5], &[])?;
    drop(w);
    encounters::seed_entities(dir, drops)?;
    if let Some(dest) = std::env::var_os("KOUSAKA_QA_BURNS") {
        export_region_fixture(dir, Path::new(&dest))?;
    }
    Ok(())
}
#[tokio::test]
async fn observers_compare_drops_over_cactus_fire_and_lava() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        field(dir.path(), false)?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        let drops = a.expect_drops(264, 20).await?;
        assert_eq!(drops.len(), 20);
        let markers = |items: &[(i32, i8, [i32; 3])]| {
            items
                .iter()
                .map(|(id, n, [x, _, z])| (*id, *n, *x, *z))
                .collect::<Vec<_>>()
        };
        assert_eq!(markers(&drops), markers(&b.expect_drops(264, 20).await?));
        // First contact through destruction of the most durable cactus
        // sample takes 59 ticks on Java. A spurious bounce adds over 2 s.
        let marker = |z| {
            drops
                .iter()
                .find(|(_, _, [x, _, pz])| x / 32 == 5 && pz / 32 == z)
                .unwrap()
                .0
        };
        a.wait_destroyed(marker(3)).await?;
        timeout(Duration::from_millis(4700), a.wait_destroyed(marker(12))).await??;
        for peer in [&mut a, &mut b] {
            for &(id, _, [x, _, _]) in &drops {
                if matches!(x / 32, 5 | 8 | 11) {
                    peer.wait_destroyed(id).await?;
                }
            }
            peer.fence().await?;
            for &(id, _, [x, _, _]) in &drops {
                assert_eq!(peer.removed.contains(&id), matches!(x / 32, 5 | 8 | 11));
            }
        }
        let mut late = Peer::join(game.addr, "Later").await?;
        controls(&mut late).await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        for name in ["Builder", "Watcher"] {
            let mut peer = Peer::join(game.addr, name).await?;
            controls(&mut peer).await?;
        }
        game.stop().await
    })
    .await?
}

async fn controls(peer: &mut Peer) -> Result<()> {
    let mut sites: Vec<_> = peer
        .expect_drops(264, 8)
        .await?
        .iter()
        .map(|(_, _, [x, _, z])| (*x / 32, *z / 32))
        .collect();
    sites.sort_unstable();
    assert_eq!(
        sites,
        [
            (2, 3),
            (2, 6),
            (2, 9),
            (2, 12),
            (14, 3),
            (14, 6),
            (14, 9),
            (14, 12)
        ]
    );
    Ok(())
}

#[tokio::test]
async fn parallel_slide_lanes_compare_stone_soul_sand_and_ice() -> Result<()> {
    timeout(Duration::from_secs(25), async {
        let dir = tempfile::tempdir()?;
        let mut w = World::open(dir.path())?;
        let mut terrain = vec![];
        let mut drops = vec![];
        for (z, block, y) in [(4, 1, 4.125), (7, 88, 4.), (10, 79, 4.125), (13, 88, 4.)] {
            for x in 0..16 {
                terrain.push((p(x, 3, z), block, 0));
            }
            drops.push(encounters::native_mob(
                "Item",
                [2.5, y, f64::from(z) + 0.5],
                &[
                    (
                        "Motion",
                        Value::List(
                            [if z == 13 { 0.25 } else { 0.4 }, 0., 0.]
                                .map(Value::Double)
                                .to_vec(),
                        ),
                    ),
                    ("Rotation", Value::List(vec![Value::Float(0.); 2])),
                    (
                        "Item",
                        Value::Compound(Item::new(264, 1, 0).native_stack()?),
                    ),
                    ("Health", Value::Short(5)),
                    ("Age", Value::Short(30)),
                ],
            ));
        }
        w.fixture_blocks(&terrain)?;
        supplies(&w, "builder", [2.5, 4., 0.5], &[])?;
        supplies(&w, "watcher", [5.5, 4., 0.5], &[])?;
        drop(w);
        encounters::seed_entities(dir.path(), drops)?;
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_SLIDE") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        let markers = a.expect_drops(264, 4).await?;
        b.expect_drops(264, 4).await?;
        tokio::time::sleep(Duration::from_secs(9)).await;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            let mut positions: Vec<_> =
                markers.iter().map(|(id, _, _)| peer.movement[id]).collect();
            positions.sort_by_key(|pos| pos[2]);
            assert_eq!(
                positions.iter().map(|p| p[0]).collect::<Vec<_>>(),
                [111, 94, 403, 90]
            );
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut late = Peer::join(game.addr, "Watcher").await?;
        let mut saved = late.expect_drops(264, 4).await?;
        saved.sort_by_key(|drop| drop.2[2]);
        assert_eq!(
            saved.iter().map(|drop| drop.2[0]).collect::<Vec<_>>(),
            [111, 94, 403, 90]
        );
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn observers_revisit_overlapping_diamond_stacks() -> Result<()> {
    timeout(Duration::from_secs(25), async {
        let dir = tempfile::tempdir()?;
        let w = World::open(dir.path())?;
        supplies(&w, "builder", [2.5, 4., 0.5], &[])?;
        supplies(&w, "watcher", [5.5, 4., 0.5], &[])?;
        drop(w);
        let mut drops = vec![];
        for (x, count, speed) in [
            (2.5, 1, 0.),
            (2.5, 2, 0.),
            (6.5, 3, 0.2),
            (7.5, 4, -0.2),
            (10.5, 40, 0.),
            (10.5, 50, 0.),
        ] {
            drops.push(encounters::native_mob(
                "Item",
                [x, 4.125, 6.5],
                &[
                    (
                        "Motion",
                        Value::List([speed, 0., 0.].map(Value::Double).to_vec()),
                    ),
                    ("Rotation", Value::List(vec![Value::Float(0.); 2])),
                    (
                        "Item",
                        Value::Compound(Item::new(264, count, 0).native_stack()?),
                    ),
                    ("Health", Value::Short(5)),
                    ("Age", Value::Short(30)),
                ],
            ));
        }
        encounters::seed_entities(dir.path(), drops)?;
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_OVERLAP") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        let mut seen = a.expect_drops(264, 6).await?;
        seen.sort_by_key(|d| d.1);
        assert_eq!(
            seen.iter().map(|d| d.1).collect::<Vec<_>>(),
            [1, 2, 3, 4, 40, 50]
        );
        b.expect_drops(264, 6).await?;
        tokio::time::sleep(Duration::from_secs(3)).await;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut w = Peer::join(game.addr, "Watcher").await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut saved = w.expect_drops(264, 6).await?;
        saved.sort_by_key(|d| d.1);
        assert_eq!(
            saved.iter().map(|d| d.1).collect::<Vec<_>>(),
            [1, 2, 3, 4, 40, 50]
        );
        a.travel([2.5, 4., 6.5], false).await?;
        for drop in &saved[..2] {
            w.collected(drop.0, a.entity).await?;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut w = Peer::join(game.addr, "Watcher").await?;
        assert_eq!(
            a.click(0, 36, 1, Some((264, 3, 0)), false).await?.2,
            Some((264, 3, 0))
        );
        let mut left = w.expect_drops(264, 4).await?;
        left.sort_by_key(|d| d.1);
        assert_eq!(left.iter().map(|d| d.1).collect::<Vec<_>>(), [3, 4, 40, 50]);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn durable_stack_is_thrown_upward_by_lava_in_view_of_both_builders() -> Result<()> {
    timeout(Duration::from_secs(16), async {
        let dir = tempfile::tempdir()?;
        field(dir.path(), true)?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        let mut samples = vec![];
        for peer in [&mut a, &mut b] {
            let drops = peer.expect_drops(264, 20).await?;
            let id = drops
                .iter()
                .find(|(_, _, [x, _, z])| x / 32 == 11 && z / 32 == 12)
                .unwrap()
                .0;
            loop {
                let [vx, vy, vz] = peer.velocity(id).await?;
                if vy <= 0 {
                    continue;
                }
                assert_eq!(vy, 1568);
                assert!(vx.abs() <= 1568 && vz.abs() <= 1568);
                samples.push((id, vy));
                break;
            }
        }
        assert_eq!(samples[0], samples[1]);
        game.stop().await
    })
    .await?
}
