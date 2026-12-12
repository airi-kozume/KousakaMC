//! Probe the edges of thin block collision shapes with small falling item stacks.
use super::*;
use crate::{inventory::Item, world::World};
use environment::{p, supplies};
use fastnbt::Value;

fn ledges(kind: u8) -> Vec<(u8, f64, f64)> {
    let mut samples = Vec::new();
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
            _ => kind,
        };
        terrain.push((block, id, meta));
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
    tokio::time::sleep(Duration::from_millis(1700)).await;
    let mut b = Peer::join(game.addr, "Watcher").await?;
    for peer in [&mut a, &mut b] {
        let drops = peer.observed_drops(264).await?;
        assert_eq!(drops.len(), heights.len());
        let mut observed = vec![0; heights.len()];
        for (id, _, _) in drops {
            let [x, y, z] = peer.movement[&id];
            let cell = (x / 32 - 2) / 3 + (z / 32 - 2) / 3 * 5;
            observed[cell as usize] = y;
        }
        assert_eq!(observed, heights);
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
        let mut blocks = vec![(p(2, 4, 2), kind, 0), (p(5, 4, 2), kind, 4)];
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
    b.step([5.5, 4., 2.5], true).await?;
    a.mob_position(b.entity, |pos| pos[2] == 80).await?;
    game.stop().await?;
    let game = Running::start(dir.path()).await?;
    let a = Peer::join(game.addr, "Builder").await?;
    let b = Peer::join(game.addr, "Watcher").await?;
    assert_eq!(a.entry_y, top);
    assert_eq!(b.entry_y, 4.);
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
