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
        if height < SEA - 14
            || base == 2
            || !features.winter_at(key, x, z)
            || self.noise(x, z, 360, 132) > -0.34
            || villages.iter().any(|s| s.distance(x, z) <= 32)
        {
            return base;
        }
        if height > 84 { 13 } else { 12 }
    }
}

pub(super) fn cover(c: &mut Column) {
    let top = c
        .sections
        .last()
        .map_or(0, |s| (i32::from(s.y) + 1) * 16 - 1);
    for z in 0..16 {
        for x in 0..16 {
            if !matches!(c.biomes[(z * 16 + x) as usize], 12 | 13) {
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
