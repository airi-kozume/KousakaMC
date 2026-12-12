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

fn orb_course(dir: &Path) -> Result<()> {
    let mut w = World::open(dir)?;
    let mut terrain = Vec::new();
    let mut orbs = Vec::new();
    let mut orb = |value: i16, health, pos| {
        orbs.push(encounters::native_mob(
            "XPOrb",
            pos,
            &[
                ("Motion", Value::List(vec![Value::Double(0.); 3])),
                ("Rotation", Value::List(vec![Value::Float(0.); 2])),
                ("Value", Value::Short(value)),
                ("Fire", Value::Short(if value >= 31 { 120 } else { -1 })),
                ("Health", Value::Short(health)),
                ("Age", Value::Short(30)),
            ],
        ));
    };
    for (i, (x, block)) in [(1, 0), (4, 51), (7, 11), (10, 9), (13, 81)]
        .into_iter()
        .enumerate()
    {
        for (z, hp) in [(11, 5), (14, 60)] {
            if block == 81 {
                terrain.push((p(x, 3, z), 12, 0));
            }
            if block == 51 {
                terrain.push((p(x, 3, z), 87, 0));
            }
            if matches!(block, 9 | 11) {
                for side in 2..6 {
                    for y in 4..=7 {
                        terrain.push((p(x, y, z).adjacent(side).unwrap(), 1, 0));
                    }
                }
            }
            terrain.push((p(x, 4, z), block, 0));
            orb(
                i as i16 + if z == 11 { 1 } else { 6 },
                hp,
                [f64::from(x) + 0.5, 60., f64::from(z) + 0.5],
            );
        }
    }
    for (lane, v) in [(1, 11), (4, 12), (7, 13)] {
        for x in 1..=8 {
            let meta = match v {
                11 => x - 1,
                12 => 8 - x,
                _ => 0,
            };
            terrain.push((p(x, 3, lane), 9, meta as u8));
        }
        orb(v, 5, [4.5, 3.25, f64::from(lane) + 0.5]);
    }
    orb(14, 5, [12.5, 4.0, 1.5]);
    for hp in 1..=12 {
        orb(14 + hp, hp, [7.5, 60., 11.5]);
    }
    // Land within .005 of the two observed depth boundaries.
    for (v, y) in [(27, 59.8725), (28, 59.8825), (29, 59.4225), (30, 59.4325)] {
        orb(v, 5, [7.5, y, 11.5]);
    }
    // Start two samples already burning. Only the submerged one survives.
    orb(31, 5, [5.5, 3.25, 7.5]);
    orb(32, 5, [12.5, 4.25, 4.5]);
    w.fixture_blocks(&terrain)?;
    for (name, x) in [("builder", 2.5), ("watcher", 5.5), ("chief", 7.5)] {
        supplies(&w, name, [x, 4., -8.5], &[])?;
    }
    drop(w);
    encounters::seed_entities(dir, orbs)?;

    Ok(())
}

const SURVIVORS: [i16; 10] = [1, 4, 6, 8, 9, 11, 12, 13, 14, 31];
async fn orb_markers(
    peer: &mut Peer,
    count: usize,
) -> Result<std::collections::BTreeMap<i16, i32>> {
    while peer.orbs.len() < count {
        peer.packet(0x1a).await?;
        peer.read_orb().await?;
    }
    peer.fence().await?;
    Ok(peer.orbs.iter().map(|(&id, &(_, v))| (v, id)).collect())
}

async fn check_orb_landing(peer: &mut Peer, first: bool) -> Result<()> {
    let markers = orb_markers(peer, SURVIVORS.len()).await?;
    let left: Vec<_> = markers
        .iter()
        .filter_map(|(&v, id)| (!peer.removed.contains(id)).then_some(v))
        .collect();
    assert_eq!(left, SURVIVORS);
    let pos = |v| peer.movement[&markers[&v]];
    for v in [1, 4, 6, 9, 14] {
        assert_eq!(pos(v)[1], 132, "orb {v}");
    }
    assert_eq!(pos(13), [144, 100, 240]);
    assert_eq!(pos(31), [176, 100, 240]);
    assert!(
        pos(11)[0] > 210 && pos(12)[0] < 76,
        "{:?} {:?}",
        pos(11),
        pos(12)
    );
    if first {
        assert!(
            peer.velocities
                .iter()
                .any(|(id, v)| *id == markers[&8] && v[1] == 1568)
        );
    }
    Ok(())
}

#[tokio::test]
async fn orb_hazards_and_currents_survive_a_fresh_viewer_and_restart() -> Result<()> {
    timeout(Duration::from_secs(24), async {
        let dir = tempfile::tempdir()?;
        orb_course(dir.path())?;
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_ORB_COURSE") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        let ids = orb_markers(&mut a, 32).await?;
        assert_eq!(ids, orb_markers(&mut b, 32).await?);
        for peer in [&mut a, &mut b] {
            for (&v, &id) in &ids {
                if !SURVIVORS.contains(&v) {
                    peer.wait_destroyed(id).await?;
                }
            }
            check_orb_landing(peer, true).await?;
        }
        let mut late = Peer::join(game.addr, "Chief").await?;
        check_orb_landing(&mut late, false).await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        for name in ["Builder", "Watcher"] {
            let mut returned = Peer::join(game.addr, name).await?;
            check_orb_landing(&mut returned, false).await?;
        }
        game.stop().await
    })
    .await?
}

