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
}
