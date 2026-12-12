//! Measure the collision of stationary extended pistons independently of motion.
use super::*;
use crate::{inventory::Item, world::World};
use environment::{p, supplies};
use fastnbt::Value;

const MARKERS: [i16; 4] = [263, 264, 265, 266];
const WEST: [(i16, f64, f64); 10] = [
    (260, 0.7499, 0.5),
    (262, 0.7501, 0.5),
    (280, 0.8749, 0.5),
    (287, 0.8751, 0.5),
    (318, 0.9999, 0.5),
    (331, 1.0001, 0.5),
    (332, 0.5, 0.9999),
    (334, 0.5, 1.0001),
    (335, 0.5, 1.1249),
    (336, 0.5, 1.1251),
];

fn marker(id: i16, pos: [f64; 3], velocity: [f64; 3]) -> Result<Value> {
    Ok(encounters::native_mob(
        "Item",
        pos,
        &[
            ("Motion", Value::List(velocity.map(Value::Double).to_vec())),
            ("Rotation", Value::List(vec![Value::Float(0.); 2])),
            ("Item", Value::Compound(Item::new(id, 1, 0).native_stack()?)),
            ("Health", Value::Short(5)),
            ("Age", Value::Short(30)),
        ],
    ))
}

fn horizontal(dir: &Path) -> Result<()> {
    let mut w = World::open(dir)?;
    let mut terrain = Vec::new();
    let mut items = Vec::new();
    for face in 2..=5 {
        let z = 2 + 4 * i32::from(face - 2);
        for (i, (depth, across)) in [
            (0.3749, 0.15),
            (0.3751, 0.15),
            (0.3749, 0.5),
            (0.3751, 0.5),
            (0.5, 0.1249),
            (0.5, 0.1251),
            (0.5, 0.8749),
            (0.5, 0.8751),
            (0.5, 0.5),
            (1.1249, 0.5),
            (1.1251, 0.5),
            (0.5, 0.05),
            (0.5, 0.5),
            (1.1249, 0.5),
            (1.1251, 0.5),
            (0.5, 0.05),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 2 + 4 * (i as i32 / 4);
            let y = if i / 4 == 1 { 6 } else { 4 };
            if i % 4 == 0 {
                let sticky = (i / 4) % 2 == 1;
                let head = p(x, y, z);
                let base = head.adjacent(face ^ 1).unwrap();
                if y == 6 {
                    terrain.push((p(base.x, 4, base.z), 1, 0));
                }
                terrain.push((base.adjacent(0).unwrap(), 76, 5));
                terrain.push((base, if sticky { 29 } else { 33 }, face | 8));
                terrain.push((head, 34, if sticky { face | 8 } else { face }));
            }
            let d = if face & 1 == 0 { depth } else { 1. - depth };
            let (u, v) = if face < 4 { (across, d) } else { (d, across) };
            items.push(marker(
                MARKERS[i % 4],
                [f64::from(x) + u, f64::from(y) + 3., f64::from(z) + v],
                [0.; 3],
            )?);
        }
    }
    for x in [10., 14.] {
        for (kind, dx, dz) in WEST {
            items.push(marker(kind, [x + dx, 7., 10. + dz], [0.; 3])?);
        }
    }
    w.fixture_blocks(&terrain)?;
    supplies(&w, "builder", [2.5, 4., 0.5], &[])?;
    supplies(&w, "watcher", [5.5, 4., 0.5], &[])?;
    drop(w);
    encounters::seed_entities(dir, items)?;
    if let Some(out) = std::env::var_os("KOUSAKA_QA_SHAPES") {
        export_region_fixture(dir, &Path::new(&out).join("34"))?;
    }
    Ok(())
}

fn vertical(dir: &Path) -> Result<()> {
    let mut w = World::open(dir)?;
    let mut terrain = Vec::new();
    let mut items = Vec::new();
    for face in 0..=1 {
        for i in 0..4 {
            let x = 2 + 4 * i;
            let z = 2 + 4 * i32::from(face);
            let sticky = i % 2 == 1;
            let head = p(x, 6, z);
            let base = head.adjacent(face ^ 1).unwrap();
            terrain.push((p(x + 1, base.y - 1, z), 1, 0));
            terrain.push((p(x + 1, base.y, z), 76, 5));
            terrain.push((base, if sticky { 29 } else { 33 }, face | 8));
            terrain.push((head, 34, if sticky { face | 8 } else { face }));
            let motion = if i < 2 { 0.24 } else { -0.24 };
            let from = if i < 2 { 0.075 } else { 0.925 };
            for (kind, dx, y, dz, vx, vz) in [
                (263, 0.15, 6.55, 0.15, 0., 0.),
                (264, from, 6.55, 0.5, motion, 0.),
                (265, 0.5, 6.55, from, 0., motion),
                (266, 0.5, 8.6, 0.5, 0., 0.),
            ] {
                items.push(marker(
                    kind,
                    [f64::from(x) + dx, y, f64::from(z) + dz],
                    [vx, 0., vz],
                )?);
            }
        }
    }
    w.fixture_blocks(&terrain)?;
    supplies(&w, "builder", [2.5, 4., 0.5], &[])?;
    supplies(&w, "watcher", [5.5, 4., 0.5], &[])?;
    drop(w);
    encounters::seed_entities(dir, items)?;
    if let Some(out) = std::env::var_os("KOUSAKA_QA_SHAPES") {
        export_region_fixture(dir, &Path::new(&out).join("vertical"))?;
    }
    Ok(())
}

