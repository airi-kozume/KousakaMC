//! Three-wide gravel approaches at the edge of the level building plots.
use super::{Coord, SEA, Terrain, Village, blend};
use crate::world::terrain::Features;

impl Village {
    const PAVING: i32 = 7;

    // Evaluate the proposed lane before committing to its extra plots.
    // The last gravel row is protected from carving. The next three rows
    // taper back to natural ground, so check those and three beyond them.
    pub(super) fn walkable_exit(self, terrain: Terrain) -> bool {
        let end = self.z + self.extension() + Self::LEVEL + Self::PAVING;
        for x in self.x - 1..=self.x + 1 {
            let mut last = None;
            for z in end..=self.z + self.extension() + Self::EDGE + 2 {
                let key = (x.div_euclid(16), z.div_euclid(16));
                // Always probe with the full river profile. Its influence near
                // an old cell can vary by chunk, but the lot decision must not.
                let (h, _) = terrain.land_surface(key, Features::CURRENT, x, z, &[self]);
                if z > end && h != terrain.surface(x, z).0 {
                    return false;
                }
                let graded = self.grade(x, z, h);
                let height = self
                    .approach(terrain, key, Features::CURRENT, x, z, graded)
                    .map_or(graded, |(y, _)| y);
                if height < SEA || last.is_some_and(|prev: i32| prev.abs_diff(height) > 1) {
                    return false;
                }
                if z > end
                    && height > SEA + 1
                    && (terrain.gallery_mouth(x, z, height)
                        || terrain
                            .ravine(key)
                            .and_then(|r| r.span(x, z))
                            .is_some_and(|(lo, hi)| (lo..=hi).contains(&height)))
                {
                    return false;
                }
                last = Some(height);
            }
        }
        true
    }

    pub(in crate::world::terrain) fn approach(
        self,
        terrain: Terrain,
        key: Coord,
        features: Features,
        x: i32,
        z: i32,
        ground: i32,
    ) -> Option<(i32, bool)> {
        let (dx, dz) = (x - self.x, z - self.z);
        let along = self.distance(x, z);
        let side = dx.abs().min(dz.abs());
        if !(Self::LEVEL + 1..Self::EDGE).contains(&along)
            || side >= 4
            || !features.roads_at(key, self.x, self.z)
        {
            return None;
        }
        // Sample the same endpoint from either side of a chunk boundary.
        // Across seven new rows the lane can rise or fall at most seven blocks.
        let length = Self::PAVING;
        let end_distance = Self::LEVEL + length;
        let (ex, ez) = if dx.abs() > dz.abs() {
            (self.x + dx.signum() * end_distance, self.z)
        } else {
            let start = self.z + if dz > 0 { self.extension() } else { 0 };
            (self.x, start + dz.signum() * end_distance)
        };
        let end = terrain.surface(ex, ez).0.max(SEA);
        let rise = (end - self.y).clamp(-length, length);
        let lane = self.y + (rise * (along - Self::LEVEL).min(length)) / length;
        // Blend the shoulders and the unpaved end back into the hillside.
        let weight = ((4 - side) as f64 / 3.).min(1.)
            * ((Self::EDGE - along) as f64 / f64::from(Self::EDGE - end_distance)).min(1.);
        let height = blend(ground as f64, lane as f64, weight).round() as i32;
        Some((height, along <= end_distance && side <= 1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        config::{Generator, Mode},
        world::{BlockPos, Chunk, World},
    };
    use anyhow::Result;

    #[test]
    fn mirrored_village_gravel_reaches_both_hills_and_low_ground() -> Result<()> {
        let terrain = Terrain { seed: 12613 };
        let mut columns = std::collections::BTreeMap::new();
        // The west hillside rises 18 blocks and the eastern seabed drops 10.
        for (dx, dz, end) in [(-1, 0, 78), (1, 0, 64), (0, -1, 69), (0, 1, 69)] {
            let mut previous = 71i32;
            for along in 21..=28 {
                let mut row = None;
                for across in -1..=1 {
                    let x = 76 + dx * along + dz * across;
                    let z = 38 + dz * along + dx * across;
                    let key = (i32::div_euclid(x, 16), i32::div_euclid(z, 16));
                    if let std::collections::btree_map::Entry::Vacant(entry) = columns.entry(key) {
                        entry.insert(terrain.column(key)?);
                    }
                    let block = |y| columns[&key].read(BlockPos { x, y, z }).0;
                    let y = (62..=79)
                        .rev()
                        .find(|&y| block(y) == 13)
                        .expect("missing gravel");
                    assert!((i32::from(y) - previous).abs() <= 1);
                    assert_eq!(*row.get_or_insert(y), y);
                    assert!(!matches!(block(y - 1), 0 | 8..=11));
                    assert_eq!((block(y + 1), block(y + 2)), (0, 0));
                }
                previous = i32::from(row.unwrap());
            }
            assert_eq!(previous, end);
        }
        Ok(())
    }

    #[test]
    fn revision_four_beside_the_approach_preserves_short_roads_in_both_orders() -> Result<()> {
        let terrain = Terrain { seed: 12 };
        let west = BlockPos {
            x: 127,
            y: 92,
            z: 174,
        };
        let east = BlockPos { x: 128, ..west };
        let previous = Features {
            residents: 4,
            ..Features::CURRENT
        };
        for (old, fresh) in [(west, east), (east, west)] {
            let dir = tempfile::tempdir()?;
            let before;
            {
                let world = World::open_generated(
                    dir.path(),
                    Some(Mode::Survival),
                    Generator::Overworld,
                    Some(12),
                )?;
                let mut level = terrain.generate(old.column(), true, previous)?;
                level.set(old, 35, 6);
                world.save_batch([&Chunk {
                    level,
                    extra: Default::default(),
                }])?;
                before = world.saved_column(old.column())?;
            }
            assert_eq!(terrain.column(fresh.column())?.read(fresh), (13, 0));
            let baseline = terrain.generate(fresh.column(), true, previous)?;
            for _ in 0..2 {
                let mut world = World::open(dir.path())?;
                let policy = world.terrain_features(fresh.column())?;
                assert!(policy.plots_at(fresh.column(), 101, 174));
                assert!(!policy.roads_at(fresh.column(), 101, 174));
                world.load(fresh.column())?;
                world.load(old.column())?;
                assert_eq!(world.block(old), (35, 6));
                for y in 87..=96 {
                    let p = BlockPos { y, ..fresh };
                    assert_eq!(world.block(p), baseline.read(p));
                }
                world.save_batch([&world.columns[&fresh.column()]])?;
                assert_eq!(world.saved_column(old.column())?, before);
            }
        }
        Ok(())
    }
}
