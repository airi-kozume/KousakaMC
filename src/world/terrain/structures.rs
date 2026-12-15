//! Period structures assembled from original layouts in world coordinates.
mod roads;
mod smithy;
mod specialists;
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
    pub(super) fn build(
        self,
        c: &mut Column,
        terrain: Terrain,
        raised: bool,
        features: super::Features,
    ) -> Result<()> {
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
        let plots = raised && features.plots_at((c.x, c.z), self.x, self.z);
        for u in 2..=7 {
            for v in 2..=7 {
                if u == 2 || u == 7 || v == 2 || v == 7 {
                    if raised {
                        place(c, u, 1, v, 13, 0);
                    }
                    continue;
                }
                let edge = u == 3 || u == 6 || v == 3 || v == 6;
                // The full-height well has eleven water layers above a stone floor.
                if plots {
                    place(c, u, -10, v, 4, 0);
                }
                for dy in (if plots { -9 } else { -1 })..=i32::from(raised) {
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
            // Only the column containing the resident creates the entity.
            let pos = self.at(left + 2, 1, side * 7);
            if pos.column() == (c.x, c.z) && features.residents_at(pos.column(), self.x, self.z) {
                c.entities()?.push(crate::world::mob::resident(pos, 0));
            }
        }
        if plots {
            // One or two irrigated beds share a timber border. Draw for all
            // wheat, even outside this column, to keep ages stable at seams.
            let mut rng = Draw(terrain.hash(self.x, self.z, 0x4641524d));
            let width = 7 + 6 * rng.next(2);
            for row in 0..9 {
                for i in 0..width {
                    let (u, v) = (9 + i, 5 + row);
                    match i % 6 {
                        0 => place(c, u, 1, v, 17, 0),
                        _ if matches!(row, 0 | 8) => place(c, u, 1, v, 17, 0),
                        3 => place(c, u, 1, v, 9, 0),
                        _ => {
                            place(c, u, 1, v, 60, 0);
                            place(c, u, 2, v, 59, (2 + rng.next(6)) as u8);
                        }
                    }
                }
            }
            return Ok(());
        }
        // Preserve the old 9 by 8 plot in previously explored cells.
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
        Ok(())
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

    pub(super) fn mines(self, c: &mut Column, features: super::Features) -> Result<()> {
        let (ox, oz) = (c.x * 16, c.z * 16);
        for gz in (oz - 40).div_euclid(176)..=(oz + 55).div_euclid(176) {
            for gx in (ox - 40).div_euclid(176)..=(ox + 55).div_euclid(176) {
                let mut r = Draw(self.hash(gx, gz, 71));
                let (x, z) = (gx * 176 + 24 + r.next(128), gz * 176 + 24 + r.next(128));
                let y = 14 + r.next(24);
                let rotated = r.next(2) == 1;
                let length = 26 + r.next(12);
                // The three cross galleries have no tracks. Select at most
                // one segment, clear of the loot alcoves and main route.
                let nest = match self.hash(x, z, 0x574542) % 9 {
                    branch @ 0..=2 => {
                        let u = (branch as i32 - 1) * 18;
                        let (nx, nz) = if rotated {
                            (x - 9, z + u)
                        } else {
                            (x + u, z - 9)
                        };
                        features.nest_at((c.x, c.z), nx, nz).then_some(u)
                    }
                    _ => None,
                };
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
                        if nest.is_some_and(|center| (u - center).abs() <= 1)
                            && (-14..=-4).contains(&v)
                        {
                            if v == -9 && offset == 0 {
                                let p = BlockPos {
                                    x: px,
                                    y: (y + 1) as u8,
                                    z: pz,
                                };
                                put(c, 1, 52, 0);
                                c.put_tile(p, crate::world::mob::spawner::tile(p, "CaveSpider"));
                                // The overhead web doesn't replace the cage.
                                put(c, 2, 30, 0);
                            } else if offset == 0 || v.rem_euclid(5) != 0 {
                                for dy in 1..=2 {
                                    if self.hash(px, pz, 0x574542 + dy as u64) % 100 < 35 {
                                        put(c, dy, 30, 0);
                                    }
                                }
                            }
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

#[cfg(test)]
mod resident_tests {
    use super::*;
    use crate::{
        config::{Generator, Mode},
        world::{Chunk, World, terrain::Features},
    };
    use fastnbt::Value;

    #[test]
    fn plot_crossing_revision_three_cell_keeps_the_old_channel_in_both_orders() -> Result<()> {
        let terrain = Terrain { seed: 86 };
        let north = BlockPos {
            x: 120,
            y: 73,
            z: 127,
        };
        let south = BlockPos { z: 128, ..north };
        for (old, fresh) in [(north, south), (south, north)] {
            assert_eq!(terrain.column(fresh.column())?.read(fresh), (9, 0));
            let dir = tempfile::tempdir()?;
            let before;
            {
                let world = World::open_generated(
                    dir.path(),
                    Some(Mode::Survival),
                    Generator::Overworld,
                    Some(86),
                )?;
                // A spawn column in the old cell predates the upgrade too.
                let [x, _, z] = world.spawn;
                let spawn_key = (x.div_euclid(16), z.div_euclid(16));
                if (x.div_euclid(128), z.div_euclid(128)) == (0, old.z.div_euclid(128)) {
                    let mut spawn = world.columns[&spawn_key].clone();
                    spawn
                        .level
                        .extra
                        .insert("KousakaResidents".into(), Value::Byte(3));
                    world.save_batch([&spawn])?;
                }
                let mut level = terrain.generate(
                    old.column(),
                    true,
                    Features {
                        residents: 3,
                        ..Features::CURRENT
                    },
                )?;
                assert_eq!(level.read(old), (60, 7));
                level.set(old, 35, 5);
                world.save_batch([&Chunk {
                    level,
                    extra: Default::default(),
                }])?;
                before = world.saved_column(old.column())?;
            }
            for _ in 0..2 {
                let mut world = World::open(dir.path())?;
                let policy = world.terrain_features(fresh.column())?;
                assert!(policy.specialists_at(fresh.column(), 132, 121));
                assert!(!policy.plots_at(fresh.column(), 132, 121));
                world.load(fresh.column())?;
                world.load(old.column())?;
                assert_eq!(world.block(old), (35, 5));
                assert_eq!(world.block(fresh), (60, 7));
                assert_eq!(world.block(BlockPos { x: 119, ..fresh }), (9, 0));
                world.save_batch([&world.columns[&fresh.column()]])?;
                assert_eq!(world.saved_column(old.column())?, before);
            }
        }
        Ok(())
    }

    #[test]
    fn legacy_cottage_edits_and_empty_rooms_survive_generation_next_door() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let terrain = Terrain { seed: 12613 };
        let key = (4, 1);
        let mut old = terrain.generate(
            key,
            true,
            Features {
                residents: 0,
                ..Features::CURRENT
            },
        )?;
        old.extra.remove("KousakaResidents");
        let pos = BlockPos {
            x: 67,
            y: 72,
            z: 31,
        };
        assert_eq!(old.read(pos), (0, 0));
        old.set(pos, 35, 13);
        let before;
        {
            let world = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(12613),
            )?;
            // The initial spawn chunk shares this generation cell. It also
            // predates the marker in a save made before residents were added.
            let [x, _, z] = world.spawn;
            let mut spawn = world.columns[&(x.div_euclid(16), z.div_euclid(16))].clone();
            spawn.level.extra.remove("KousakaResidents");
            world.save_batch([
                &spawn,
                &Chunk {
                    level: old,
                    extra: Default::default(),
                },
            ])?;
            before = world.saved_column(key)?.unwrap();
        }
        for _ in 0..2 {
            let mut w = World::open(dir.path())?;
            assert_eq!(w.terrain_features((5, 1))?.residents, 0);
            for k in [key, (5, 1), (5, 2)] {
                w.load(k)?;
            }
            assert_eq!(w.block(pos), (35, 13));
            assert!(!w.loaded_mobs().any(|m| m.kind == 120));
            w.save_batch([&w.columns[&(5, 1)], &w.columns[&(5, 2)]])?;
            assert_eq!(w.saved_column(key)?.unwrap(), before);
        }
        Ok(())
    }

    #[test]
    fn absent_resident_is_not_recreated_on_load() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let key = (4, 1);
        {
            let mut w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(12613),
            )?;
            w.load(key)?;
            let col = w.columns.get_mut(&key).unwrap();
            assert_eq!(col.level.extra["KousakaResidents"], Value::Byte(5));
            let mobs = col.level.entities()?;
            assert_eq!(mobs.len(), 1);
            let Value::Compound(tag) = mobs.pop().unwrap() else {
                unreachable!()
            };
            assert_eq!(tag["Profession"], Value::Int(0));
            assert_eq!(tag["Health"], Value::Short(20));
            w.save_batch([&w.columns[&key]])?;
        }
        let mut w = World::open(dir.path())?;
        w.load(key)?;
        assert!(!w.loaded_mobs().any(|m| m.kind == 120));
        Ok(())
    }
}

#[test]
fn older_mine_frontier_excludes_cage_and_webs_on_both_sides() -> Result<()> {
    use super::Features;
    use crate::{
        config::{Generator, Mode},
        world::{Chunk, World},
    };
    let terrain = Terrain { seed: 12613 };
    let cage = BlockPos {
        x: 767,
        y: 19,
        z: 493,
    };
    let east = BlockPos { x: 770, ..cage };
    assert_eq!(terrain.column(cage.column())?.read(cage), (52, 0));
    assert_eq!(terrain.column(east.column())?.read(east), (30, 0));
    for (old, new) in [(cage, east), (east, cage)] {
        let dir = tempfile::tempdir()?;
        let mut w = World::open_generated(
            dir.path(),
            Some(Mode::Survival),
            Generator::Overworld,
            Some(12613),
        )?;
        let mut level = terrain.generate(
            old.column(),
            true,
            Features {
                mines: 0,
                ..Features::CURRENT
            },
        )?;
        level.extra.remove("KousakaMines");
        level.set(old, 41, 0);
        w.save_batch([&Chunk {
            level,
            extra: Default::default(),
        }])?;
        w.load(new.column())?;
        w.load(old.column())?;
        assert_eq!(w.block(old), (41, 0));
        assert_eq!(
            w.block(new),
            terrain
                .generate(
                    new.column(),
                    true,
                    Features {
                        mines: 0,
                        ..Features::CURRENT
                    }
                )?
                .read(new)
        );
    }
    Ok(())
}
