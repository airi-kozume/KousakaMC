//! Probe the edges of thin block collision shapes with small falling item stacks.
use super::*;
use crate::{inventory::Item, world::World};
use environment::{p, supplies};
use fastnbt::Value;

// Each row has five cells, separated by three blocks to leave room for
// neighboring supports. The X offsets include paired edge tests.
const GROUND_GRID: [(u8, u8, f64); 25] = [
    (88, 0, 0.5),
    (120, 0, 0.5),
    (120, 4, 0.5),
    (54, 2, 0.5),
    (54, 2, 1.0626),
    (26, 0, 0.5),
    (60, 7, 0.5),
    (93, 0, 0.5),
    (120, 4, 0.1874),
    (111, 0, 0.5),
    (78, 0, 0.5),
    (78, 1, 0.5),
    (78, 2, 0.5),
    (78, 3, 0.5),
    (78, 4, 0.5),
    (78, 5, 0.5),
    (78, 6, 0.5),
    (78, 7, 0.5),
    (120, 4, 0.1876),
    (54, 2, 0.5),
    (1, 0, 0.5),
    (0, 0, 0.5),
    (120, 4, 0.8124),
    (120, 4, 0.8126),
    (54, 2, 1.0624),
];

fn ledges(kind: u8) -> Vec<(u8, f64, f64)> {
    let mut samples = Vec::new();
    if matches!(kind, 85 | 113) {
        return [
            (0.5, 0.5),
            (0.2499, 0.5),
            (0.2501, 0.5),
            (0.5, 0.15),
            (0.8, 0.2499),
            (0.8, 0.2501),
            (0.5, 0.8),
            (0.8, 0.8),
        ]
        .into_iter()
        .chain([(0.2, 0.5); 17])
        .map(|(x, z)| (0, x, z))
        .collect();
    }
    if kind == 88 {
        return GROUND_GRID.iter().map(|&(_, m, x)| (m, x, 0.5)).collect();
    }
    if matches!(kind, 116 | 117) {
        for d in [
            0.0, 0.0625, 0.1874, 0.1876, 0.2499, 0.2501, 0.3124, 0.3126, 0.3749, 0.3751, 0.4374,
            0.4376, 0.5, 0.6874, 0.6876, 0.9375,
        ] {
            samples.push((0, d, 0.5));
        }
        for d in [0.3124, 0.3126, 0.6874, 0.6876] {
            samples.push((0, 0.5, d));
        }
        return samples;
    }
    if matches!(kind, 101 | 102) {
        return [
            (0.15, 0.15),
            (0.15, 0.3124),
            (0.15, 0.3126),
            (0.3124, 0.15),
            (0.3126, 0.15),
            (0.3749, 0.5),
            (0.3751, 0.5),
            (0.5, 0.15),
        ]
        .into_iter()
        .chain([(0.2, 0.5); 12])
        .chain([
            (0.5, 0.75),
            (0.5, 0.75),
            (0.75, 0.5),
            (0.75, 0.5),
            (0.5, 0.75),
        ])
        .map(|(x, z)| (0, x, z))
        .collect();
    }
    if kind == 53 {
        for m in 0..4 {
            for d in [0.3749, 0.3751] {
                let d = if m & 1 == 0 { d } else { 1. - d };
                samples.push(if m < 2 { (m, d, 0.5) } else { (m, 0.5, d) });
            }
        }
        for m in 4..16 {
            samples.push((m, 0.25, 0.25));
        }
        return samples;
    }
    if kind == 44 {
        return (0..20)
            .map(|i| ((i % 6) + if (6..12).contains(&i) { 8 } else { 0 }, 0.5, 0.5))
            .collect();
    }
    for m in 0..8 {
        samples.push((m, 0.5, 0.5));
    }
    for m in 0..4 {
        for dist in if kind != 96 {
            [0.2499, 0.2501]
        } else {
            [0.3124, 0.3126]
        } {
            let xy = if kind == 107 {
                if m & 1 == 0 { (0.5, dist) } else { (dist, 0.5) }
            } else {
                match m {
                    0 => (0.5, 1. - dist),
                    1 => (0.5, dist),
                    2 => (1. - dist, 0.5),
                    _ => (dist, 0.5),
                }
            };
            samples.push((if kind == 107 { m } else { m | 4 }, xy.0, xy.1));
        }
    }
    for m in 8..12 {
        samples.push((m, 0.5, 0.5));
    }
    if kind == 118 {
        for sample in &mut samples {
            sample.0 &= 3;
        }
    }
    samples
}