async fn horizontal_markers(peer: &mut Peer) -> Result<()> {
    let mut heights = [[0; 16]; 4];
    for (index, kind) in MARKERS.into_iter().enumerate() {
        for (id, _, _) in peer.expect_drops(kind, 16).await? {
            let [x, y, z] = peer.movement[&id];
            heights[z as usize / 128][4 * (x as usize / 128) + index] = y;
        }
    }
    for (row, observed) in heights.into_iter().enumerate() {
        let west = row == 2;
        let shaft = if west { 156 } else { 152 };
        let upper = shaft + 64;
        let behind = if west { 132 } else { 152 };
        assert_eq!(
            observed,
            [
                164,
                shaft,
                164,
                shaft,
                132,
                upper,
                upper,
                if west { upper } else { 132 },
                shaft,
                behind,
                164,
                132,
                shaft,
                behind,
                164,
                132,
            ],
            "face {}",
            row + 2
        );
    }
    for (kind, _, _) in WEST {
        let height = if matches!(kind, 260 | 332 | 334 | 335) {
            156
        } else {
            132
        };
        for (id, _, _) in peer.expect_drops(kind, 2).await? {
            assert_eq!(peer.movement[&id][1], height, "kind {kind}");
        }
    }
    Ok(())
}

async fn vertical_markers(peer: &mut Peer) -> Result<()> {
    for kind in MARKERS {
        for (id, _, _) in peer.expect_drops(kind, 8).await? {
            let [x, y, z] = peer.movement[&id];
            let side = if x < 256 { 8 } else { 24 };
            let expected = match kind {
                263 => [4, 4],
                264 => [side, 16],
                265 => [16, side],
                _ => [16, 16],
            };
            assert_eq!([x % 128 - 64, z % 128 - 64], expected, "marker {kind}");
            let expected = if kind == 266 { [260, 228] } else { [204, 188] };
            assert_eq!(y, expected[z as usize / 128]);
        }
    }
    Ok(())
}

async fn step(a: &mut Peer, b: &mut Peer, pos: [f64; 3], reject: bool) -> Result<()> {
    let count = a.corrections;
    a.step(pos, true).await?;
    a.fence().await?;
    assert_eq!(a.corrections, count + usize::from(reject), "at {pos:?}");
    if !reject {
        b.mob_position(a.entity, |p| p == pos.map(|v| (v * 32.).floor() as i32))
            .await?;
    }
    Ok(())
}

#[tokio::test]
async fn piston_head_surfaces_cover_all_six_faces_and_persist_under_a_player() -> Result<()> {
    timeout(Duration::from_secs(29), async {
        for upright in [false, true] {
            let dir = tempfile::tempdir()?;
            if upright {
                vertical(dir.path())?;
            } else {
                horizontal(dir.path())?;
            }
            let game = Running::start(dir.path()).await?;
            let mut a = Peer::join(game.addr, "Builder").await?;
            tokio::time::sleep(Duration::from_millis(1700)).await;
            let mut b = Peer::join(game.addr, "Watcher").await?;
            for peer in [&mut a, &mut b] {
                if upright {
                    vertical_markers(peer).await?;
                } else {
                    horizontal_markers(peer).await?;
                }
            }
            let rest = if upright {
                for (y, reject) in [(4., false), (4.2624, false), (4.2626, true)] {
                    step(&mut a, &mut b, [2.5, y, 2.5], reject).await?;
                }
                [2.5, 4., 2.5]
            } else {
                for (pos, reject) in [
                    ([2.5, 5., 2.125], false),
                    ([2.5, 4.625, 2.625], false),
                    ([2.5, 4.5626, 2.625], false),
                    ([2.5, 4.5624, 2.625], true),
                    ([2.5, 4.625, 2.4876], false),
                    ([2.5, 4.625, 2.4874], true),
                    ([2.0124, 4., 2.625], false),
                    ([2.0126, 4., 2.625], true),
                    ([2.5, 4.625, 3.0124], false),
                    ([2.5, 4.625, 3.0126], true),
                ] {
                    step(&mut a, &mut b, pos, reject).await?;
                }
                for (x, z) in [(6.5, 2.625), (6.5, 6.375), (6.625, 10.5), (6.375, 14.5)] {
                    let edge = if z == 10.5 { 4.5125 } else { 4.6375 };
                    for (y, reject) in [(4., false), (edge - 0.0001, false), (edge + 0.0001, true)]
                    {
                        step(&mut a, &mut b, [x, y, z], reject).await?;
                    }
                }
                [2.5, 4.625, 2.625]
            };
            step(&mut a, &mut b, rest, false).await?;
            game.stop().await?;
            let game = Running::start(dir.path()).await?;
            let a = Peer::join(game.addr, "Builder").await?;
            assert_eq!(a.entry_y, rest[1]);
            assert_eq!(a.at(2, if upright { 6 } else { 4 }, 2).id, 34);
            game.stop().await?;
        }
        Ok::<_, anyhow::Error>(())
    })
    .await?
}
