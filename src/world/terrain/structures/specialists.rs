//! The north lane of larger settlements. Keep these plots on the same revision.
use super::{Column, Draw, Terrain, Village};
use crate::world::{mob::resident, terrain::Features};
use anyhow::Result;

impl Village {
    pub(in crate::world::terrain) fn specialists(
        self,
        c: &mut Column,
        terrain: Terrain,
        features: Features,
    ) -> Result<()> {
        let key = (c.x, c.z);
        if !features.specialists_at(key, self.x, self.z)
            || Draw(terrain.hash(self.x, self.z, 0x424f4f4b)).next(3) != 1
        {
            return Ok(());
        }
        let mut put = |u, dy, v, id, meta| {
            let pos = self.at(u, dy, v);
            if pos.column() == key {
                c.set(pos, id, meta);
            }
        };
        for u in -14..=8 {
            put(u, 0, -11, 13, 0);
        }
        // Both timber halls face the lane. Their ridges run east to west.
        for (left, right, entrance) in [(4, 12, 8), (-17, -11, -14)] {
            for u in left..=right {
                for v in -18i32..=-12 {
                    let end = u == left || u == right;
                    let wall = matches!(v, -18 | -12);
                    put(u, 0, v, 4, 0);
                    let roof = 7 - (v + 15).abs();
                    for y in 1..roof {
                        let block = if end && wall {
                            17
                        } else if end || wall {
                            if y == 2
                                && (end && v == -15 || wall && (u == left + 2 || u == right - 2))
                            {
                                102
                            } else {
                                5
                            }
                        } else {
                            0
                        };
                        put(u, y, v, block, 0);
                    }
                    if v == -15 {
                        put(u, roof, v, 5, 0);
                    } else {
                        put(u, roof, v, 53, if v < -15 { 2 } else { 3 });
                    }
                }
            }
            put(entrance, 1, -12, 64, 1);
            put(entrance, 2, -12, 64, 8);
            put(left + 1, 1, -13, 50, 5);
        }
        // Reading room with a wall of books, two tables and a crafting bench.
        for u in 5..=11 {
            put(u, 3, -17, 47, 0);
        }
        put(11, 1, -14, 58, 0);
        for u in [6, 8, -15] {
            put(u, 1, -15, 85, 0);
            put(u, 2, -15, 72, 0);
            put(u, 1, -16, 53, 3);
        }
        // Butcher counter and a side door into the pen.
        for u in [-13, -12] {
            put(u, 1, -17, 43, 0);
        }
        put(-11, 1, -15, 64, if self.mirrors { 0 } else { 2 });
        put(-11, 2, -15, 64, 8);
        for u in -10..=-5 {
            for v in -18..=-12 {
                put(u, 0, v, 2, 0);
                if u == -5 || matches!(v, -18 | -12) {
                    put(u, 1, v, 85, 0);
                }
            }
        }
        // A ladder from the chapel nave reaches the open, crenellated roof.
        for u in -8..=-4 {
            for v in -9..=-4 {
                let edge = matches!(u, -8 | -4) || matches!(v, -9 | -4);
                put(u, 0, v, 4, 0);
                for dy in 1..=9 {
                    let block = if edge && (dy == 4 || dy == 7) && (u == -6 || v == -7) {
                        102
                    } else if edge || dy == 9 {
                        4
                    } else {
                        0
                    };
                    put(u, dy, v, block, 0);
                }
                if edge && (u + v) % 2 == 0 {
                    put(u, 10, v, 4, 0);
                }
            }
        }
        for dy in 1..=9 {
            put(-5, dy, -8, 65, 3);
        }
        for u in [-7, -6] {
            put(u, 1, -8, 67, 3);
        }
        put(-7, 1, -5, 50, 5);
        put(-6, 1, -4, 64, 1);
        put(-6, 2, -4, 64, 8);
        for v in [-3, -2] {
            put(-6, 0, v, 13, 0);
        }
        for (u, v, profession) in [(7, -14, 1), (-6, -6, 2), (-13, -14, 4)] {
            let p = self.at(u, 1, v);
            if p.column() == key {
                c.entities()?.push(resident(p, profession));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        config::{Generator, Mode},
        world::{BlockPos, Chunk, World},
    };

    #[test]
    fn library_crossing_smithy_era_cell_is_skipped_in_both_orders() -> Result<()> {
        let terrain = Terrain { seed: 131 };
        let left = BlockPos {
            x: 149,
            y: 82,
            z: 125,
        };
        let right = BlockPos {
            z: 128,
            y: 80,
            ..left
        };
        assert_eq!(terrain.column(left.column())?.read(left), (47, 0));
        assert_eq!(terrain.column(right.column())?.read(right), (58, 0));
        for (old, fresh) in [(left, right), (right, left)] {
            let dir = tempfile::tempdir()?;
            let before;
            {
                let w = World::open_generated(
                    dir.path(),
                    Some(Mode::Survival),
                    Generator::Overworld,
                    Some(131),
                )?;
                let mut level = terrain.generate(
                    old.column(),
                    true,
                    Features {
                        residents: 2,
                        ..Features::CURRENT
                    },
                )?;
                assert_eq!(level.read(old), (0, 0));
                level.set(old, 35, 5);
                w.save_batch([&Chunk {
                    level,
                    extra: Default::default(),
                }])?;
                before = w.saved_column(old.column())?;
            }
            for _ in 0..2 {
                let mut w = World::open(dir.path())?;
                let policy = w.terrain_features(fresh.column())?;
                assert!(policy.smithy_at(fresh.column(), 160, 142));
                assert!(!policy.specialists_at(fresh.column(), 160, 142));
                w.load(fresh.column())?;
                w.load(old.column())?;
                assert_eq!(w.block(old), (35, 5));
                assert_eq!(w.block(fresh), (0, 0));
                w.save_batch([&w.columns[&fresh.column()]])?;
                assert_eq!(w.saved_column(old.column())?, before);
            }
        }
        Ok(())
    }
}
