//! Period structures assembled from original layouts in world coordinates.
use super::{Column, Coord, Draw, SEA, Terrain, blend, put, smooth};
use crate::{
    inventory::Item,
    world::{BlockPos, chest::write_contents},
};
use anyhow::Result;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Village {
    x: i32,
    z: i32,
    y: i32,
    mirrors: bool,
}
impl Village {
    pub(super) fn distance(self, x: i32, z: i32) -> i32 {
        (x - self.x).abs().max((z - self.z).abs())
    }
    pub(super) fn grade(self, x: i32, z: i32, h: i32) -> i32 {
        let t = ((self.distance(x, z) - 21) as f64 / 11.).clamp(0., 1.);
        blend(self.y as f64, h as f64, smooth(t)).round() as i32
    }
    pub(super) fn at(self, u: i32, dy: i32, v: i32) -> BlockPos {
        BlockPos {
            x: self.x + if self.mirrors { -u } else { u },
            y: (self.y + dy) as u8,
            z: self.z + v,
        }
    }
    pub(super) fn build(self, c: &mut Column, raised: bool) {
        let place = |c: &mut Column, u: i32, dy: i32, v: i32, id, m| {
            let p = self.at(u, dy, v);
            put(c, p.x, i32::from(p.y), p.z, id, m)
        };
        // Connect four plots to a gravel crossroads, with a covered well beside it.
        for t in -21..=21 {
            for w in -1..=1 {
                place(c, t, 0, w, 13, 0);
                place(c, w, 0, t, 13, 0);
            }
        }
        for u in 2..=7 {
            for v in 2..=7 {
                if u == 2 || u == 7 || v == 2 || v == 7 {
                    if raised {
                        place(c, u, 1, v, 13, 0);
                    }
                    continue;
                }
                let edge = u == 3 || u == 6 || v == 3 || v == 6;
                for dy in -1..=i32::from(raised) {
                    place(c, u, dy, v, if edge { 4 } else { 9 }, 0);
                }
                if raised && edge {
                    place(c, u, 2, v, 4, 0);
                }
                if (u == 3 || u == 6) && (v == 3 || v == 6) {
                    for dy in (if raised { 3 } else { 1 })..=3 + i32::from(raised) {
                        place(c, u, dy, v, 85, 0);
                    }
                }
                if raised {
                    place(c, u, 5, v, 4, 0);
                } else {
                    place(c, u, 4, v, 44, 3);
                }
            }
        }
        for (left, side) in [(-17, -1), (7, -1), (-14, 1)] {
            // All three entrances face the main road.
            let house = |c: &mut Column, u: i32, y, v: i32, id, m| {
                place(c, left + u, y, side * (4 + v), id, m)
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
                    let m = u8::from((u > 3) ^ self.mirrors);
                    house(c, u, dy, v, if u == 3 { 5 } else { 53 }, m);
                }
            }
            house(c, 3, 1, 0, 64, if side < 0 { 1 } else { 3 });
            house(c, 3, 2, 0, 64, 8);
            for v in -3..0 {
                house(c, 3, 0, v, 13, 0);
            }
            house(c, 1, 1, 4, 58, 0);
            house(c, 5, 1, 4, 50, 5);
        }
        // An irrigated village wheat plot with a log border.
        let bed = i32::from(raised);
        for u in 9..=17 {
            for v in 5..=12 {
                if u == 9 || u == 17 || v == 5 || v == 12 {
                    place(c, u, bed, v, 17, 0);
                } else if u == 13 {
                    place(c, u, bed, v, 9, 0);
                } else {
                    place(c, u, bed, v, 60, 7);
                    place(c, u, bed + 1, v, 59, 7);
                }
            }
        }
    }
}

/// Stock a period stationary chest once, as part of creating its owning column.
fn stock_chest(c: &mut Column, p: BlockPos, facing: u8, mut draws: Draw) -> Result<()> {
    c.set(p, 54, facing);
    c.new_container(p, "Chest");
    let mut tag = c.tile(p).unwrap().clone();
    let mut slots = vec![None; 27];
    // Item families and stack sizes are drawn from a 1.2.5 shaft survey.
    for _ in 0..3 + draws.next(3) {
        let (id, min, max, damage) = match draws.next(18) {
            0 => (264, 1, 2, 0),
            1 => (266, 1, 3, 0),
            2 | 3 => (331, 4, 6, 0),
            4 | 5 => (351, 4, 9, 4),
            6 => (361, 2, 4, 0),
            7 => (362, 2, 4, 0),
            8 | 9 => (66, 4, 8, 0),
            10..=12 => (265, 1, 5, 0),
            13 | 14 => (263, 3, 8, 0),
            _ => (297, 1, 3, 0),
        };
        let mut slot = draws.next(27) as usize;
        while slots[slot].is_some() {
            slot = (slot + 1) % 27;
        }
        slots[slot] = Some(Item::new(
            id,
            (min + draws.next(max - min + 1)) as i8,
            damage,
        ));
    }
    write_contents(&mut tag, &slots)?;
    c.put_tile(p, tag);
    Ok(())
}