fn platform(dir: &Path, kind: u8) -> Result<()> {
    let mut terrain = Vec::new();
    let mut fleet = Vec::new();
    let mut w = World::open(dir)?;
    for (i, (meta, u, v)) in ledges(kind).into_iter().enumerate() {
        let x = 2 + 3 * (i as i32 % 5);
        let z = 2 + 3 * (i as i32 / 5);
        let block = p(x, 4, z);
        let id = match kind {
            53 => [53, 67, 108, 109, 114][i % 5],
            44 if i >= 12 => 43,
            88 => GROUND_GRID[i].0,
            _ => kind,
        };
        if kind == 88 {
            match id {
                26 => terrain.push((p(x, 4, z + 1), 26, 8)),
                // Irrigation must be at soil level or one above. Keep the
                // basin off the walking line and away from all drop probes.
                60 => terrain.extend([
                    (p(9, 4, 1), 9, 0),
                    (p(8, 4, 1), 1, 0),
                    (p(10, 4, 1), 1, 0),
                    (p(9, 4, 0), 1, 0),
                    (p(9, 4, 2), 1, 0),
                ]),
                111 => terrain.push((p(x, 3, z), 9, 0)),
                54 if i == 19 => terrain.push((p(x - 1, 4, z), 54, 2)),
                _ => {}
            }
        }
        terrain.push((block, id, meta));
        if matches!(kind, 85 | 113) {
            if matches!(i, 4 | 5 | 7) {
                terrain.push((p(x + 1, 4, z), kind, 0));
            }
            if matches!(i, 6 | 7) {
                terrain.push((p(x, 4, z + 1), kind, 0));
            }
            if i >= 8 {
                let (id, data) = [
                    (1, 0),
                    (20, 0),
                    (85, 0),
                    (113, 0),
                    (107, 0),
                    (107, 1),
                    (107, 4),
                    (107, 5),
                    (44, 0),
                    (43, 0),
                    (53, 0),
                    (18, 4),
                    (89, 0),
                    (86, 0),
                    (91, 0),
                    (103, 0),
                    (102, 0),
                ][i - 8];
                terrain.push((p(x - 1, 4, z), id, data));
            }
        }
        if matches!(kind, 101 | 102) {
            if (5..20).contains(&i) {
                terrain.push((p(x + 1, 4, z), kind, 0));
            }
            if (8..20).contains(&i) {
                // Keep glowstone far enough from ice that random ticks cannot
                // flood the adjacent marker during the landing measurement.
                let other = [0, 1, 89, 203 - kind, kind, 44, 43, 85, 53, 18, 79, 20][i - 8];
                terrain.push((p(x - 1, 4, z), other, if other == 18 { 4 } else { 0 }));
            }
            if matches!(i, 20 | 23) {
                terrain.push((p(x, 4, z - 1), kind, 0));
            }
            if matches!(i, 21 | 24) {
                terrain.push((p(x, 4, z + 1), kind, 0));
            }
            if i >= 22 {
                terrain.push((p(x - 1, 4, z), kind, 0));
            }
        }
        if kind == 96 {
            terrain.push((block.adjacent(((meta & 3) + 2) ^ 1).unwrap(), 1, 0));
        }
        fleet.push(encounters::native_mob(
            "Item",
            [f64::from(x) + u, 7., f64::from(z) + v],
            &[
                ("Motion", Value::List(vec![Value::Double(0.); 3])),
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
    encounters::seed_entities(dir, fleet)?;
    if let Some(out) = std::env::var_os("KOUSAKA_QA_SHAPES") {
        export_region_fixture(dir, &Path::new(&out).join(kind.to_string()))?;
    }
    Ok(())
}

const GATE: [i32; 20] = [
    180, 180, 180, 180, 132, 132, 132, 132, 132, 180, 132, 180, 132, 180, 132, 180, 180, 180, 180,
    180,
];
const HATCH: [i32; 20] = [
    138, 138, 138, 138, 132, 132, 132, 132, 164, 132, 164, 132, 164, 132, 164, 132, 138, 138, 138,
    138,
];

async fn check_ledge(kind: u8, heights: &[i32]) -> Result<()> {
    let dir = tempfile::tempdir()?;
    platform(dir.path(), kind)?;
    let game = Running::start(dir.path()).await?;
    let mut a = Peer::join(game.addr, "Builder").await?;
    if kind == 88 {
        // Draw the farmland cell (5,4,5) before the second player joins.
        game.state.upgrade().unwrap().replay_plant_ticks(4917)?;
    }
    if matches!(kind, 101 | 102) {
        let state = game.state.upgrade().unwrap();
        // First draws at (7,4,11) and (10,4,11) in the origin section.
        state.replay_plant_ticks(4518)?;
        state.replay_plant_ticks(3688)?;
    }
    tokio::time::sleep(Duration::from_millis(1700)).await;
    let mut b = Peer::join(game.addr, "Watcher").await?;
    for peer in [&mut a, &mut b] {
        let drops = peer.expect_drops(264, heights.len()).await?;
        if matches!(kind, 101 | 102) {
            assert_eq!(peer.at(7, 4, 11).id, 18);
            let ice = peer.at(10, 4, 11);
            assert_eq!(ice.id, 79);
            assert!(ice.light < 9, "ice light {}", ice.light);
        }
        let mut observed = vec![0; heights.len()];
        for (id, _, _) in drops {
            let [x, y, z] = peer.movement[&id];
            let cell = (x / 32 - 2) / 3 + (z / 32 - 2) / 3 * 5;
            observed[cell as usize] = y;
        }
        assert_eq!(observed, heights);
    }
    if kind == 88 {
        walk_grid(&mut a, &mut b, heights).await?;
    }
    game.stop().await
}

#[tokio::test]
async fn falling_items_probe_gate_edges_and_the_open_and_closed_trapdoor_faces() -> Result<()> {
    for (kind, heights) in [(107, &GATE), (96, &HATCH)] {
        timeout(Duration::from_secs(14), check_ledge(kind, heights)).await??;
    }
    Ok(())
}

async fn walk(kind: u8, top: f64) -> Result<()> {
    let dir = tempfile::tempdir()?;
    {
        let mut w = World::open(dir.path())?;
        let alternate = if matches!(kind, 96 | 107) { 4 } else { 0 };
        let mut blocks = vec![(p(2, 4, 2), kind, 0), (p(5, 4, 2), kind, alternate)];
        if kind == 96 {
            for x in [2, 5] {
                blocks.push((p(x, 4, 3), 1, 0));
            }
        }
        w.fixture_blocks(&blocks)?;
        supplies(&w, "builder", [2.5, 4., 0.5], &[])?;
        supplies(&w, "watcher", [5.5, 4., 0.5], &[])?;
    }
    let game = Running::start(dir.path()).await?;
    let mut a = Peer::join(game.addr, "Builder").await?;
    let mut b = Peer::join(game.addr, "Watcher").await?;
    a.step([2.5, 4., 1.5], true).await?;
    b.mob_position(a.entity, |pos| pos[2] == 48).await?;
    let start = a.corrections;
    a.step([2.5, 4., 2.5], true).await?;
    a.fence().await?;
    assert_eq!(a.corrections, start + 1);
    b.fence().await?;
    assert_eq!(b.movement[&a.entity][2], 48);
    a.step([2.5, top, 2.5], true).await?;
    b.mob_position(a.entity, |pos| pos[1] == (top * 32.) as i32 && pos[2] == 80)
        .await?;
    a.step([2.5, top - 0.0624, 2.5], true).await?;
    a.fence().await?;
    assert_eq!(a.corrections, start + 1);
    a.step([2.5, top - 0.0626, 2.5], true).await?;
    a.fence().await?;
    assert_eq!(a.corrections, start + 2);
    let (x, y) = match kind {
        96 | 107 => (5.5, 4.),
        117 => (5., 4.125),
        _ => (5.5, top),
    };
    b.step([x, y, 2.5], true).await?;
    a.mob_position(b.entity, |pos| {
        pos == [(x * 32.) as i32, (y * 32.) as i32, 80]
    })
    .await?;
    if kind == 117 {
        let count = b.corrections;
        for (x, y, expected) in [
            (5., 4.0626, 0),
            (5., 4.0624, 1),
            (5.1999, 4.125, 1),
            (5.2001, 4.125, 2),
        ] {
            b.step([x, y, 2.5], true).await?;
            b.fence().await?;
            assert_eq!(b.corrections, count + expected, "at {x},{y}");
        }
        // A player's full width needs to clear the post on rejoin.
        b.step([5., 4.125, 2.5], true).await?;
        b.fence().await?;
    }
    game.stop().await?;
    let game = Running::start(dir.path()).await?;
    let a = Peer::join(game.addr, "Builder").await?;
    let b = Peer::join(game.addr, "Watcher").await?;
    assert_eq!(a.entry_y, top);
    assert_eq!(b.entry_y, y);
    game.stop().await
}

#[tokio::test]
async fn closed_hinges_correct_overlap_and_open_hinges_admit_a_player_through_the_center()
-> Result<()> {
    for (kind, top) in [(107, 5.5), (96, 4.1875)] {
        timeout(Duration::from_secs(15), walk(kind, top)).await??;
    }
    Ok(())
}

#[tokio::test]
async fn cauldron_bottom_and_four_lips_catch_drops_at_every_fill_level() -> Result<()> {
    let heights = [
        142, 142, 142, 142, 142, 142, 142, 142, 164, 142, 164, 142, 164, 142, 164, 142, 142, 142,
        142, 142,
    ];
    timeout(Duration::from_secs(14), check_ledge(118, &heights)).await?
}

#[tokio::test]
async fn walk_into_a_cauldron_and_restart_with_feet_on_its_floor() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open(dir.path())?;
            w.fixture_blocks(&[(p(2, 4, 2), 118, 0), (p(5, 4, 2), 118, 3)])?;
            supplies(&w, "builder", [2.5, 4., 0.5], &[])?;
            supplies(&w, "watcher", [5.5, 4., 0.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        let start = a.corrections;
        a.step([2.5, 5., 2.5], true).await?;
        b.mob_position(a.entity, |p| p == [80, 160, 80]).await?;
        a.step([2.5, 4.3125, 2.5], true).await?;
        b.mob_position(a.entity, |p| p == [80, 138, 80]).await?;
        for (x, y, expected) in [
            (2.5, 4.2501, 0),
            (2.5, 4.2499, 1),
            (2.3626, 4.3125, 1),
            (2.3624, 4.3125, 2),
            (2.125, 4.3125, 3),
            (2.125, 5., 3),
            (2.5, 4.3125, 3),
        ] {
            a.step([x, y, 2.5], true).await?;
            a.fence().await?;
            assert_eq!(a.corrections, start + expected);
        }
        b.step([5.125, 5., 2.5], true).await?;
        a.mob_position(b.entity, |p| p[1] == 160 && p[2] == 80)
            .await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let a = Peer::join(game.addr, "Builder").await?;
        let b = Peer::join(game.addr, "Watcher").await?;
        assert_eq!(a.entry_y, 4.3125);
        assert_eq!(b.entry_y, 5.);
        game.stop().await
    })
    .await?
}

fn stair_walk(dir: &Path) -> Result<()> {
    let mut w = World::open(dir)?;
    let mut terrain = Vec::new();
    let mut fleet = Vec::new();
    for z in [4, 8, 12] {
        for (x, id, m) in [
            (14, 44, 0),
            (15, 53, 0),
            (16, 44, 8),
            (17, 67, 1),
            (18, 44, 0),
        ] {
            terrain.push((p(x, 4, z), id, m));
        }
        if z != 8 {
            let x = if z == 4 { 14.7499 } else { 14.7501 };
            fleet.push(encounters::native_mob(
                "Boat",
                [x, 7., f64::from(z) + 0.5],
                &[
                    ("Motion", Value::List(vec![Value::Double(0.); 3])),
                    ("Rotation", Value::List(vec![Value::Float(0.); 2])),
                ],
            ));
        }
    }
    for x in 2..=5 {
        terrain.push((p(x, 3, 9), 44, 0));
        terrain.push(if x == 4 {
            (p(x, 5, 9), 108, 4)
        } else {
            (p(x, 5, 9), 44, 8)
        });
    }
    w.fixture_blocks(&terrain)?;
    supplies(&w, "builder", [13.5, 4., 8.5], &[])?;
    supplies(&w, "watcher", [1.5, 4., 9.5], &[])?;
    drop(w);
    encounters::seed_entities(dir, fleet)?;
    if let Some(out) = std::env::var_os("KOUSAKA_QA_SHAPES") {
        export_region_fixture(dir, &Path::new(&out).join("stairs"))?;
    }
    Ok(())
}
#[tokio::test]
async fn five_stair_materials_and_six_slabs_catch_drops_on_their_actual_treads() -> Result<()> {
    let stairs = [
        148, 164, 148, 164, 148, 164, 148, 164, 164, 164, 164, 164, 148, 164, 148, 164, 164, 164,
        164, 164,
    ];
    let mut slabs = [164; 20];
    slabs[..6].fill(148);
    for (id, heights) in [(53, &stairs), (44, &slabs)] {
        timeout(Duration::from_secs(14), check_ledge(id, heights)).await??;
    }
    Ok(())
}

#[tokio::test]
async fn climb_over_a_chunk_edge_then_walk_under_an_inverted_stair_and_resume() -> Result<()> {
    timeout(Duration::from_secs(19), async {
        let dir = tempfile::tempdir()?;
        stair_walk(dir.path())?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        tokio::time::sleep(Duration::from_millis(1600)).await;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        while b.objects.iter().filter(|o| o.kind == 1).count() < 2 {
            b.packet(0x17).await?;
            b.read_object().await?;
        }
        // A late viewer sees the two boats land on opposite sides of the
        // vertical face, their horizontal centers only 0.0002 apart.
        let mut hulls = b
            .objects
            .iter()
            .filter_map(|o| (o.kind == 1).then_some(o.pos))
            .collect::<Vec<_>>();
        hulls.sort();
        assert_eq!(hulls, [[471, 153, 144], [472, 169, 400]]);
        let start = a.corrections;
        for (x, y, count) in [
            (14.5, 4.5, 0),
            (15.2, 4.5, 0),
            (15.2624, 4.5, 0),
            (15.2626, 4.5, 1),
            (15.5, 5., 1),
            (16.5, 5., 1),
            (17.2, 5., 1),
            (17.8, 4.5, 1),
            (18.5, 4.5, 1),
            (19.5, 4., 1),
        ] {
            a.step([x, y, 8.5], true).await?;
            a.fence().await?;
            assert_eq!(a.corrections, start + count, "at {x},{y}");
            if x != 15.2626 && x != 15.2624 {
                b.mob_position(a.entity, |p| {
                    p[0] == (x * 32.) as i32 && p[1] == (y * 32.) as i32
                })
                .await?;
            }
        }
        let start = b.corrections;
        for (x, count) in [(2.5, 0), (3.5, 0), (4.2, 0), (4.5, 1)] {
            b.step([x, 3.5, 9.5], true).await?;
            b.fence().await?;
            assert_eq!(b.corrections, start + count);
        }
        a.mob_position(b.entity, |p| p == [134, 112, 304]).await?;
        a.step([15.2, 4.5, 8.5], true).await?;
        a.fence().await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let a = Peer::join(game.addr, "Builder").await?;
        let b = Peer::join(game.addr, "Watcher").await?;
        assert_eq!(a.entry_y, 4.5);
        assert_eq!(b.entry_y, 3.5);
        game.stop().await
    })
    .await?
}

fn ladders(dir: &Path) -> Result<()> {
    let mut w = World::open_mode(dir, Some(crate::config::Mode::Survival))?;
    let mut terrain = vec![];
    let mut markers = vec![];
    for x in [2, 5, 8] {
        for y in 4..10 {
            terrain.push((p(x, y, 4), 1, 0));
            terrain.push((
                p(x, y, 3),
                if x == 8 { 106 } else { 65 },
                if x == 8 { 1 } else { 2 },
            ));
        }
    }
    for face in 2..=5 {
        for (i, d) in [0.2499, 0.2501, 0.3124, 0.3126].into_iter().enumerate() {
            let x = 2 + (i as i32) * 3;
            let z = 6 + i32::from(face - 2) * 3;
            let block = p(x, 4, z);
            terrain.push((block.adjacent(face ^ 1).unwrap(), 1, 0));
            terrain.push((block, 65, face));
            let mut pos = [x as f64 + 0.5, 7., z as f64 + 0.5];
            pos[if face < 4 { 2 } else { 0 }] += if face & 1 == 0 { 0.5 - d } else { d - 0.5 };
            markers.push(encounters::native_mob(
                "Item",
                pos,
                &[
                    ("Motion", Value::List(vec![Value::Double(0.); 3])),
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
    }
    w.fixture_blocks(&terrain)?;
    supplies(&w, "builder", [2.5, 4., 0.5], &[])?;
    supplies(&w, "watcher", [5.5, 4., 0.5], &[])?;
    drop(w);
    encounters::seed_entities(dir, markers)?;
    if let Some(out) = std::env::var_os("KOUSAKA_QA_SHAPES") {
        export_region_fixture(dir, &Path::new(&out).join("65"))?;
    }
    Ok(())
}

async fn climb(peer: &mut Peer, x: f64, up: bool) -> Result<()> {
    let ticks = if up { 30 } else { 40 };
    for i in 1..=ticks {
        let y = if up {
            4. + f64::from(i) * 0.2
        } else {
            10. - f64::from(i) * 0.15
        };
        peer.step([x, y, 3.5], !up && i == ticks).await?;
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    peer.fence().await
}

#[tokio::test]
async fn ladder_course_checks_four_offsets_and_two_climbers_against_a_free_fall() -> Result<()> {
    timeout(Duration::from_secs(28), async {
        let dir = tempfile::tempdir()?;
        ladders(dir.path())?;
        let game =
            Running::configured(dir.path(), &[], Some(crate::config::Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        tokio::time::sleep(Duration::from_millis(1700)).await;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        let vulnerable = tokio::time::Instant::now() + Duration::from_millis(3100);
        let mut heights = [0; 16];
        for (id, _, _) in b.expect_drops(264, 16).await? {
            let [x, y, z] = b.movement[&id];
            let i = (x / 32 - 2) / 3 + (z / 32 - 6) / 3 * 4;
            heights[i as usize] = y;
        }
        assert_eq!(heights.as_slice(), [164, 132, 132, 132].repeat(4));
        let start = a.corrections;
        for (z, corrections) in [(2.5, 0), (3.5, 0), (3.6374, 0), (3.6376, 1), (3.5, 1)] {
            a.step([2.5, 4., z], true).await?;
            a.fence().await?;
            assert_eq!(a.corrections, start + corrections, "at {z}");
        }
        b.step([5.5, 4., 3.5], true).await?;
        tokio::try_join!(climb(&mut a, 2.5, true), climb(&mut b, 5.5, true))?;
        a.mob_position(b.entity, |p| p == [176, 320, 112]).await?;
        b.mob_position(a.entity, |p| p == [80, 320, 112]).await?;
        // The late observer must leave the three-second spawn protection
        // window before stepping off the ladder for the free-fall control.
        tokio::time::sleep_until(vulnerable).await;
        b.step([6.5, 10., 3.5], false).await?;
        tokio::try_join!(climb(&mut a, 2.5, false), survival::fall_onto(&mut b, 4.))?;
        a.mob_position(b.entity, |p| p == [208, 128, 112]).await?;
        a.status(b.entity, 2).await?;
        b.mob_position(a.entity, |p| p == [80, 128, 112]).await?;
        assert_eq!(b.vitals.unwrap().0, 17);
        assert_eq!(a.vitals.unwrap().0, 20);
        assert_eq!(a.at(8, 4, 3).id, 106);
        a.step([8.5, 4., 3.5], true).await?;
        climb(&mut a, 8.5, true).await?;
        b.mob_position(a.entity, |p| p == [272, 320, 112]).await?;
        climb(&mut a, 8.5, false).await?;
        b.mob_position(a.entity, |p| p == [272, 128, 112]).await?;
        assert_eq!(a.corrections, start + 1);
        assert_eq!(a.vitals.unwrap().0, 20);
        game.stop().await
    })
    .await?
}

fn door_grid(dir: &Path, kind: u8) -> Result<()> {
    let mut w = World::open(dir)?;
    let mut blocks = Vec::new();
    let mut items = Vec::new();
    for i in 0u8..16 {
        let x = 2 + 3 * i32::from(i % 4);
        let z = 2 + 3 * i32::from(i / 4);
        blocks.push((p(x, 4, z), kind, i & 7));
        blocks.push((p(x, 5, z), kind, 8 | (i >> 3)));
        for side in 0..4 {
            let mut pos = [f64::from(x) + 0.5, 7., f64::from(z) + 0.5];
            let axis = if side % 2 == 0 { 0 } else { 2 };
            pos[axis] += if side < 2 { -0.1876 } else { 0.1876 };
            items.push(encounters::native_mob(
                "Item",
                pos,
                &[
                    ("Motion", Value::List(vec![Value::Double(0.); 3])),
                    ("Rotation", Value::List(vec![Value::Float(0.); 2])),
                    (
                        "Item",
                        Value::Compound(Item::new(263 + side, 1, 0).native_stack()?),
                    ),
                    ("Health", Value::Short(5)),
                    ("Age", Value::Short(30)),
                ],
            ));
        }
    }
    w.fixture_blocks(&blocks)?;
    supplies(&w, "builder", [2.5, 4., 0.5], &[])?;
    supplies(&w, "watcher", [5.5, 4., 0.5], &[])?;
    drop(w);
    encounters::seed_entities(dir, items)?;
    if let Some(out) = std::env::var_os("KOUSAKA_QA_SHAPES") {
        export_region_fixture(dir, &Path::new(&out).join(kind.to_string()))?;
    }
    Ok(())
}

#[tokio::test]
async fn door_ledge_follows_both_halves_in_all_wood_and_iron_states() -> Result<()> {
    let faces = [0, 1, 2, 3, 1, 2, 3, 0, 0, 1, 2, 3, 3, 0, 1, 2];
    for kind in [64, 71] {
        timeout(Duration::from_secs(14), async {
            let dir = tempfile::tempdir()?;
            door_grid(dir.path(), kind)?;
            let game = Running::start(dir.path()).await?;
            let mut a = Peer::join(game.addr, "Builder").await?;
            tokio::time::sleep(Duration::from_millis(1700)).await;
            let mut b = Peer::join(game.addr, "Watcher").await?;
            for peer in [&mut a, &mut b] {
                for side in 0..4 {
                    let drops = peer.expect_drops(263 + side, 16).await?;
                    let mut heights = [0; 16];
                    for (id, _, _) in drops {
                        let [x, y, z] = peer.movement[&id];
                        let i = (x / 32 - 2) / 3 + (z / 32 - 2) / 3 * 4;
                        heights[i as usize] = y;
                    }
                    assert_eq!(
                        heights,
                        faces.map(|face| if face == side { 196 } else { 132 }),
                        "kind {kind} side {side}"
                    );
                }
            }
            game.stop().await
        })
        .await??;
    }
    Ok(())
}

#[tokio::test]
async fn paired_wood_doors_swing_clear_across_a_chunk_boundary_and_restart() -> Result<()> {
    timeout(Duration::from_secs(19), async {
        let dir = tempfile::tempdir()?;
        let w = World::open(dir.path())?;
        supplies(&w, "builder", [15.5, 4., 12.5], &[])?;
        supplies(&w, "watcher", [16.5, 4., 12.5], &[])?;
        drop(w);
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        a.select(324, 0).await?;
        for (x, hinge) in [(16, 8), (15, 9)] {
            a.use_face(x, 3, 14, 1).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([x, 4, 14], 64, 1).await?;
                peer.expect_change([x, 5, 14], 64, hinge).await?;
            }
        }
        let start = a.corrections;
        a.step([15.5, 4., 13.5], true).await?;
        b.mob_position(a.entity, |p| p[2] == 432).await?;
        a.step([15.5, 4., 14.125], true).await?;
        a.fence().await?;
        assert_eq!(a.corrections, start + 1);
        for (x, y, hinge) in [(15, 5, 9), (16, 4, 8)] {
            a.use_face(x, y, 14, 2).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([x, 4, 14], 64, 5).await?;
                peer.expect_change([x, 5, 14], 64, hinge).await?;
            }
        }
        for (x, z, count) in [
            (16., 14.125, 1),
            (16., 14.5, 1),
            (15.4251, 14.5, 1),
            (15.4249, 14.5, 2),
            (16., 15.5, 2),
            (16., 14.5, 2),
        ] {
            a.step([x, 4., z], true).await?;
            a.fence().await?;
            assert_eq!(a.corrections, start + count, "at {x} {z}");
            b.mob_position(a.entity, |p| {
                p[0] == (x * 32.) as i32 && p[2] == (z * 32.) as i32
            })
            .await?;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        for name in ["Builder", "Watcher"] {
            let peer = Peer::join(game.addr, name).await?;
            assert_eq!(peer.entry_y, 4.);
            for (x, hinge) in [(16, 8), (15, 9)] {
                assert_eq!(peer.at(x, 4, 14).meta, 5);
                assert_eq!(peer.at(x, 5, 14).meta, hinge);
            }
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn pane_shapes_respond_to_adjacent_materials_and_partial_arms() -> Result<()> {
    for kind in [101, 102] {
        timeout(
            Duration::from_secs(15),
            check_ledge(
                kind,
                &[
                    132, 132, 164, 132, 164, 132, 164, 132, 132, 164, 164, 132, 164, 132, 164, 132,
                    132, 164, 132, 164, 132, 164, 132, 132, 164,
                ],
            ),
        )
        .await??;
    }
    Ok(())
}

#[tokio::test]
async fn a_builder_extends_a_pane_across_a_seam_then_reopens_the_path() -> Result<()> {
    for kind in [101, 102] {
        timeout(Duration::from_secs(18), pane_walk(kind)).await??;
    }
    Ok(())
}

async fn pane_walk(kind: u8) -> Result<()> {
    use crate::config::Mode;
    use enchanted_tools::{equip, mine, tool};
    let dir = tempfile::tempdir()?;
    let id = i16::from(kind);
    {
        let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
        equip(
            &w,
            "builder",
            [14.5, 4., 5.5],
            vec![Item::new(id, 3, 7), tool(278, &[])?, tool(278, &[(33, 1)])?],
        )?;
        supplies(&w, "watcher", [15.85, 4., 7.5], &[])?;
    }
    let game = Running::start(dir.path()).await?;
    let mut a = Peer::join(game.addr, "Builder").await?;
    let mut b = Peer::join(game.addr, "Watcher").await?;
    let start = b.corrections;
    for x in [15, 14, 16] {
        a.use_face(x, 3, 8, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([x, 4, 8], kind, 0).await?;
        }
        if x == 15 {
            b.step([15.15, 4., 8.1999], true).await?;
            b.fence().await?;
            assert_eq!(b.corrections, start);
            b.step([15.15, 4., 8.2001], true).await?;
            b.fence().await?;
            assert_eq!(b.corrections, start + 1);
        }
        b.step([15.85, 4., 8.5], true).await?;
        b.fence().await?;
        let blocked = if x == 16 { 3 } else { 2 };
        assert_eq!(b.corrections, start + blocked, "kind {kind} x {x}");
        if x == 14 {
            a.mob_position(b.entity, |pos| pos[2] == 272).await?;
        }
        b.step([15.85, 4., 7.5], true).await?;
        a.mob_position(b.entity, |pos| pos[2] == 240).await?;
    }
    // A pick recovers bars. Even Silk Touch leaves the glass pane shattered.
    environment::held(&mut a, if kind == 101 { 1 } else { 2 }, 278, 0).await?;
    let now = std::time::Instant::now();
    mine(&mut a, [16, 4, 8]).await?;
    for peer in [&mut a, &mut b] {
        peer.expect_change([16, 4, 8], 0, 0).await?;
    }
    assert!(now.elapsed() >= Duration::from_millis(if kind == 101 { 800 } else { 330 }));
    if kind == 101 {
        let drop = a.spawned_item((101, 1, 0)).await?;
        assert_eq!(drop, b.spawned_item((101, 1, 0)).await?);
    } else {
        assert!(b.observed_drops(id).await?.is_empty());
        assert!(a.observed_drops(id).await?.is_empty());
    }
    b.step([15.85, 4., 8.5], true).await?;
    b.fence().await?;
    assert_eq!(b.corrections, start + 3);
    a.mob_position(b.entity, |pos| pos[2] == 272).await?;
    game.stop().await?;
    let game = Running::start(dir.path()).await?;
    let b = Peer::join(game.addr, "Watcher").await?;
    assert_eq!(b.entry_y, 4.);
    assert_eq!(b.at(15, 4, 8).id, u16::from(kind));
    assert_eq!(b.at(16, 4, 8).id, 0);
    game.stop().await
}

#[tokio::test]
async fn fence_shapes_join_posts_gates_and_opaque_neighbors() -> Result<()> {
    for kind in [85, 113] {
        let mut heights = [
            180, 132, 180, 132, 132, 180, 180, 180, 180, 132, 132, 132, 180, 180, 180, 180, 132,
            180, 132, 132, 132, 132, 132, 132, 132,
        ];
        heights[if kind == 85 { 10 } else { 11 }] = 180;
        timeout(Duration::from_secs(15), check_ledge(kind, &heights)).await??;
    }
    Ok(())
}

#[tokio::test]
async fn survival_fences_follow_the_gate_to_the_next_chunk() -> Result<()> {
    for kind in [85, 113] {
        timeout(Duration::from_secs(18), fence_walk(kind)).await??;
    }
    Ok(())
}

async fn fence_walk(kind: u8) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let id = i16::from(kind);
    let tool = if kind == 85 { 279 } else { 278 };
    {
        let w = World::open_mode(dir.path(), Some(crate::config::Mode::Survival))?;
        supplies(
            &w,
            "builder",
            [14.5, 4., 5.5],
            &[(id, 2, 7), (107, 1, 0), (tool, 1, 0)],
        )?;
        supplies(&w, "watcher", [15.5, 4., 7.5], &[])?;
    }
    let game = Running::start(dir.path()).await?;
    let mut a = Peer::join(game.addr, "Builder").await?;
    let mut b = Peer::join(game.addr, "Watcher").await?;
    for x in [15, 17] {
        a.use_face(x, 3, 8, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([x, 4, 8], kind, 0).await?;
        }
    }
    let start = b.corrections;
    for (z, y, n) in [
        (8.1374, 4., 0),
        (8.1376, 4., 1),
        (8.5, 5., 2),
        (8.5, 5.5, 2),
        (8.5, 5.4376, 2),
        (8.5, 5.4374, 3),
        (7.5, 4., 3),
    ] {
        b.step([15.5, y, z], true).await?;
        b.fence().await?;
        assert_eq!(b.corrections, start + n, "fence {kind} y {y}, z {z}");
    }
    // An isolated post leaves this passable. An adjacent gate extends
    // its rail to the cell boundary even while the gate is open.
    b.step([15.9, 4., 8.5], true).await?;
    a.mob_position(b.entity, |pos| pos[2] == 272).await?;
    b.step([15.9, 4., 7.5], true).await?;
    a.mob_position(b.entity, |pos| pos[2] == 240).await?;
    environment::held(&mut a, 1, 107, 0).await?;
    a.use_face(16, 3, 8, 1).await?;
    for peer in [&mut a, &mut b] {
        peer.expect_change([16, 4, 8], 107, 0).await?;
    }
    b.use_face(16, 4, 8, 1).await?;
    for peer in [&mut a, &mut b] {
        peer.expect_change([16, 4, 8], 107, 4).await?;
    }
    b.step([15.9, 4., 8.5], true).await?;
    b.fence().await?;
    assert_eq!(b.corrections, start + 4);
    b.step([16.5, 4., 8.5], true).await?;
    a.mob_position(b.entity, |pos| pos[0] == 528 && pos[2] == 272)
        .await?;
    environment::held(&mut a, 2, tool, 0).await?;
    enchanted_tools::mine(&mut a, [17, 4, 8]).await?;
    for peer in [&mut a, &mut b] {
        peer.expect_change([17, 4, 8], 0, 0).await?;
    }
    let drop = a.spawned_item((id, 1, 0)).await?;
    assert_eq!(drop, b.spawned_item((id, 1, 0)).await?);
    b.step([15.5, 5.5, 8.5], true).await?;
    a.mob_position(b.entity, |pos| pos[1] == 176).await?;
    game.stop().await?;
    let game = Running::start(dir.path()).await?;
    let b = Peer::join(game.addr, "Watcher").await?;
    assert_eq!(b.entry_y, 5.5);
    assert_eq!(b.at(15, 4, 8).id, u16::from(kind));
    assert_eq!(b.at(16, 4, 8).meta, 4);
    assert_eq!(b.at(17, 4, 8).id, 0);
    game.stop().await
}

#[tokio::test]
async fn enchanting_table_and_brewing_stand_support_drops_and_players_after_restart() -> Result<()>
{
    let stand = [
        136, 136, 136, 136, 136, 136, 136, 160, 160, 160, 160, 160, 160, 160, 136, 136, 136, 160,
        160, 136,
    ];
    for (kind, top, heights) in [(116, 4.75, [156; 20]), (117, 4.875, stand)] {
        timeout(Duration::from_secs(15), check_ledge(kind, &heights)).await??;
        timeout(Duration::from_secs(15), walk(kind, top)).await??;
    }
    Ok(())
}

#[tokio::test]
async fn assorted_surfaces_separate_snow_layers_and_both_levels_of_an_eye_frame() -> Result<()> {
    let heights = [
        160, 158, 164, 164, 164, 150, 164, 136, 158, 132, 132, 132, 132, 148, 148, 148, 148, 148,
        164, 164, 164, 132, 164, 158, 164,
    ];
    timeout(Duration::from_secs(14), check_ledge(88, &heights)).await?
}

async fn walk_grid(a: &mut Peer, b: &mut Peer, heights: &[i32]) -> Result<()> {
    for (i, &(id, meta, _)) in GROUND_GRID.iter().enumerate() {
        let at = b.at(2 + (i as i32 % 5) * 3, 4, 2 + (i as i32 / 5) * 3);
        assert_eq!((at.id, at.meta), (u16::from(id), meta), "cell {i}");
    }
    for i in [0, 1, 2, 3, 9, 7, 6, 5, 10, 12, 13, 17] {
        let x = 2.5 + (i % 5) as f64 * 3.;
        let z = 2.5 + (i / 5) as f64 * 3.;
        let y = if i == 9 {
            4. + 1. / 64.
        } else {
            f64::from(heights[i] - 4) / 32.
        };
        a.step([x, y, z], true).await?;
        b.mob_position(a.entity, |pos| {
            pos == [(x * 32.) as i32, (y * 32.) as i32, (z * 32.) as i32]
        })
        .await?;
        // Thin snow has no collision of its own. The original's correction
        // there comes from the full grass block below the snow.
        if matches!(i, 10 | 12) {
            continue;
        }
        let count = a.corrections;
        a.step([x, y - 0.0624, z], true).await?;
        a.fence().await?;
        assert_eq!(a.corrections, count, "cell {i}");
        a.step([x, y - 0.0626, z], true).await?;
        a.fence().await?;
        assert_eq!(a.corrections, count + 1, "cell {i}");
        if i == 2 {
            for (x, z) in [(8.0749, 2.5), (8.5, 2.0749)] {
                let count = a.corrections;
                a.step([x, 4.8125, z], true).await?;
                a.fence().await?;
                assert_eq!(a.corrections, count);
                a.step([x + 0.0002, 4.8125, z + 0.0002], true).await?;
                a.fence().await?;
                assert_eq!(a.corrections, count + 1);
            }
        }
    }
    Ok(())
}

fn web_course(dir: &Path) -> Result<()> {
    let mut w = World::open(dir)?;
    let blocks = [(2, 4), (5, 4), (8, 4), (15, 4), (15, 8), (2, 8), (5, 8)]
        .map(|(x, z)| (p(x, 4, z), 30, 0));
    w.fixture_blocks(&blocks)?;
    supplies(&w, "builder", [2.5, 4., 0.5], &[])?;
    supplies(&w, "watcher", [5.5, 4., 0.5], &[])?;
    drop(w);
    let mut items = vec![];
    for (kind, pos, motion) in [
        (264, [2.5, 7., 4.5], [0.; 3]),
        (265, [4.5, 4.84, 4.5], [0.25, 0., 0.]),
        (266, [8.5, 4.84, 3.5], [0., 0., 0.25]),
        (263, [11.5, 7., 4.5], [0.; 3]),
        (318, [14.8755, 7., 4.5], [0.; 3]),
        (331, [14.8765, 7., 8.5], [0.; 3]),
        (260, [2.5, 4.8, 8.5], [0.125, 0., 0.]),
        (287, [5.5, 4.8, 8.5], [0., -0.15, 0.]),
    ] {
        items.push(encounters::native_mob(
            "Item",
            pos,
            &[
                ("Motion", Value::List(motion.map(Value::Double).to_vec())),
                ("Rotation", Value::List(vec![Value::Float(0.); 2])),
                (
                    "Item",
                    Value::Compound(Item::new(kind, 1, 0).native_stack()?),
                ),
                ("Health", Value::Short(5)),
                ("Age", Value::Short(30)),
            ],
        ));
    }
    encounters::seed_entities(dir, items)?;
    if let Some(out) = std::env::var_os("KOUSAKA_QA_SHAPES") {
        export_region_fixture(dir, &Path::new(&out).join("30"))?;
    }
    Ok(())
}

#[tokio::test]
async fn loose_stacks_enter_webs_at_the_edge_slow_down_and_resume_after_web_removal() -> Result<()>
{
    timeout(Duration::from_secs(23), async {
        let dir = tempfile::tempdir()?;
        web_course(dir.path())?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        tokio::time::sleep(Duration::from_millis(1800)).await;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        // Use the late viewer's absolute spawn positions at a single instant.
        let mut first = std::collections::HashMap::new();
        for kind in [260, 263, 264, 265, 266, 287, 318, 331] {
            let drops = b.expect_drops(kind, 1).await?;
            first.insert(kind, drops[0].2);
        }
        let y = first[&264][1];
        assert!((151..=157).contains(&y), "{first:?}");
        assert_eq!(first[&263][1], 132);
        assert_eq!(first[&318][1], 132);
        assert_eq!(first[&331][1], y);
        assert_eq!(first[&265][0], 161);
        assert_eq!(first[&266][2], 129);
        assert_eq!(first[&260][0], 84);
        assert_eq!(first[&265][1], first[&266][1]);
        assert!((6..=7).contains(&(y - first[&265][1])));
        for peer in [&mut a, &mut b] {
            let id = peer.expect_drops(264, 1).await?[0].0;
            peer.mob_position(id, |pos| pos[1] <= y - 4).await?;
            peer.fence().await?;
            for kind in [260, 264, 265, 266, 287, 331] {
                let id = peer.expect_drops(kind, 1).await?[0].0;
                let now = peer.movement[&id][1];
                assert!(
                    132 < now && now < first[&kind][1],
                    "kind {kind} height {now}"
                );
            }
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        let held = a.expect_drops(264, 1).await?[0].2[1];
        assert!(132 < held && held <= y - 4);
        a.dig(2, 4, 4).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([2, 4, 4], 0, 0).await?;
            let id = peer.expect_drops(264, 1).await?[0].0;
            peer.mob_position(id, |p| p[1] == 132).await?;
            let other = peer.expect_drops(331, 1).await?[0].0;
            assert!(peer.movement[&other][1] > 132);
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn web_contact_softens_slow_descent_and_first_contact_on_landing() -> Result<()> {
    timeout(Duration::from_secs(22), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(crate::config::Mode::Survival))?;
            w.fixture_blocks(&[(p(2, 4, 2), 30, 0), (p(5, 4, 2), 30, 0)])?;
            supplies(&w, "builder", [2.5, 4., 0.5], &[])?;
            supplies(&w, "watcher", [5.5, 4., 0.5], &[])?;
        }
        if let Some(out) = std::env::var_os("KOUSAKA_QA_SHAPES") {
            export_region_fixture(dir.path(), &Path::new(&out).join("webfall"))?;
        }
        let game =
            Running::configured(dir.path(), &[], Some(crate::config::Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        tokio::time::sleep(Duration::from_millis(3100)).await;
        // The two clients send identical heights, one just brushing the
        // block and one just clear. They swap roles for the faster fall.
        for (height, ax, bx) in [(10., 1.7015, 4.7005), (13.6, 1.7005, 4.7015)] {
            a.step([ax, height, 2.5], true).await?;
            b.step([bx, height, 2.5], true).await?;
            a.mob_position(b.entity, |p| p[1] == (height * 32.) as i32)
                .await?;
            b.mob_position(a.entity, |p| p[1] == (height * 32.) as i32)
                .await?;
            let mut y = height;
            let mut speed = 0.;
            while y > 4. {
                speed = (speed - 0.08) * 0.98;
                if y < 5. {
                    y = (y + speed * 0.05).max(4.);
                    speed = 0.;
                } else {
                    y = (y + speed).max(4.);
                }
                a.step([ax, y, 2.5], y == 4.).await?;
                b.step([bx, y, 2.5], y == 4.).await?;
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            let (safe, hurt, health) = if height == 10. {
                (&mut a, &mut b, 17)
            } else {
                (&mut b, &mut a, 14)
            };
            assert_eq!(hurt.health().await?.0, health);
            safe.status(hurt.entity, 2).await?;
            safe.mob_position(hurt.entity, |p| p[1] == 128).await?;
            hurt.mob_position(safe.entity, |p| p[1] == 128).await?;
            safe.fence().await?;
            hurt.fence().await?;
            assert!(!hurt.statuses.contains(&(safe.entity, 2)));
            assert!(safe.vitals.unwrap().0 >= if height == 10. { 20 } else { 17 });
        }
        game.stop().await
    })
    .await?
}
