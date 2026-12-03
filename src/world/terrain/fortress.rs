//! An elevated bridge network with one blaze balcony, a wart staircase and a lava well.
//! Each footprint stays inside a versioned 128-block cell.
use super::{BlockPos, Column, Coord, Terrain};
use crate::world::mob::spawner;

struct Fortress {
    x: i32,
    z: i32,
    deck: u8,
    rotation: u8,
}
impl Fortress {
    /// Project world positions onto the two horizontal axes of the bridge.
    fn local(&self, x: i32, z: i32) -> (i32, i32) {
        let (dx, dz) = (x - self.x, z - self.z);
        match self.rotation {
            0 => (dx, dz),
            1 => (dz, -dx),
            2 => (-dx, -dz),
            _ => (-dz, dx),
        }
    }
    fn balcony_stair(&self) -> u8 {
        [2, 1, 3, 0][usize::from(self.rotation)]
    }

    fn draw(&self, c: &mut Column, x: i32, z: i32) {
        let (u, v) = self.local(x, z);
        let gallery = (-38..=-22).contains(&u) && v.abs() <= 6;
        let balcony = u.abs() <= 3 && (35..=45).contains(&v);
        let well = (18..=30).contains(&u) && (-23..=-11).contains(&v);
        let branch = (0..=20).contains(&u) && (-19..=-15).contains(&v);
        let main = (-49..=48).contains(&u) && v.abs() <= 2;
        let cross = u.abs() <= 2 && (-44..=36).contains(&v);
        let crossing = u.abs() <= 5 && v.abs() <= 5;
        if !(gallery || balcony || well || branch || main || cross || crossing) {
            return;
        }
        let rise = if v >= 33 {
            2
        } else if v == 32 {
            1
        } else {
            0
        };
        let floor = self.deck + rise;
        let p = |y| BlockPos { x, y, z };
        // Intermittent piers extend to the first solid material under the span.
        let pier = (u.rem_euclid(15) <= 1 && v.abs() <= 2)
            || (v.rem_euclid(16) <= 1 && u.abs() <= 2)
            || (gallery && (u == -38 || u == -22) && v.abs() >= 5)
            || (balcony && v >= 44 && u.abs() >= 2);
        if pier {
            for y in (1..floor - 2).rev() {
                if !matches!(c.read(p(y)).0, 0 | 10 | 11 | 39 | 40 | 51 | 89) {
                    break;
                }
                c.set(p(y), 112, 0);
            }
        }
        let wart = gallery && (-34..=-30).contains(&u) && (2..=3).contains(&v.abs());
        let lava = well && (u, v) == (24, -17);
        for y in floor - 2..=floor {
            c.set(p(y), 112, 0);
        }
        if wart {
            c.set(p(floor), 88, 0);
        }
        if lava {
            c.set(p(floor), 11, 0);
        }
        let chamber_wall = (gallery && (v.abs() == 6 || (u == -38 || u == -22) && v.abs() > 1))
            || (well && (u == 30 || v == -23 || v == -11 || u == 18 && !(-18..=-16).contains(&v)))
            || (branch && !well && u > 2 && (v == -19 || v == -15));
        let corridor_wall =
            cross && v < -5 && u.abs() == 2 && !(u == 2 && (-18..=-16).contains(&v));
        let enclosed = gallery || well || branch && u > 2 || cross && v < -5;
        let balcony_wall = balcony && (u.abs() == 3 || v == 45 || v == 35 && u.abs() >= 2);
        let rail = (!enclosed
            && !balcony
            && (main && v.abs() == 2 && u.abs() > 5
                || cross && u.abs() == 2 && v.abs() > 5
                || crossing && (u.abs() == 5 && v.abs() > 2 || v.abs() == 5 && u.abs() > 2)))
            || balcony_wall;
        for dy in 1..=6 {
            let (id, meta) = if chamber_wall || corridor_wall {
                if dy == 2 && (u + v).rem_euclid(4) <= 1 {
                    (113, 0)
                } else {
                    (112, 0)
                }
            } else if enclosed && dy >= 5 {
                (112, 0)
            } else if wart && dy == 1 {
                (115, 0)
            } else if balcony && (u, v, dy) == (0, 41, 1) {
                (52, 0)
            } else if rail && dy == 1 {
                (112, 0)
            } else if rail && dy == 2 && (balcony_wall || (u + v).rem_euclid(5) < 2) {
                (113, 0)
            } else if dy == 1 && (31..=32).contains(&v) && u.abs() <= 1 {
                (114, self.balcony_stair())
            } else if gallery && dy == 1 && u == -31 && v.abs() <= 1 {
                (114, [0, 2, 1, 3][usize::from(self.rotation)])
            } else {
                (0, 0)
            };
            let at = p(floor + dy);
            c.set(at, id, meta);
            if id == 52 {
                c.put_tile(at, spawner::tile(at, "Blaze"));
            }
        }
    }
}

impl Terrain {
    fn fortress(self, key: Coord) -> Option<Fortress> {
        let region = (key.0.div_euclid(16), key.1.div_euclid(16));
        let h = self.hash(region.0, region.1, 0x464f5254);
        if h.is_multiple_of(3) {
            return None;
        }
        let cell = (
            region.0 * 2 + (h & 1) as i32,
            region.1 * 2 + ((h >> 1) & 1) as i32,
        );
        if (key.0.div_euclid(8), key.1.div_euclid(8)) != cell {
            return None;
        }
        Some(Fortress {
            x: cell.0 * 128 + 64,
            z: cell.1 * 128 + 64,
            deck: 54 + ((h >> 12) % 12) as u8,
            rotation: ((h >> 20) % 4) as u8,
        })
    }
    pub(super) fn build_fortress(self, key: Coord, c: &mut Column) {
        let Some(f) = self.fortress(key) else {
            return;
        };
        for z in key.1 * 16..key.1 * 16 + 16 {
            for x in key.0 * 16..key.0 * 16 + 16 {
                f.draw(c, x, z);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Chunk, Dimension, World};
    #[test]
    fn one_existing_nether_column_keeps_a_fortress_out_of_the_entire_cell() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let _root = World::open(dir.path())?;
        let terrain = Terrain { seed: 0 };
        let cage = BlockPos {
            x: -105,
            y: 60,
            z: -64,
        };
        assert_eq!(terrain.nether_column(cage.column(), true).read(cage).0, 52);
        let old = (-8, -8);
        let mut column = terrain.nether_column(old, false);
        column.extra.remove("KousakaFortresses");
        {
            let world = World::open_realm(dir.path(), None, Dimension::Nether)?;
            world.save_batch([&Chunk {
                level: column,
                extra: Default::default(),
            }])?;
        }
        let mut world = World::open_realm(dir.path(), None, Dimension::Nether)?;
        world.load(cage.column())?;
        assert_ne!(world.block(cage).0, 52);
        assert_eq!(
            world.columns[&cage.column()].level.extra["KousakaFortresses"],
            fastnbt::Value::Byte(0)
        );
        Ok(())
    }
}
