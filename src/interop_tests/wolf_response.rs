//! Survival players observe a pack across walls and chunk boundaries.
use super::*;
use crate::{config::Mode, world::World};
use fastnbt::Value;
use std::collections::BTreeMap;

// x,z,y offsets from the primary, and whether a nonlethal call reached that cell.
const CELLS: &[(i32, i32, u8, bool)] = &[
    (0, 0, 0, true),
    (3, 0, 0, true),
    (6, 0, 0, true),
    (6, 3, 0, true),
    (15, 4, 0, true),
    (16, 8, 0, true),
    (17, 12, 0, true),
    (18, 16, 0, false),
    (4, 17, 0, true),
    (8, 18, 0, false),
    (-16, 0, 0, true),
    (-17, 4, 0, false),
    (0, -16, 0, true),
    (4, -17, 0, false),
    (10, 6, 4, true),
    (10, 9, 5, false),
];

fn setup(dir: &Path, mode: &str) -> Result<()> {
    let mut w = World::open_mode(dir, Some(Mode::Survival))?;
    let mut by_chunk: BTreeMap<_, Vec<Value>> = BTreeMap::new();
    let mut blocks = Vec::new();
    let cells = if mode == "pursuit" {
        &[(0, 0, 0, true), (-2, -5, 0, true)][..]
    } else {
        CELLS
    };
    for &(dx, dz, dy, _) in cells {
        let (x, y, z) = (33 + dx, 4 + dy, 31 + dz);
        let primary = dx == 0 && dz == 0;
        let owner = match (dx, dz) {
            (6, 0) => "Other",
            (6, 3) => "QA",
            (0, 0) if mode == "owned" => "QA",
            _ => "",
        };
        let fields = [
            ("Owner", Value::String(owner.into())),
            ("Sitting", Value::Byte(i8::from(!owner.is_empty()))),
            (
                "Health",
                Value::Short(if primary && mode == "lethal" { 1 } else { 8 }),
            ),
            ("PackMarker", Value::Int(dx)),
        ];
        by_chunk
            .entry((x / 16, z / 16))
            .or_default()
            .push(encounters::native_mob(
                "Wolf",
                [x as f64 + 0.5, y as f64, z as f64 + 0.5],
                &fields,
            ));
        blocks.push((environment::p(x, y - 1, z), 1, 0));
        if mode == "pursuit" && !primary {
            continue;
        }
        for (i, j) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            blocks.push((environment::p(x + i, y, z + j), 1, 0));
            if !primary || i != -1 {
                blocks.push((environment::p(x + i, y + 1, z + j), 1, 0));
            }
        }
    }
    w.fixture_blocks(&blocks)?;
    environment::supplies(&w, "qa", [31.5, 4., 31.5], &[])?;
    environment::supplies(&w, "witness", [30.5, 4., 28.5], &[])?;
    drop(w);
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(dir.join("region/r.0.0.mca"))?;
    let mut region = fastanvil::Region::from_stream(file)?;
    for ((x, z), entities) in by_chunk {
        let (i, j) = (x as usize, z as usize);
        let mut root: Value = fastnbt::from_bytes(&region.read_chunk(i, j)?.unwrap())?;
        let Value::Compound(ref mut tags) = root else {
            unreachable!()
        };
        let Some(Value::Compound(level)) = tags.get_mut("Level") else {
            unreachable!()
        };
        level.insert("Entities".into(), Value::List(entities));
        region.write_chunk(i, j, &fastnbt::to_bytes(&root)?)?;
    }
    Ok(())
}

async fn trial(mode: &str) -> Result<()> {
    let dir = tempfile::tempdir()?;
    setup(dir.path(), mode)?;
    let game = Running::start(dir.path()).await?;
    let mut a = Peer::join(game.addr, "QA").await?;
    let mut b = Peer::join(game.addr, "Witness").await?;
    let mut wolves = BTreeMap::new();
    for peer in [&mut a, &mut b] {
        for _ in CELLS {
            let m = peer.mob().await?;
            let [x, y, z] = m.pos.map(|n| n.div_euclid(32));
            assert_eq!(m.kind, 95);
            if let Some(id) = wolves.insert((x - 33, z - 31, (y - 4) as u8), m.id) {
                assert_eq!(id, m.id);
            }
        }
    }
    assert_eq!(wolves.len(), CELLS.len());
    let primary = wolves[&(0, 0, 0)];
    a.attack(primary).await?;
    for peer in [&mut a, &mut b] {
        peer.status(primary, if mode == "lethal" { 3 } else { 2 })
            .await?;
        if mode == "lethal" {
            // status(3) must have buffered the preceding hurt packet.
            assert_eq!(peer.statuses, [(primary, 2)]);
        }
        peer.fence().await?;
        for &(x, z, y, called) in CELLS {
            let id = wolves[&(x, z, y)];
            if id == primary && mode == "lethal" {
                continue;
            }
            let flags = if x == 6 {
                5
            } else if id == primary && mode == "owned" {
                4
            } else {
                0
            };
            let expected = flags | if mode == "wild" && called { 2 } else { 0 };
            peer.field(id, 16, expected).await?;
            assert_eq!(peer.fields[&id][&18], if id == primary { 7 } else { 8 });
        }
    }
    game.stop().await?;
    if mode == "wild" {
        let wolves = pets::native_pets(dir.path(), "Wolf")?;
        assert_eq!(wolves.len(), CELLS.len());
        for record in wolves {
            assert!(record.contains_key("PackMarker"));
            if record.get("Angry") == Some(&Value::Byte(1)) {
                assert_eq!(record["KousakaOpponent"], Value::String("QA".into()));
            }
        }
    }
    Ok(())
}

#[tokio::test]
async fn wild_pack_alerts_across_walls_but_spares_owner_and_lethal_controls() -> Result<()> {
    timeout(Duration::from_secs(50), async {
        for mode in ["wild", "owned", "lethal"] {
            trial(mode).await?;
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn wolf_ally_targets_the_attacker_and_passes_a_closer_witness() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        setup(dir.path(), "pursuit")?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "QA").await?;
        let mut b = Peer::join(game.addr, "Witness").await?;
        let mut ids = Vec::new();
        for peer in [&mut a, &mut b] {
            let mut pair = [0; 2];
            for _ in 0..2 {
                let m = peer.mob().await?;
                pair[usize::from(m.pos[2] < 29 * 32)] = m.id;
            }
            ids.push(pair);
        }
        assert_eq!(ids[0], ids[1]);
        let [primary, ally] = ids[0];
        a.attack(primary).await?;
        for peer in [&mut a, &mut b] {
            peer.field(ally, 16, 2).await?;
            peer.mob_position(ally, |p| p[2] > 29 * 32).await?;
        }
        b.status(a.entity, 2).await?;
        a.fence().await?;
        b.fence().await?;
        assert!(a.vitals.unwrap().0 <= 18);
        assert_eq!(b.vitals.unwrap().0, 20);
        game.stop().await
    })
    .await?
}