// A deterministic supplement to the wire test, including a reload while burning.
#[test]
fn orb_lava_damage_timing_and_native_fire_match_the_original_course() -> Result<()> {
    let dir = tempfile::tempdir()?;
    orb_course(dir.path())?;
    for range in [1..=90, 91..=150] {
        let mut world = World::open(dir.path())?;
        let (view, _) = world.view(1, (0, 0), 0, &Default::default())?.unwrap();
        for tick in range {
            world.move_drops(1, &[])?;
            world.age_drops(1)?;
            let alive = world.visible_drops(&view);
            // First twelve have 1 through 12 health. Last four are depth controls.
            for (i, delay) in [0, 1, 1, 2, 13, 23, 26, 27, 28, 40, 41, 42, 1, 14, 2, 1]
                .into_iter()
                .enumerate()
            {
                let v = 15 + i as i16;
                assert_eq!(
                    alive
                        .iter()
                        .any(|item| item.is_orb() && item.spawn().ends_with(&v.to_be_bytes())),
                    tick < 75 + delay,
                    "v={v} tick={tick}"
                );
            }
        }
        world.save_time(0)?;
    }
    let file = std::fs::File::open(dir.path().join("region/r.0.0.mca"))?;
    let mut region = fastanvil::Region::from_stream(file)?;
    let nbt: Value = fastnbt::from_bytes(&region.read_chunk(0, 0)?.unwrap())?;
    let Value::Compound(root) = nbt else {
        unreachable!()
    };
    let Value::Compound(level) = &root["Level"] else {
        unreachable!()
    };
    let Value::List(list) = &level["Entities"] else {
        unreachable!()
    };
    for (v, hp, fire) in [(8, 44, 95), (31, 5, -1)] {
        assert!(list.iter().any(|entity| matches!(entity,Value::Compound(t)
            if t.get("Value")==Some(&Value::Short(v)) && t["Health"]==Value::Short(hp) && t["Fire"]==Value::Short(fire))),"v={v}");
    }
    Ok(())
}

fn orb_web_course(dir: &Path) -> Result<()> {
    let mut w = World::open(dir)?;
    let mut terrain = Vec::new();
    let mut orbs = Vec::new();
    for z in [2, 6, 10, 14] {
        for x in [2, 6, 10, 14] {
            let value = orbs.len() as i16 + 1;
            if x < 14 && z != 14 {
                let layers = match z {
                    2 => 5..=8,
                    6 => 5..=5,
                    _ => 4..=4,
                };

                for h in layers {
                    terrain.push((p(x, h, z), 30, 0));
                }
            }
            let cx = match (z, x) {
                (2 | 6, 2) => 2. - 0.125 + 0.0015,
                (2 | 6, 6) => 6. - 0.125 + 0.0005,
                _ => f64::from(x) + 0.5,
            };
            let (height, speed) = match x {
                2 => (16., 0.),
                6 => (8.5, 0.),
                _ => (4.126, 0.24),
            };
            orbs.push(encounters::native_mob(
                "XPOrb",
                [cx, height, f64::from(z) + 0.5],
                &[
                    (
                        "Motion",
                        Value::List([speed, 0., 0.].map(Value::Double).to_vec()),
                    ),
                    ("Rotation", Value::List(vec![Value::Float(0.); 2])),
                    ("Value", Value::Short(value)),
                    ("Health", Value::Short(5)),
                    ("Age", Value::Short(16)),
                    ("Fire", Value::Short(-1)),
                ],
            ));
        }
    }
    w.fixture_blocks(&terrain)?;
    for (name, x) in [("builder", 2.5), ("watcher", 5.5), ("chief", 7.5)] {
        supplies(&w, name, [x, 4., -8.5], &[])?;
    }
    drop(w);
    encounters::seed_entities(dir, orbs)?;
    if let Some(out) = std::env::var_os("KOUSAKA_QA_ORB_WEB") {
        export_region_fixture(dir, Path::new(&out))?;
    }
    Ok(())
}

async fn check_webbed_orbs(peer: &mut Peer) -> Result<()> {
    let ids = orb_markers(peer, 16).await?;
    let pos = |v| peer.movement[&ids[&v]];
    for (v, y) in [(1, 276), (5, 178), (9, 157), (10, 147)] {
        assert!((pos(v)[1] - y).abs() <= 7, "orb {v} at {:?}", pos(v));
    }
    for v in [2, 3, 4, 6, 7, 8, 11, 12, 13, 14, 15, 16] {
        assert_eq!(pos(v)[1], 132, "orb {v}");
    }
    assert_eq!(pos(11), [344, 132, 336]);
    assert_eq!(pos(15), [354, 132, 464]);
    Ok(())
}

#[tokio::test]
async fn orb_webs_slow_falls_and_sideways_motion_across_restart() -> Result<()> {
    timeout(Duration::from_secs(25), async {
        let dir = tempfile::tempdir()?;
        orb_web_course(dir.path())?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        let ids = orb_markers(&mut a, 16).await?;
        assert_eq!(ids, orb_markers(&mut b, 16).await?);
        for peer in [&mut a, &mut b] {
            peer.mob_position(ids[&13], |v| v[1] == 132).await?;
            check_webbed_orbs(peer).await?;
        }
        let mut c = Peer::join(game.addr, "Chief").await?;
        check_webbed_orbs(&mut c).await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        for name in ["Builder", "Watcher"] {
            let mut peer = Peer::join(game.addr, name).await?;
            check_webbed_orbs(&mut peer).await?;
        }
        game.stop().await
    })
    .await?
}
