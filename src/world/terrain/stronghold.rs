//! Three seeded underground strongholds. Each fits inside a single generation-policy cell.
use super::{BlockPos, Column, Coord, Draw, Terrain, inside};
use crate::{
    inventory::Item,
    world::{chest::write_contents, mob::spawner},
};
use anyhow::Result;

#[derive(Clone, Copy, Debug)]
pub(in crate::world) struct Stronghold {
    pub(in crate::world) center: BlockPos,
}
impl Terrain {
    pub(in crate::world) fn strongholds(self) -> [Stronghold; 3] {
        let mut rng = Draw(self.hash(0, 0, 0x504f5254));
        let phase = f64::from(rng.next(360)).to_radians();
        std::array::from_fn(|n| {
            let angle = phase + n as f64 * std::f64::consts::TAU / 3.;
            let radius = f64::from(40 + rng.next(33)) * 16.;
            let (dz, dx) = angle.sin_cos();
            // Keep the entire complex clear of the edge shared with older generation.
            let anchor = |v: f64| (v as i32).div_euclid(128) * 128 + 63;
            Stronghold {
                center: BlockPos {
                    x: anchor(radius * dx),
                    y: (19 + rng.next(18)) as u8,
                    z: anchor(radius * dz),
                },
            }
        })
    }
}
impl Stronghold {
    pub(super) fn cell(self) -> Coord {
        (self.center.x.div_euclid(128), self.center.z.div_euclid(128))
    }
    pub(super) fn build(self, c: &mut Column, terrain: Terrain, revision: i8) -> Result<()> {
        let base = self.center;
        let at = |dx, dy: i32, dz| BlockPos {
            x: base.x + dx,
            y: (i32::from(base.y) + dy) as u8,
            z: base.z + dz,
        };
        // Portal chamber and library are connected by a vaulted passage. The entrance
        // stair rises toward the nearest natural caves without cutting the surface.
        for x in c.x * 16..c.x * 16 + 16 {
            for z in c.z * 16..c.z * 16 + 16 {
                let (dx, dz) = (x - base.x, z - base.z);
                let portal = dx.abs() <= 6 && (-7..=7).contains(&dz);
                let passage = dx.abs() <= 2 && (7..=22).contains(&dz);
                let library = (-7..=7).contains(&dx) && (22..=34).contains(&dz);
                let stair = (-21..=-6).contains(&dx) && dz.abs() <= 2;
                if !(portal || passage || library || stair) {
                    continue;
                }
                let floor = if stair { (-dx - 6) / 2 - 1 } else { -1 };
                let roof = floor
                    + if library {
                        7
                    } else if portal {
                        6
                    } else {
                        5
                    };
                let walls = if portal {
                    dx.abs() == 6 || dz.abs() == 7
                } else if passage {
                    dx.abs() == 2
                } else if library {
                    dx.abs() == 7 || dz == 22 || dz == 34
                } else {
                    dz.abs() == 2
                };
                for dy in floor..=roof {
                    let p = at(dx, dy, dz);
                    let door = (dz == 7 || dz == 22) && dx.abs() <= 1 || dx == -6 && dz.abs() <= 1;
                    let stone =
                        dy == floor || dy == roof || walls && !(door && (0..=2).contains(&dy));
                    let roll = terrain.hash(x, z, 400 + u64::from(p.y));
                    let (mut id, mut meta) = if !stone {
                        (0, 0)
                    } else if revision >= 2 {
                        // Rounded from the original seed-12529 survey, including
                        // infested stone brick in the structure's outer shell.
                        match roll % 100 {
                            0..=4 => (97, 2),
                            5..=32 => (98, 1),
                            33..=51 => (98, 2),
                            _ => (98, 0),
                        }
                    } else {
                        (
                            98,
                            match roll % 13 {
                                0 | 1 => 1,
                                2 => 2,
                                _ => 0,
                            },
                        )
                    };
                    if library
                        && !stone
                        && (dx.abs() == 5 || dx.abs() == 3)
                        && (24..=31).contains(&dz)
                        && (0..=2).contains(&dy)
                    {
                        id = 47;
                    }
                    if stair && dx % 2 == 0 && dy == floor + 1 && dz.abs() < 2 {
                        id = 109;
                        meta = 1;
                    }
                    if portal && dy == 0 {
                        if dx.abs() <= 1 && dz.abs() <= 1 {
                            id = 0;
                        } else if let Some(facing) = frame(dx, dz) {
                            id = 120;
                            meta = facing
                                | if terrain.hash(x, z, 0x455945).is_multiple_of(10) {
                                    4
                                } else {
                                    0
                                };
                        }
                    }
                    if portal && dy == -1 && dx.abs() <= 1 && dz.abs() <= 1 {
                        id = 11;
                        meta = 0
                    }
                    if matches!(c.read(p).0, 52 | 54 | 61 | 62 | 63 | 68) {
                        c.remove_tile_entity(p);
                    }
                    c.set(p, id, meta);
                }
            }
        }
        let cage = at(4, 0, 3);
        if inside(c, cage.x, cage.z) {
            c.set(cage, 52, 0);
            c.put_tile(cage, spawner::tile(cage, "Silverfish"));
        }
        let chest = at(0, 0, 31);
        if inside(c, chest.x, chest.z) {
            c.set(chest, 54, 2);
            c.new_container(chest, "Chest");
            let mut slots = vec![None; 27];
            let mut r = Draw(terrain.hash(chest.x, chest.z, 0x424f4f4b));
            slots[r.next(13) as usize] = Some(Item::new(340, 1 + r.next(3) as i8, 0));
            slots[13 + r.next(14) as usize] = Some(Item::new(339, 2 + r.next(4) as i8, 0));
            let mut tag = c.tile(chest).unwrap().clone();
            write_contents(&mut tag, &slots)?;
            c.put_tile(chest, tag);
        }
        Ok(())
    }
}
pub(in crate::world) fn frame(dx: i32, dz: i32) -> Option<u8> {
    match (dx, dz) {
        (-1..=1, -2) => Some(0),
        (2, -1..=1) => Some(1),
        (-1..=1, 2) => Some(2),
        (-2, -1..=1) => Some(3),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        config::{Generator, Mode},
        world::{Chunk, World, terrain::Features},
    };
    #[test]
    fn earlier_stronghold_cells_keep_their_masonry_across_unvisited_chunks() -> Result<()> {
        let terrain = Terrain { seed: 12613 };
        let site = terrain.strongholds()[0].center;
        let host = BlockPos {
            x: site.x - 2,
            z: site.z + 15,
            ..site
        };
        let key = host.column();
        assert_ne!(key, site.column());
        assert_eq!(terrain.column(key)?.read(host), (97, 2));
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(terrain.seed),
            )?;
            let level = terrain.generate(
                site.column(),
                true,
                Features {
                    strongholds: 1,
                    ..Features::CURRENT
                },
            )?;
            w.save_batch([&Chunk {
                level,
                extra: Default::default(),
            }])?;
        }
        let mut w = World::open(dir.path())?;
        assert_eq!(w.terrain_features(key)?.strongholds, 1);
        w.load(key)?;
        assert_eq!(w.block(host).0, 98);
        Ok(())
    }

    #[test]
    fn an_existing_ravine_era_chunk_excludes_the_whole_new_stronghold() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let terrain = Terrain { seed: 12613 };
        let site = terrain.strongholds()[0].center;
        let origin = site.column();
        let old = (origin.0 - 2, origin.1 - 2);
        let mut original = terrain.generate(
            old,
            true,
            Features {
                ravines: 1,
                ..Features::LEGACY
            },
        )?;
        original.extra.remove("KousakaStrongholds");
        {
            let mut world = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(12613),
            )?;
            world.save_batch([&Chunk {
                level: original,
                extra: Default::default(),
            }])?;
            let policy = world.terrain_features(origin)?;
            assert_eq!((policy.ravines, policy.strongholds), (1, 0));
            world.load(origin)?;
            assert_ne!(
                world
                    .block(BlockPos {
                        x: site.x - 2,
                        ..site
                    })
                    .0,
                120
            );
        }
        let mut world = World::open(dir.path())?;
        assert_eq!(world.terrain_features(origin)?.strongholds, 0);
        let other = terrain.strongholds()[1].center;
        let frame = BlockPos {
            x: other.x - 2,
            ..other
        };
        world.load(frame.column())?;
        assert_eq!(world.block(frame).0, 120);
        Ok(())
    }
}
