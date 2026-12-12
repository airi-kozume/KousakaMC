//! Snow golem climate effects and snowball flight.
use super::{BlockPos, MobEvents, World};
use crate::world::interaction::{Change, Effects, snow_support};
use std::collections::BTreeSet;

// The six-block reference trial showed a spread of about 1100 wire units per
// axis. Keep the scatter reproducible without advancing other world streams.
pub(super) fn scatter(seed: i64, id: i32, velocity: &mut [f64; 3]) {
    use crate::world::random::{Draw, mix};
    let mut draw = Draw(mix(seed as u64) ^ mix(id as u64));
    for v in velocity {
        let offset: f64 = (0..12)
            .map(|_| (f64::from(draw.next(65536)) + 0.5) / 65536. - 0.5)
            .sum();
        *v += 0.14 * offset;
    }
}

impl World {
    pub(super) fn dodge_snowball(&mut self, id: i32) -> anyhow::Result<bool> {
        use fastnbt::Value;
        let Some((key, index, mob)) = self.locate_mob(id) else {
            return Ok(false);
        };
        let Some(pos) = self.teleport_destination(&mob) else {
            return Ok(false);
        };
        let Value::Compound(mut t) =
            self.columns.get_mut(&key).unwrap().level.entities()?[index].clone()
        else {
            return Ok(false);
        };
        t.insert("Pos".into(), Value::List(pos.map(Value::Double).to_vec()));
        self.store_moved_mob(key, index, super::combat::column(pos), t)?;
        Ok(true)
    }

    pub(super) fn hot_for_snowman(&self, feet: BlockPos) -> bool {
        self.columns.get(&feet.column()).is_some_and(|chunk| {
            matches!(chunk.level.biomes[feet.index() % 256], 2 | 8 | 17 | 21 | 22)
        })
    }

    pub(super) fn snow_trails(
        &mut self,
        snowmen: Vec<[f64; 3]>,
        out: &mut MobEvents,
    ) -> anyhow::Result<()> {
        // Check support after any explosions this tick, and deduplicate shared cells.
        let mut trail = BTreeSet::new();
        for feet in snowmen {
            self.snow_trail(feet, &mut trail);
        }
        if !trail.is_empty() {
            let changes: Vec<_> = trail.into_iter().map(|p| Change::new(p, 78, 0)).collect();
            let updates = self.commit_blocks(&changes, Effects::default())?;
            out.packets.extend(updates.changes);
        }
        Ok(())
    }

    fn snow_trail(&self, [x, y, z]: [f64; 3], trail: &mut BTreeSet<BlockPos>) {
        if !(1.0..256.0).contains(&y) {
            return;
        }
        for dx in [-0.25, 0.25] {
            for dz in [-0.25, 0.25] {
                let p = BlockPos {
                    x: (x + dx).floor() as i32,
                    y: y.floor() as u8,
                    z: (z + dz).floor() as i32,
                };
                if let Some(chunk) = self.columns.get(&p.column())
                    && matches!(chunk.level.biomes[p.index() % 256], 0 | 3..=5 | 7 | 9..=13 | 18..=20)
                    && chunk.level.read(p).0 == 0
                    && snow_support(chunk.level.read(p.adjacent(0).unwrap()).0)
                {
                    trail.insert(p);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_corners_cross_columns_and_respect_support_and_biome() -> anyhow::Result<()> {
        let d = tempfile::tempdir()?;
        let mut w = World::open(d.path())?;
        for key in [(0, 0), (-1, 0), (-1, -1), (0, -1)] {
            w.fixture_biome(key, 4)?;
        }
        let mut trail = BTreeSet::new();
        w.snow_trail([0.24, 4., 0.], &mut trail);
        assert_eq!(trail.len(), 4);
        trail.clear();
        w.snow_trail([0.26, 4., 0.], &mut trail);
        assert_eq!(trail.len(), 2);
        assert!(trail.iter().all(|p| p.x == 0));
        trail.clear();
        w.fixture_biome((-1, -1), 1)?;
        w.fixture_blocks(&[
            (BlockPos { x: 0, y: 3, z: -1 }, 20, 0),
            (BlockPos { x: 0, y: 4, z: 0 }, 1, 0),
            (BlockPos { x: -1, y: 3, z: 0 }, 18, 0),
        ])?;
        w.snow_trail([0., 4., 0.], &mut trail);
        assert_eq!(trail, BTreeSet::from([BlockPos { x: -1, y: 4, z: 0 }]));
        Ok(())
    }
}
