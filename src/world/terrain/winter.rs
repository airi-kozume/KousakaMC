//! Cold districts in newly explored Overworld terrain. Elevation and underground features
//! continue across the boundary between snowy ground and neighboring temperate country.
use super::{BlockPos, Column, Coord, Features, SEA, Terrain, structures::Village};
use crate::world::interaction::supports_door;

impl Terrain {
    pub(super) fn land_biome(
        self,
        key: Coord,
        features: Features,
        (x, z): (i32, i32),
        (height, base): (i32, i8),
        villages: &[Village],
    ) -> i8 {
        let climate = self.noise(x, z, 360, 132);
        if height < SEA - 14
            || !features.winter_at(key, x, z)
            || villages.iter().any(|s| s.distance(x, z) <= 32)
        {
            return base;
        }
        if base == 4 && climate > super::jungle::WARM && features.jungle_at(key, x, z) {
            return if height > 84 || self.noise(x, z, 120, 2) > 0.5 {
                22
            } else {
                21
            };
        }
        if climate > -0.34 || base == 2 {
            if (SEA - 12..=SEA + 10).contains(&height)
                && features.beach_at(key, x, z)
                && !self.wetland(x, z, height, base)
                && self.sandy_shore(x, z, height)
            {
                return 16;
            }
            return base;
        }
        // Cold forest interiors include ridges that dip to icy shores.
        if base == 4 && climate <= -0.5 && features.taiga_at(key, x, z) {
            if height > 84 || self.noise(x, z, 120, 2) > 0.5 {
                19
            } else {
                5
            }
        } else if height > 84 {
            13
        } else {
            12
        }
    }
}

