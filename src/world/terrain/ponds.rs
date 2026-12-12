//! Stone-lined underground lakes. Each pool and its room fit one column.
use super::{BlockPos, Column, Draw, Features, Terrain, structures::Village};
use std::collections::BTreeMap;

fn natural(id: u16) -> bool {
    matches!(id, 1..=3 | 12..=16 | 21 | 24 | 56 | 73)
}

impl Terrain {
    pub(super) fn pond(self, c: &mut Column, villages: &[Village], features: Features) {
        let (cx, cz) = (16 * c.x + 8, 16 * c.z + 8);
        if !features.pond_at((c.x, c.z), cx, cz)
            || villages.iter().any(|v| v.distance(cx, cz) <= 40)
        {
            return;
        }
        let mut r = Draw(self.hash(c.x, c.z, 0x504f4e44));
        if r.next(4) != 0 {
            return;
        }
        let lava = r.next(4) == 0;
        let ceiling = c.height_map[136] - 4;
        let level = 12 + r.next((ceiling - 11).max(1));
        let (rx, rz) = (
            4. + f64::from(r.next(9)) * 0.25,
            4. + f64::from(r.next(9)) * 0.25,
        );
        let (x, z) = (cx - r.next(2), cz - r.next(2));
        let basin = 0.16 + f64::from(r.next(12)) * 0.045;
        let ledge = 0.12 + f64::from(r.next(10)) * 0.06;
        let mut plan = BTreeMap::new();
        for dz in -6i32..=6 {
            for dx in -6i32..=6 {
                let rim = (f64::from(dx) / rx).powi(2)
                    + (f64::from(dz) / rz).powi(2)
                    + 0.42 * self.noise(x + dx, z + dz, 3, 0x52494d);
                if rim >= 1.34 {
                    continue;
                }
                let depth = if rim >= 1. {
                    0
                } else if rim < basin - 0.51 {
                    3
                } else if rim < basin {
                    2
                } else {
                    1
                };
                let head = if rim < ledge {
                    3
                } else if rim < 1.2 {
                    2
                } else {
                    1
                };
                for dy in 1 - depth..=head {
                    let p = BlockPos {
                        x: x + dx,
                        y: (level + dy) as u8,
                        z: z + dz,
                    };
                    let id = c.read(p).0;
                    if !(natural(id) || dy > 0 && id == 0) {
                        return;
                    }
                    if dy == head
                        && matches!(
                            c.read(p.adjacent(1).unwrap()).0,
                            12 | 13 | 17 | 31 | 32 | 37..=40 | 81 | 83 | 86 | 99 | 100
                        )
                    {
                        return;
                    }
                    plan.insert(
                        p,
                        if dy > 0 {
                            0
                        } else if lava {
                            11
                        } else {
                            9
                        },
                    );
                }
            }
        }
        for (&p, &id) in &plan {
            for q in (0..6).filter_map(|f| p.adjacent(f)) {
                if plan.contains_key(&q) {
                    continue;
                }
                let old = c.read(q).0;
                if !(natural(old) || id == 0 && old == 0) {
                    return;
                }
            }
        }
        for (p, id) in plan {
            c.set(p, id, 0);
        }
    }
}

#[test]
fn old_spring_cells_keep_an_intact_cave_wall_beside_new_ponds() -> anyhow::Result<()> {
    use crate::{
        config::{Generator, Mode},
        world::{Chunk, World},
    };
    let t = Terrain { seed: 12613 };
    let pool = BlockPos {
        x: -136,
        y: 97,
        z: 184,
    };
    let neighbor = BlockPos { x: -128, ..pool };
    for (first, next) in [(pool, neighbor), (neighbor, pool)] {
        for revision in [1, 2] {
            let dir = tempfile::tempdir()?;
            let original;
            {
                let w = World::open_generated(
                    dir.path(),
                    Some(Mode::Survival),
                    Generator::Overworld,
                    Some(t.seed),
                )?;
                let level = t.generate(
                    first.column(),
                    true,
                    Features {
                        springs: revision,
                        ..Features::CURRENT
                    },
                )?;
                w.save_batch([&Chunk {
                    level,
                    extra: Default::default(),
                }])?;
                original = w.saved_column(first.column())?.unwrap();
            }
            for _ in 0..2 {
                let mut w = World::open(dir.path())?;
                w.ensure_light(next.column())?;
                w.ensure_light(first.column())?;
                assert_eq!(w.block(pool), if revision == 1 { (1, 0) } else { (11, 0) });
                assert_eq!(
                    w.columns[&pool.column()].level.block_light(pool),
                    if revision == 1 { 0 } else { 15 }
                );
                assert!(
                    !w.columns[&pool.column()]
                        .level
                        .extra
                        .contains_key("TileTicks")
                );
                w.save_batch([&w.columns[&next.column()]])?;
                assert_eq!(w.saved_column(first.column())?.as_ref(), Some(&original));
            }
        }
    }
    Ok(())
}

#[test]
fn pond_shells_exclude_structures_and_remain_sealed() -> anyhow::Result<()> {
    let t = Terrain { seed: 12613 };
    let key = (-9, 11);
    let mut c = t.generate(
        key,
        true,
        Features {
            springs: 1,
            ..Features::CURRENT
        },
    )?;
    let pos = BlockPos {
        x: -136,
        y: 97,
        z: 184,
    };
    for id in [54, 66, 5, 0, 9, 11] {
        c.set(pos, id, 0);
        t.pond(&mut c, &[], Features::CURRENT);
        assert_eq!(c.read(pos).0, u16::from(id));
        assert_eq!(c.read(pos.adjacent(1).unwrap()).0, 1);
    }
    c.set(pos, 1, 0);
    t.pond(&mut c, &[], Features::CURRENT);
    assert_eq!(c.read(pos), (11, 0));
    for x in -144..-128 {
        for z in 176..192 {
            for y in 95..=97 {
                let p = BlockPos { x, y, z };
                if c.read(p).0 == 11 {
                    for f in [0, 2, 3, 4, 5] {
                        let q = p.adjacent(f).unwrap();
                        assert_eq!(q.column(), key);
                        assert!(natural(c.read(q).0) || c.read(q) == (11, 0));
                    }
                }
            }
        }
    }
    Ok(())
}
