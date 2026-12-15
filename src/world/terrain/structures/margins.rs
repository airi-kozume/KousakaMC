//! Village foundation, grading and decoration clearances.
use super::{Draw, Terrain, Village, blend, smooth};
use crate::world::terrain::jungle;

const GRID: i32 = 256;
// The candidate interval is part of the seed mapping. Keep it independent
// of the area graded or reserved around an accepted candidate.
const SETBACK: i32 = 32;
const SPAN: i32 = GRID - 2 * SETBACK;

impl Terrain {
    pub(super) fn village_candidate(self, gx: i32, gz: i32) -> (i32, i32, bool) {
        let mut r = Draw(self.hash(gx, gz, 67));
        (
            gx * GRID + SETBACK + r.next(SPAN),
            gz * GRID + SETBACK + r.next(SPAN),
            r.next(2) == 0,
        )
    }
}

impl Village {
    pub(super) const GRID_SIZE: i32 = GRID;
    pub(in crate::world::terrain) const LEVEL: i32 = 21;
    pub(in crate::world::terrain) const EDGE: i32 = Self::LEVEL + 11;
    pub(super) const LOOKUP: i32 = Self::EDGE + jungle::REACH;
    pub(super) const EXTENSION: i32 = 19;
    pub(in crate::world::terrain) const LONG_LOOKUP: i32 = Self::LOOKUP + Self::EXTENSION;

    fn isolated(self, terrain: Terrain) -> bool {
        let gx = self.x.div_euclid(GRID);
        let gz = self.z.div_euclid(GRID);
        // Use every candidate, even those that would fail their own terrain
        // checks. Eligibility must not depend on which site generated first.
        for dx in -1..=1 {
            for dz in -1..=1 {
                if (dx, dz) != (0, 0) {
                    let (x, z, _) = terrain.village_candidate(gx + dx, gz + dz);
                    if self.distance(x, z) <= 2 * Self::LONG_LOOKUP {
                        return false;
                    }
                }
            }
        }
        !terrain.near_island_candidate(self.x, self.z, Self::LONG_LOOKUP)
    }

    pub(super) fn suitable_for_lane(self, terrain: Terrain) -> bool {
        if !self.isolated(terrain) {
            return false;
        }
        // Sample both ends and the middle of the new plots. Avoid large
        // hillside cuts and filling shorelines to the center elevation.
        for dx in [-Self::LEVEL, -10, 0, 10, Self::LEVEL] {
            for dz in [
                Self::LEVEL + 1,
                Self::LEVEL + 10,
                Self::LEVEL + Self::EXTENSION,
            ] {
                let y = terrain.surface(self.x + dx, self.z + dz).0;
                if y <= super::SEA + 1 || (y - self.y).abs() > 4 {
                    return false;
                }
            }
        }
        Self {
            long_lane: true,
            ..self
        }
        .walkable_exit(terrain)
    }

    pub(in crate::world::terrain) fn foundation(self, x: i32, z: i32) -> bool {
        self.distance(x, z) <= Self::LEVEL
    }
    pub(in crate::world::terrain) fn reserves(self, x: i32, z: i32, reach: i32) -> bool {
        self.distance(x, z) <= Self::EDGE + reach
    }
    pub(in crate::world::terrain) fn ground_weight(self, x: i32, z: i32) -> f64 {
        let t = f64::from(self.distance(x, z) - Self::LEVEL) / f64::from(Self::EDGE - Self::LEVEL);
        smooth(t.clamp(0., 1.))
    }
    pub(in crate::world::terrain) fn grade(self, x: i32, z: i32, h: i32) -> i32 {
        blend(self.y as f64, h as f64, self.ground_weight(x, z)).round() as i32
    }
}

#[cfg(test)]
mod tests {
    use super::super::Terrain;
    use crate::world::terrain::Features;
    use anyhow::Result;

    #[test]
    fn original_sites_keep_their_blocks_heights_and_biomes() -> Result<()> {
        // Captured before centralizing the village margins. Include the gap
        // between two close sites on either side of X zero, and sloped roads.
        for (seed, x, z, residents, expected) in [
            (1188, -1, 12, 0, 0x91c1ce0dbfe061a7),
            (1188, -1, 12, 6, 0xb88b574924cdef8f),
            (1188, 0, 12, 6, 0x6845ca882d2c31d7),
            (12613, 3, 2, 4, 0x401e06f3449ffc43),
            (12613, 3, 2, 5, 0x9d95006890252144),
            (12, 8, 10, 5, 0xac6fed1f101097ec),
            (31, 12, 14, 6, 0x0d814f091655bf55),
            (13, 13, 4, 6, 0x5013077b8b28f5e6),
            (2012, 24, 26, 6, 0xf222dbad23b6a3a9),
        ] {
            let terrain = Terrain { seed };
            let c = terrain.generate(
                (x, z),
                true,
                Features {
                    residents,
                    ..Features::CURRENT
                },
            )?;
            let mut sum = 0xcbf29ce484222325u64;
            let mut add = |b: u8| sum = (sum ^ u64::from(b)).wrapping_mul(0x100000001b3);
            for s in &c.sections {
                add(s.y as u8);
                for &v in s.blocks.iter().chain(s.data.iter()) {
                    add(v as u8);
                }
            }
            for &biome in c.biomes.iter() {
                add(biome as u8);
            }
            for &height in c.height_map.iter() {
                for b in height.to_be_bytes() {
                    add(b);
                }
            }
            assert_eq!(
                sum, expected,
                "seed {seed}, ({x},{z}), village revision {residents}"
            );
        }
        Ok(())
    }

