//! An open-sided forge on a side street, with a separate timber storeroom.
use super::{Column, Draw, Item, Terrain, Village, write_contents};
use crate::world::{mob::resident, terrain::Features};
use anyhow::Result;

impl Village {
    pub(in crate::world::terrain) fn smithy(
        self,
        c: &mut Column,
        terrain: Terrain,
        features: Features,
    ) -> Result<()> {
        let key = (c.x, c.z);
        if !features.smithy_at(key, self.x, self.z) {
            return Ok(());
        }
        let mut rng = Draw(terrain.hash(self.x, self.z, 0x534d495448));
        if rng.next(3) != 0 {
            return Ok(());
        }
        let at = |u, y, v| self.at(u, y, v);
        let mut place = |u, y, v, id, meta| {
            let p = at(u, y, v);
            if p.column() == key {
                c.set(p, id, meta);
            }
        };
        // Keep the lava in a stone basin at the rear, away from timber.
        for u in -13..=-5 {
            for v in 12..=18 {
                place(u, 0, v, 4, 0);
                for y in 1..=3 {
                    let block = if u == -13 || v == 18 || v == 14 && u < -9 {
                        4
                    } else if v == 12 {
                        if u == -5 || u == -9 {
                            17
                        } else if y == 2 && matches!(u, -11 | -7) {
                            102
                        } else {
                            5
                        }
                    } else if u == -5 && matches!(v, 15 | 17) {
                        85
                    } else {
                        0
                    };
                    place(u, y, v, block, 0);
                }
                place(u, 4, v, 4, 0);
                if matches!(u, -13 | -5) || matches!(v, 12 | 18) {
                    place(u, 5, v, 44, 0);
                }
            }
        }
        for u in -4..=-2 {
            for v in 14..=16 {
                place(u, 0, v, 13, 0);
            }
        }
        for u in -12..=-9 {
            place(u, 1, 16, 4, 0);
            if matches!(u, -11 | -10) {
                place(u, 1, 17, 11, 0);
                place(u, 2, 18, 101, 0);
            } else {
                place(u, 1, 17, 4, 0);
            }
        }
        place(-8, 1, 16, 4, 0);
        for dy in [2, 3] {
            let furnace = at(-8, dy, 16);
            if furnace.column() == key {
                c.set(furnace, 61, 2);
                c.new_container(furnace, "Furnace");
            }
        }
        let smith = at(-9, 1, 14);
        if smith.column() == key {
            c.entities()?.push(resident(smith, 3));
        }
        let chest = at(-8, 1, 13);
        if chest.column() == key {
            c.set(chest, 54, 3);
            c.new_container(chest, "Chest");
            let mut tile = c.tile(chest).unwrap().clone();
            let mut slots = vec![None; 27];
            // Observed stack families, with approximate weights and slot counts.
            for _ in 0..3 + rng.next(6) {
                let (id, count) = match rng.next(24) {
                    0 => (264, 1 + rng.next(3)),
                    1..=3 => (265, 1 + rng.next(5)),
                    4..=5 => (266, 1 + rng.next(3)),
                    6..=9 => (297, 1 + rng.next(3)),
                    10..=12 => (260, 1 + rng.next(3)),
                    13..=14 => (49, 3 + rng.next(5)),
                    15..=16 => (6, 3 + rng.next(5)),
                    17..=18 => (257, 1),
                    19 => (267, 1),
                    n => (306 + n - 20, 1),
                };
                let mut slot = rng.next(27) as usize;
                while slots[slot].is_some() {
                    slot = (slot + 1) % 27;
                }
                slots[slot] = Some(Item::new(id as i16, count as i8, 0));
            }
            write_contents(&mut tile, &slots)?;
            c.put_tile(chest, tile);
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
    fn smithy_straddling_revision_one_stays_absent_in_either_order() -> Result<()> {
        let terrain = Terrain { seed: 49 };
        let chest = BlockPos {
            x: 153,
            y: 83,
            z: 127,
        };
        let kiln = BlockPos {
            x: 153,
            y: 84,
            z: 130,
        };
        assert_eq!(terrain.column(chest.column())?.read(chest), (54, 3));
        assert_eq!(terrain.column(kiln.column())?.read(kiln), (61, 2));
        for (old, fresh) in [(chest, kiln), (kiln, chest)] {
            let dir = tempfile::tempdir()?;
            let before;
            {
                let w = World::open_generated(
                    dir.path(),
                    Some(Mode::Survival),
                    Generator::Overworld,
                    Some(49),
                )?;
                let mut level = terrain.generate(
                    old.column(),
                    true,
                    Features {
                        residents: 1,
                        ..Features::CURRENT
                    },
                )?;
                assert_eq!(level.read(old), (0, 0));
                level.set(old, 35, 7);
                w.save_batch([&Chunk {
                    level,
                    extra: Default::default(),
                }])?;
                before = w.saved_column(old.column())?;
            }
            for _ in 0..2 {
                let mut w = World::open(dir.path())?;
                let policy = w.terrain_features(fresh.column())?;
                assert!(policy.residents_at(fresh.column(), 145, 114));
                assert!(!policy.smithy_at(fresh.column(), 145, 114));
                w.load(fresh.column())?;
                w.load(old.column())?;
                assert_eq!(w.block(old), (35, 7));
                assert_eq!(w.block(fresh), (0, 0));
                w.save_batch([&w.columns[&fresh.column()]])?;
                assert_eq!(w.saved_column(old.column())?, before);
            }
        }
        Ok(())
    }
}
