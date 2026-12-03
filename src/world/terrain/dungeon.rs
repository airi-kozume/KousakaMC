//! Underground rooms cut into a cave wall, with the entrance left open.
use super::{BlockPos, Column, Draw, Terrain};
use crate::{
    inventory::Item,
    world::{chest::write_contents, mob::spawner},
};
use anyhow::Result;

impl Terrain {
    pub(super) fn dungeon(self, c: &mut Column) -> Result<()> {
        let mut r = Draw(self.hash(c.x, c.z, 163));
        // Keep the whole room in one column. Adding dungeons to an older save
        // cannot cut off half a room at the boundary of explored terrain.
        for _ in 0..8 {
            let x = c.x * 16 + 5 + r.next(6);
            let z = c.z * 16 + 5 + r.next(6);
            let y = (10 + r.next(49)) as u8;
            let (rx, rz) = (3 + r.next(2), 3 + r.next(2));
            let at = |dx, dy: i32, dz| BlockPos {
                x: x + dx,
                y: (i32::from(y) + dy) as u8,
                z: z + dz,
            };
            let mut openings = 0;
            let mut suitable = true;
            'room: for dz in -rz..=rz {
                for dx in -rx..=rx {
                    let rock =
                        |dy| matches!(c.read(at(dx, dy, dz)).0, 1 | 3 | 13..=16 | 21 | 56 | 73);
                    if !rock(-1) || !rock(3) {
                        suitable = false;
                        break 'room;
                    }
                    for dy in 0..3 {
                        if !rock(dy) && c.read(at(dx, dy, dz)).0 != 0 {
                            suitable = false;
                            break 'room;
                        }
                    }
                    if (dx.abs() == rx || dz.abs() == rz)
                        && c.read(at(dx, 0, dz)).0 == 0
                        && c.read(at(dx, 1, dz)).0 == 0
                    {
                        openings += 1;
                    }
                }
            }
            if !suitable || !(1..=5).contains(&openings) {
                continue;
            }
            for dz in -rz..=rz {
                for dx in -rx..=rx {
                    c.set(at(dx, -1, dz), if r.next(4) == 0 { 4 } else { 48 }, 0);
                    let edge = dx.abs() == rx || dz.abs() == rz;
                    for dy in 0..3 {
                        let p = at(dx, dy, dz);
                        if !edge || c.read(p).0 != 0 {
                            c.set(p, if edge { 4 } else { 0 }, 0);
                        }
                    }
                }
            }
            for _ in 0..2 {
                for _ in 0..5 {
                    let dx = 1 - rx + r.next(2 * rx - 1);
                    let dz = 1 - rz + r.next(2 * rz - 1);
                    let p = at(dx, 0, dz);
                    if (dx, dz) == (0, 0) || c.read(p).0 != 0 {
                        continue;
                    }
                    let around = [(0, -1, 3), (0, 1, 2), (-1, 0, 5), (1, 0, 4)]
                        .map(|(a, b, f)| (c.read(at(dx + a, 0, dz + b)).0, f));
                    let walls: Vec<_> = around.iter().filter(|(id, _)| *id == 4).collect();
                    if walls.len() != 1 || around.iter().any(|(id, _)| *id == 54) {
                        continue;
                    }
                    c.set(p, 54, walls[0].1);
                    c.new_container(p, "Chest");
                    let mut contents = vec![None; 27];
                    for _ in 0..3 + r.next(6) {
                        let (id, max, damage) = match r.next(10) {
                            0 => (329, 1, 0),
                            1 => (325, 1, 0),
                            2 => (331, 4, 0),
                            3 => (351, 1, 3),
                            4 => (297, 1, 0),
                            5 => (289, 4, 0),
                            6 | 7 => (265, 4, 0),
                            8 => (296, 4, 0),
                            _ => (287, 4, 0),
                        };
                        contents[r.next(27) as usize] =
                            Some(Item::new(id, (1 + r.next(max)) as i8, damage));
                    }
                    let mut tag = c.tile(p).unwrap().clone();
                    write_contents(&mut tag, &contents)?;
                    c.put_tile(p, tag);
                    break;
                }
            }
            let cage = at(0, 0, 0);
            let species = ["Skeleton", "Spider", "Zombie", "Zombie"][r.next(4) as usize];
            c.set(cage, 52, 0);
            c.put_tile(cage, spawner::tile(cage, species));
            break;
        }
        Ok(())
    }
}