impl Terrain {
    pub(super) fn villages(self, key: Coord) -> Vec<Village> {
        let (ox, oz) = (key.0 * 16, key.1 * 16);
        let mut sites = Vec::new();
        // Reserve 32 blocks around the village plus the full reach of a canopy.
        let margin = 32 + super::jungle::REACH;
        for gz in (oz - margin).div_euclid(256)..=(oz + 15 + margin).div_euclid(256) {
            for gx in (ox - margin).div_euclid(256)..=(ox + 15 + margin).div_euclid(256) {
                let mut r = Draw(self.hash(gx, gz, 67));
                let (x, z) = (gx * 256 + 32 + r.next(192), gz * 256 + 32 + r.next(192));
                if x < ox - margin
                    || x > ox + 15 + margin
                    || z < oz - margin
                    || z > oz + 15 + margin
                {
                    continue;
                }
                let (y, biome) = self.surface(x, z);
                if y <= SEA + 1 || !matches!(biome, 1 | 2) {
                    continue;
                }
                sites.push(Village {
                    x,
                    z,
                    y,
                    mirrors: r.next(2) == 0,
                });
            }
        }
        sites
    }

    pub(super) fn mines(self, c: &mut Column) -> Result<()> {
        let (ox, oz) = (c.x * 16, c.z * 16);
        for gz in (oz - 40).div_euclid(176)..=(oz + 55).div_euclid(176) {
            for gx in (ox - 40).div_euclid(176)..=(ox + 55).div_euclid(176) {
                let mut r = Draw(self.hash(gx, gz, 71));
                let (x, z) = (gx * 176 + 24 + r.next(128), gz * 176 + 24 + r.next(128));
                let y = 14 + r.next(24);
                let rotated = r.next(2) == 1;
                let length = 26 + r.next(12);
                for pz in oz..oz + 16 {
                    for px in ox..ox + 16 {
                        let (u, v) = if rotated {
                            (pz - z, px - x)
                        } else {
                            (px - x, pz - z)
                        };
                        let cross = u.abs() <= 1 || (u - 18).abs() <= 1 || (u + 18).abs() <= 1;
                        let along = (v.abs() <= 1 || (v - 12).abs() <= 1) && u.abs() <= length;
                        let across = cross && (-14..=20).contains(&v);
                        if !along && !across {
                            continue;
                        }
                        let put = |c: &mut Column, dy, id, m| put(c, px, y + dy, pz, id, m);
                        for dy in 1..=3 {
                            put(c, dy, 0, 0);
                        }
                        let base = c
                            .read(BlockPos {
                                x: px,
                                y: y as u8,
                                z: pz,
                            })
                            .0;
                        if matches!(base, 0 | 8..=11) {
                            put(c, 0, 5, 0);
                        }
                        let (t, offset) = if along {
                            (u, if v > 5 { v - 12 } else { v })
                        } else {
                            (
                                v,
                                if u > 9 {
                                    u - 18
                                } else if u < -9 {
                                    u + 18
                                } else {
                                    u
                                },
                            )
                        };
                        if !(along && across) && t.rem_euclid(5) == 0 {
                            put(c, 3, 5, 0);
                            if offset != 0 {
                                put(c, 1, 85, 0);
                                put(c, 2, 85, 0);
                            }
                        }
                        if (u, v) == (7, -1)
                            || ((u, v) == (-13, 13) && self.hash(x, z, 81).is_multiple_of(2))
                        {
                            let facing = match (rotated, v < 0) {
                                (true, true) => 5,
                                (true, false) => 4,
                                (false, true) => 3,
                                (false, false) => 2,
                            };
                            stock_chest(
                                c,
                                BlockPos {
                                    x: px,
                                    y: (y + 1) as u8,
                                    z: pz,
                                },
                                facing,
                                Draw(self.hash(px, pz, 82)),
                            )?;
                            continue;
                        }
                        let choice = self.hash(px, pz, 73);
                        if along && offset == 0 && choice % 9 < 6 {
                            put(c, 1, 66, u8::from(!rotated));
                        } else if offset != 0 && t.rem_euclid(5) != 0 && choice.is_multiple_of(31) {
                            put(c, 3, 30, 0);
                        } else if offset != 0 && t.rem_euclid(5) == 2 && choice.is_multiple_of(7) {
                            put(c, 1, 50, 5);
                        }
                    }
                }
            }
        }
        Ok(())
    }
}
