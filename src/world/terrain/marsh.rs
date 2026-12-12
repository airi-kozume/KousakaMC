//! Broad oak crowns over shallow water and the low swamp shoreline.
use super::{
    BlockPos, Column, Draw, Features, SEA, Terrain, apply_tree, inside, structures::Village,
};
use crate::world::trees::mark_wood_neighbors;
use std::collections::BTreeMap;

impl Terrain {
    pub(super) fn marsh(self, c: &mut Column, villages: &[Village], features: Features) {
        if features.canopies < 8 {
            return;
        }
        let key = (c.x, c.z);
        let (ox, oz) = (16 * c.x, 16 * c.z);
        // Repeat the same origins on both sides of each crown seam.
        for gz in (oz - 3).div_euclid(8)..=(oz + 18).div_euclid(8) {
            for gx in (ox - 3).div_euclid(8)..=(ox + 18).div_euclid(8) {
                let mut r = Draw(self.hash(gx, gz, 0x4d41525348));
                if r.next(4) != 0 {
                    continue;
                }
                let (x, z) = (gx * 8 + r.next(8), gz * 8 + r.next(8));
                if !features.marsh_at(key, x, z) || villages.iter().any(|v| v.distance(x, z) <= 32)
                {
                    continue;
                }
                let (h, b) = self.land_surface(key, features, x, z, villages);
                if !(SEA - 1..=SEA + 1).contains(&h) || !self.wetland(x, z, h, b) {
                    continue;
                }
                // The sampled high roots were rare. Confine them to the
                // immediate bank and retain the ordinary trees inland.
                if h > SEA
                    && ![(2, 0), (-2, 0), (0, 2), (0, -2)]
                        .into_iter()
                        .any(|(dx, dz)| self.surface(x + dx, z + dz).0 < SEA)
                {
                    continue;
                }
                let root = BlockPos {
                    x,
                    y: (h + 1) as u8,
                    z,
                };
                let top = root.y + 4 + r.next(4) as u8;
                let mut shape = BTreeMap::new();
                for y in root.y..=top {
                    shape.insert(BlockPos { y, ..root }, (17, 0));
                }
                for y in top - 2..=top + 1 {
                    let radius = if y < top { 3i32 } else { 2 };
                    for dx in -radius..=radius {
                        for dz in -radius..=radius {
                            if dx.abs() == radius
                                && dz.abs() == radius
                                && (y > top || r.next(2) == 0)
                            {
                                continue;
                            }
                            shape
                                .entry(BlockPos {
                                    x: x + dx,
                                    y,
                                    z: z + dz,
                                })
                                .or_insert((18, 0));
                        }
                    }
                }
                mark_wood_neighbors(&mut shape);
                if inside(c, x, z) {
                    c.set(root.adjacent(0).unwrap(), 3, 0);
                    c.set(root, 17, 0);
                }
                apply_tree(c, shape);
            }
        }
    }
}

#[test]
fn marsh_oak_over_water_is_never_split_by_an_older_cell() -> anyhow::Result<()> {
    use crate::{
        config::{Generator, Mode},
        world::{Chunk, World},
    };
    let terrain = Terrain { seed: 12613 };
    let base = BlockPos {
        x: -1152,
        y: 62,
        z: -1359,
    };
    let top = BlockPos {
        x: -1153,
        y: 70,
        z: -1359,
    };
    for (first, second) in [(base, top), (top, base)] {
        for revision in [7, 8] {
            let dir = tempfile::tempdir()?;
            let policy = Features {
                canopies: revision,
                ..Features::CURRENT
            };
            let original;
            {
                let w = World::open_generated(
                    dir.path(),
                    Some(Mode::Survival),
                    Generator::Overworld,
                    Some(terrain.seed),
                )?;
                let level = terrain.generate(first.column(), true, policy)?;
                w.save_batch([&Chunk {
                    level,
                    extra: Default::default(),
                }])?;
                original = w.saved_column(first.column())?.unwrap();
            }
            for _ in 0..2 {
                let mut w = World::open(dir.path())?;
                w.load(second.column())?;
                w.load(first.column())?;
                assert_eq!(w.block(base).0, if revision == 7 { 9 } else { 17 });
                assert_eq!(w.block(top).0, if revision == 7 { 0 } else { 18 });
                w.save_batch([&w.columns[&second.column()]])?;
                assert_eq!(w.saved_column(first.column())?.as_ref(), Some(&original));
            }
        }
    }
    Ok(())
}

#[test]
fn marsh_soils_and_clay_beds() -> anyhow::Result<()> {
    let t = Terrain { seed: 12613 };
    let mut counts = BTreeMap::new();
    for cx in 30..34 {
        for cz in 12..17 {
            let c = t.column((cx, cz))?;
            for i in 0..256 {
                if c.biomes[i] != 6 {
                    continue;
                }
                let (x, z) = (cx * 16 + i as i32 % 16, cz * 16 + i as i32 / 16);
                let read = |y| c.read(BlockPos { x, y, z }).0;
                if read(62) == 9 {
                    let bed = (50..62).rev().find(|&k| read(k) != 9).unwrap();
                    *counts
                        .entry((read(bed), read(bed - 1), read(bed - 2)))
                        .or_insert(0) += 1;
                }
            }
        }
    }
    eprintln!("marsh submerged profiles {counts:?}");
    for profile in [(3, 3, 3), (12, 12, 3), (82, 3, 3), (82, 12, 3)] {
        assert!(counts[&profile] > 0);
    }
    Ok(())
}