    #[test]
    fn close_candidates_and_steep_ground_decline_long_lanes() {
        let close = Terrain { seed: 1188 };
        let sites = close.villages((-1, 12));
        assert_eq!(sites.len(), 2);
        for site in sites {
            assert!(!site.isolated(close));
        }
        let steep = Terrain { seed: 12613 };
        let site = steep.villages((4, 2))[0];
        assert!(!site.suitable_for_lane(steep));
    }

    #[test]
    fn long_lane_declines_revision_six_on_either_side_of_the_boundary() -> Result<()> {
        use crate::{
            config::{Generator, Mode},
            world::{BlockPos, Chunk, World},
        };
        let terrain = Terrain { seed: 7261 };
        let site = terrain.villages((10, 6))[0];
        assert_eq!((site.x, site.y, site.z), (174, 90, 96));
        assert!(site.suitable_for_lane(terrain));
        let previous = Features {
            residents: 6,
            ..Features::CURRENT
        };
        let north = BlockPos {
            x: 177,
            y: 91,
            z: 127,
        };
        let south = BlockPos { z: 128, ..north };
        for (old, fresh) in [(north, south), (south, north)] {
            let dir = tempfile::tempdir()?;
            let before;
            {
                let w = World::open_generated(
                    dir.path(),
                    Some(Mode::Survival),
                    Generator::Overworld,
                    Some(7261),
                )?;
                let mut level = terrain.generate(old.column(), true, previous)?;
                level.set(old, 35, 9);
                w.save_batch([&Chunk {
                    level,
                    extra: Default::default(),
                }])?;
                before = w.saved_column(old.column())?;
            }
            let baseline = terrain.generate(fresh.column(), true, previous)?;
            for _ in 0..2 {
                let mut w = World::open(dir.path())?;
                let key = fresh.column();
                let f = w.terrain_features(key)?;
                assert!(f.south_house_at(key, site.x, site.z));
                assert!(!f.long_lane_at(key, site.x, site.z));
                w.load(key)?;
                w.load(old.column())?;
                assert_eq!(w.block(old), (35, 9));
                for x in key.0 * 16..key.0 * 16 + 16 {
                    for z in key.1 * 16..key.1 * 16 + 16 {
                        for y in 80..=100 {
                            let p = BlockPos { x, y, z };
                            assert_eq!(w.block(p), baseline.read(p));
                        }
                    }
                }
                w.save_batch([&w.columns[&key]])?;
                assert_eq!(w.saved_column(old.column())?, before);
            }
        }
        Ok(())
    }

    #[test]
    fn new_lane_never_splits_its_buildings_or_field_across_generation_order() -> Result<()> {
        use crate::{
            config::{Generator, Mode},
            world::{BlockPos, World},
        };
        let terrain = Terrain { seed: 7261 };
        for reverse in [false, true] {
            let dir = tempfile::tempdir()?;
            let mut keys = [(9, 7), (10, 7), (11, 7), (11, 8), (10, 8), (9, 8)];
            if reverse {
                keys.reverse();
            }
            {
                let mut w = World::open_generated(
                    dir.path(),
                    Some(Mode::Survival),
                    Generator::Overworld,
                    Some(7261),
                )?;
                for key in keys {
                    w.load(key)?;
                    w.save_batch([&w.columns[&key]])?;
                }
            }
            let mut w = World::open(dir.path())?;
            for key in keys {
                w.load(key)?;
                let col = terrain.column(key)?;
                for x in key.0 * 16..key.0 * 16 + 16 {
                    for z in key.1 * 16..key.1 * 16 + 16 {
                        for y in 86..=99 {
                            let p = BlockPos { x, y, z };
                            assert_eq!(w.block(p), col.read(p));
                        }
                    }
                }
            }
            assert_eq!(
                w.block(BlockPos {
                    x: 177,
                    y: 91,
                    z: 127
                }),
                (64, 0)
            );
            assert_eq!(
                w.block(BlockPos {
                    x: 181,
                    y: 91,
                    z: 128
                }),
                (47, 0)
            );
            assert_eq!(
                w.block(BlockPos {
                    x: 156,
                    y: 91,
                    z: 128
                }),
                (9, 0)
            );
        }
        Ok(())
    }
}