pub(super) fn cover(c: &mut Column) {
    let top = c
        .sections
        .last()
        .map_or(0, |s| (i32::from(s.y) + 1) * 16 - 1);
    for z in 0..16 {
        for x in 0..16 {
            if !matches!(c.biomes[(z * 16 + x) as usize], 5 | 10..=13 | 19) {
                continue;
            }
            let wx = c.x * 16 + x;
            let wz = c.z * 16 + z;
            let surface = (0..=top).rev().find_map(|y| {
                let p = BlockPos {
                    x: wx,
                    y: y as u8,
                    z: wz,
                };
                let (id, meta) = c.read(p);
                (id != 0).then_some((p, id, meta))
            });
            let Some((p, id, meta)) = surface else {
                continue;
            };
            if matches!(id, 8 | 9) && meta == 0 {
                c.set(p, 79, 0);
            } else if (id == 18 || supports_door(id))
                && let Some(above) = p.adjacent(1)
            {
                c.set(above, 78, 0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        config::{Generator, Mode},
        world::{Chunk, World},
    };
    use anyhow::Result;

    #[test]
    fn a_saved_version_one_forest_keeps_its_icy_hills() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let terrain = Terrain { seed: 12613 };
        let old = (20, -25);
        let new = (20, -24);
        let before;
        {
            let w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(terrain.seed),
            )?;
            let level = terrain.generate(
                old,
                true,
                Features {
                    canopies: 1,
                    ..Features::CURRENT
                },
            )?;
            assert_eq!(level.biomes[42], 12);
            assert_eq!(level.biomes[43], 13);
            w.save_batch([&Chunk {
                level,
                extra: Default::default(),
            }])?;
            before = w.saved_column(old)?.unwrap();
        }
        for _ in 0..2 {
            let mut w = World::open(dir.path())?;
            assert_eq!(w.terrain_features((19, -25))?.canopies, 1);
            w.load(new)?;
            let c = &w.columns[&new];
            // The existing cell ends at Z -385. Keep seven rows of the old
            // climate on the new side to preserve every possible overlap.
            for dz in 0..16 {
                assert_eq!(c.level.biomes[16 * dz + 10], if dz < 7 { 12 } else { 5 });
            }
            w.save_batch([c])?;
            assert_eq!(w.saved_column(old)?.as_ref(), Some(&before));
        }
        Ok(())
    }

    #[test]
    fn snow_covers_both_taiga_tree_forms() -> Result<()> {
        let terrain = Terrain { seed: 12613 };
        let mut counts = [0; 11];
        let mut cells = 0;
        let mut ice = 0;
        let mut forms = [0; 2];
        let mut flags = [0; 2];
        for cx in 16..24 {
            for cz in -29..-21 {
                let c = terrain.column((cx, cz))?;
                for i in 0..256 {
                    if !matches!(c.biomes[i], 5 | 19) {
                        continue;
                    }
                    cells += 1;
                    let x = cx * 16 + i as i32 % 16;
                    let z = cz * 16 + i as i32 / 16;
                    let read = |y| c.read(BlockPos { x, y, z });
                    let Some(y) = (48..150).rev().find(|y| matches!(read(*y).0, 2 | 3 | 12)) else {
                        continue;
                    };
                    for height in y + 1..y + 14 {
                        match read(height) {
                            (18, 1) => flags[0] += 1,
                            (18, 9) => flags[1] += 1,
                            _ => {}
                        }
                    }
                    if read(62).0 == 79 {
                        ice += 1;
                    }
                    if read(y + 1) != (17, 1) {
                        continue;
                    }
                    let h = (y + 1..180).take_while(|dy| read(*dy) == (17, 1)).count();
                    assert!((4..=10).contains(&h), "{x},{y},{z} count {h}");
                    counts[h] += 1;
                    let top = (y + 1..180).rev().find(|dy| read(*dy).0 != 0).unwrap();
                    assert_eq!(read(top), (78, 0));
                    assert_eq!(read(top - 1).0, 18);
                    if x.rem_euclid(16) == 15 {
                        continue;
                    }
                    let low = (y + 1..top).find(|dy| {
                        c.read(BlockPos {
                            x: x + 1,
                            y: *dy,
                            z,
                        })
                        .0 == 18
                    });
                    if let Some(start) = low {
                        forms[usize::from(start > y + 3)] += 1;
                    }
                }
            }
        }
        eprintln!(
            "Taiga cells {cells}, spruce counts {counts:?}, forms {forms:?}, ice {ice}, leaf flags {flags:?}"
        );
        assert!(flags.iter().all(|n| *n > 100));
        assert!(cells > 1024 && ice > 0 && forms.iter().all(|n| *n > 3));
        let c = terrain.column((-1, -30))?;
        assert_eq!(c.biomes[4], 19);
        assert_eq!(
            c.read(BlockPos {
                x: -12,
                y: 62,
                z: -480
            }),
            (79, 0)
        );
        let density = counts.iter().sum::<i32>() as f64 * 256. / cells as f64;
        assert!((3.0..7.0).contains(&density));
        Ok(())
    }
    #[test]
    fn old_cells_keep_their_climate_and_border_trees_when_exploration_resumes() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let terrain = Terrain { seed: 12613 };
        let legacy = (-17, 4);
        let cold = (-16, 4);
        let before;
        {
            let w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(terrain.seed),
            )?;
            let mut level = terrain.generate(
                legacy,
                true,
                Features {
                    winter: 0,
                    ..Features::CURRENT
                },
            )?;
            level.extra.remove("KousakaWinter");
            // Represent an edit in the old cell. The exact original payload must survive.
            level.set(
                BlockPos {
                    x: -264,
                    y: 92,
                    z: 76,
                },
                5,
                2,
            );
            w.save_batch([&Chunk {
                level,
                extra: Default::default(),
            }])?;
            before = w.saved_column(legacy)?.unwrap();
        }
        for _ in 0..2 {
            let mut w = World::open(dir.path())?;
            assert_eq!(w.terrain_features((-18, 4))?.winter, 0);
            w.load(cold)?;
            let c = &w.columns[&cold];
            let biome = |x: i32| c.level.biomes[(76 % 16 * 16 + x.rem_euclid(16)) as usize];
            assert!(!matches!(biome(-255), 12 | 13));
            assert_eq!(biome(-245), 12);
            assert_eq!(c.level.extra["KousakaWinter"], fastnbt::Value::Byte(1));
            w.save_batch([c])?;
            assert_eq!(w.saved_column(legacy)?.as_ref(), Some(&before));
        }
        Ok(())
    }
}
