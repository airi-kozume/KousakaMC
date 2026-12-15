//! Timber homes facing the crossroads, including the optional south reading room.
use super::{Column, Draw, Terrain, Village, put};
use crate::world::{mob::resident, terrain::Features};
use anyhow::Result;

#[derive(Clone, Copy)]
enum Lot {
    Main {
        left: i32,
        side: i32,
    },
    South {
        start: i32,
        side: i32,
        library: bool,
    },
}

impl Village {
    pub(super) fn houses(self, c: &mut Column, terrain: Terrain, features: Features) -> Result<()> {
        let key = (c.x, c.z);
        let main = [(-17, -1), (7, -1), (-14, 1)].map(|(left, side)| Lot::Main { left, side });
        // Keep the south plot clear of the farm and use an independent draw
        // so existing crop ages, forge contents and northern halls stay stable.
        let south = if features.south_house_at(key, self.x, self.z) {
            match Draw(terrain.hash(self.x, self.z, 0x504c4f54)).next(4) {
                0 => Some(Lot::South {
                    start: 14,
                    side: 1,
                    library: false,
                }),
                1 => Some(Lot::South {
                    start: 14,
                    side: 1,
                    library: true,
                }),
                _ => None,
            }
        } else {
            None
        };
        let end = [1, -1]
            .into_iter()
            .filter(|_| self.long_lane)
            .map(|side| Lot::South {
                start: 28,
                side,
                library: side == 1,
            });
        for lot in main.into_iter().chain(south).chain(end) {
            let at = |u, y, v| match lot {
                Lot::Main { left, side } => self.at(left + u, y, side * (4 + v)),
                Lot::South { start, side, .. } => self.at(side * (3 + v), y, start + u),
            };
            let house = |c: &mut Column, u, y, v, id, m| {
                let p = at(u, y, v);
                put(c, p.x, i32::from(p.y), p.z, id, m)
            };
            for u in 0..7 {
                for v in 0..6 {
                    house(c, u, 0, v, 4, 0);
                    for y in 1..=3 {
                        let edge = u == 0 || u == 6 || v == 0 || v == 5;
                        let corner = (u == 0 || u == 6) && (v == 0 || v == 5);
                        let block = if corner {
                            17
                        } else if !edge {
                            0
                        } else if y == 2 && ((u == 3 && v == 5) || ((u == 0 || u == 6) && v == 2)) {
                            102
                        } else {
                            5
                        };
                        house(c, u, y, v, block, 0);
                    }
                }
            }
            // Stairs rise towards the ridge. Reflect their orientation along with the house.
            for u in -1i32..=7 {
                let dy = 4 + (3 - (u - 3).abs()).max(0);
                for v in -1..=6 {
                    if (0..=6).contains(&u) && (v == 0 || v == 5) {
                        for y in 4..dy {
                            house(c, u, y, v, 5, 0);
                        }
                    }
                    let m = match lot {
                        Lot::Main { .. } => u8::from((u > 3) ^ self.mirrors),
                        Lot::South { .. } => 2 + u8::from(u > 3),
                    };
                    house(c, u, dy, v, if u == 3 { 5 } else { 53 }, m);
                }
            }
            let door = match lot {
                Lot::Main { side, .. } => {
                    if side < 0 {
                        1
                    } else {
                        3
                    }
                }
                Lot::South { side, .. } => {
                    if self.mirrors ^ (side < 0) {
                        2
                    } else {
                        0
                    }
                }
            };
            house(c, 3, 1, 0, 64, door);
            house(c, 3, 2, 0, 64, 8);
            for v in -3..0 {
                house(c, 3, 0, v, 13, 0);
            }
            house(c, 1, 1, 4, 58, 0);
            house(c, 5, 1, 4, 50, 5);

            let library = matches!(lot, Lot::South { library: true, .. });
            if library {
                for u in 2..=4 {
                    for dy in 1..=2 {
                        house(c, u, dy, 4, 47, 0);
                    }
                }
                house(c, 5, 1, 3, 47, 0);
                house(c, 5, 1, 2, 85, 0);
                house(c, 5, 2, 2, 72, 0);
            }
            let pos = at(2, 1, 3);
            if pos.column() == key && features.residents_at(key, self.x, self.z) {
                c.entities()?.push(resident(pos, i32::from(library)));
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
    fn south_cottage_crosses_a_chunk_with_a_clear_path_and_one_farmer() -> Result<()> {
        let terrain = Terrain { seed: 13 };
        let lot = terrain
            .villages((13, 4))
            .into_iter()
            .find(|v| (v.x, v.z) == (212, 47))
            .unwrap();
        let mut north = terrain.column((13, 3))?;
        let mut south = terrain.column((13, 4))?;
        let farmer = lot.at(6, 1, 16);
        assert_eq!(north.read(farmer), (0, 0));
        assert_eq!(north.read(lot.at(7, 1, 15)), (58, 0));
        assert_eq!(north.read(lot.at(7, 1, 16)), (0, 0));
        assert_eq!(south.read(lot.at(3, 1, 17)), (64, 0));
        for u in [1, 2, 4, 5] {
            let floor = if u < 3 { 13 } else { 4 };
            assert_eq!(south.read(lot.at(u, 0, 17)), (floor, 0));
            for y in [1, 2] {
                assert_eq!(south.read(lot.at(u, y, 17)), (0, 0));
            }
        }
        assert!(north.entities()?.contains(&resident(farmer, 0)));
        assert!(south.entities()?.is_empty());
        Ok(())
    }

    #[test]
    fn south_library_touching_revision_five_keeps_the_empty_lot_in_either_order() -> Result<()> {
        let terrain = Terrain { seed: 2012 };
        let door = BlockPos {
            x: 382,
            y: 86,
            z: 421,
        };
        let bench = BlockPos {
            x: 386,
            y: 86,
            z: 419,
        };
        let old_features = Features {
            residents: 5,
            ..Features::CURRENT
        };
        assert_eq!(terrain.column(door.column())?.read(door), (64, 0));
        assert_eq!(terrain.column(bench.column())?.read(bench), (58, 0));
        for (old, fresh) in [(door, bench), (bench, door)] {
            let dir = tempfile::tempdir()?;
            let before;
            {
                let w = World::open_generated(
                    dir.path(),
                    Some(Mode::Survival),
                    Generator::Overworld,
                    Some(2012),
                )?;
                let mut level = terrain.generate(old.column(), true, old_features)?;
                assert_eq!(level.read(old), (0, 0));
                level.set(old, 35, 11);
                w.save_batch([&Chunk {
                    level,
                    extra: Default::default(),
                }])?;
                before = w.saved_column(old.column())?;
            }
            let baseline = terrain.generate(fresh.column(), true, old_features)?;
            for _ in 0..2 {
                let mut w = World::open(dir.path())?;
                let policy = w.terrain_features(fresh.column())?;
                assert!(policy.roads_at(fresh.column(), 379, 404));
                assert!(!policy.south_house_at(fresh.column(), 379, 404));
                w.load(fresh.column())?;
                w.load(old.column())?;
                assert_eq!(w.block(old), (35, 11));
                for x in 379..=388 {
                    for z in 417..=425 {
                        for y in 85..=92 {
                            let p = BlockPos { x, y, z };
                            if p.column() == fresh.column() {
                                assert_eq!(w.block(p), baseline.read(p));
                            }
                        }
                    }
                }
                assert!(!w.loaded_mobs().any(|m| m.kind == 120));
                w.save_batch([&w.columns[&fresh.column()]])?;
                assert_eq!(w.saved_column(old.column())?, before);
            }
        }
        Ok(())
    }
}
