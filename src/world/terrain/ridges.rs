//! Biome variants within existing relief. The same sparse oak sites cross
//! the edge of a mountain. Desert sand layers vary over the raised ground.
use super::Terrain;

impl Terrain {
    pub(super) fn ridge_biome(self, x: i32, z: i32, h: i32, base: i8) -> i8 {
        let neighbors = [(0, 10), (0, -10), (10, 0), (-10, 0)].map(|(dx, dz)| (x + dx, z + dz));
        match base {
            2 if h > 80 || self.noise(x, z, 120, 2) > 0.32 => 17,
            3 if neighbors
                .into_iter()
                .any(|(x, z)| self.surface(x, z).1 != 3) =>
            {
                20
            }
            // The surveyed Forest Hills were enclosed by temperate forest.
            // Leave the existing shared tree origins and density intact.
            4 if (h > 84 || self.noise(x, z, 120, 2) > 0.45)
                && neighbors.into_iter().all(|(x, z)| {
                    self.surface(x, z).1 == 4
                        && (-0.34..=super::jungle::WARM).contains(&self.noise(x, z, 360, 132))
                }) =>
            {
                18
            }
            _ => base,
        }
    }

    pub(super) fn dune_layers(self, x: i32, z: i32, grain: u64) -> (i32, i32) {
        let depth = self.noise(x, z, 28, 0x44554e45) + self.noise(x, z, 6, 0x53414e44) * 0.25;
        let sand = if depth < -0.15 {
            2
        } else if depth > 0.65 {
            4
        } else {
            3
        };
        (sand, ((grain >> 16) & 3) as i32)
    }
}

#[test]
fn desert_hills_have_varied_sand_depths_cacti_and_dead_bushes() -> anyhow::Result<()> {
    use super::BlockPos;
    let t = Terrain { seed: 12613 };
    let mut counts = std::collections::BTreeMap::new();
    let (mut cacti, mut bushes) = (0, 0);
    for cz in -33..=-30 {
        for cx in -33..=-30 {
            let c = t.column((cx, cz))?;
            for i in 0..256 {
                if c.biomes[i] != 17 {
                    continue;
                }
                let (x, z) = (cx * 16 + i as i32 % 16, cz * 16 + i as i32 / 16);
                let top = c.height_map[i] as u8;
                let read = |y| c.read(BlockPos { x, y, z }).0;
                if read(top - 1) != 12 {
                    continue;
                }
                match read(top) {
                    81 => cacti += 1,
                    32 => bushes += 1,
                    17 => panic!("unexpected desert log at {x} {z}"),
                    _ => {}
                }
                let depth = (1..).find(|d| read(top - 1 - d) != 12).unwrap();
                *counts.entry((depth, read(top - 1 - depth))).or_insert(0) += 1;
            }
        }
    }
    eprintln!("Desert Hills depths {counts:?}, cacti {cacti}, bushes {bushes}");
    assert!(cacti > 0 && bushes > 0);
    for depth in 2..=4 {
        assert!(counts[&(depth, 24)] > 0 && counts[&(depth, 1)] > 0);
    }
    Ok(())
}

#[test]
fn prior_islands_policy_keeps_desert_and_mountain_borders() -> anyhow::Result<()> {
    use super::Features;
    use crate::{
        config::{Generator, Mode},
        world::{Chunk, World},
    };
    let terrain = Terrain { seed: 12613 };
    for (cx, cz, prior, current) in [(-32, -32, 2, 17), (-32, 34, 3, 20), (32, -16, 4, 18)] {
        let dir = tempfile::tempdir()?;
        let old = (cx - 1, cz);
        let new = (cx, cz);
        let original;
        {
            let w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(terrain.seed),
            )?;
            let level = terrain.generate(
                old,
                true,
                Features {
                    canopies: 4,
                    ..Features::CURRENT
                },
            )?;
            w.save_batch([&Chunk {
                level,
                extra: Default::default(),
            }])?;
            original = w.saved_column(old)?.unwrap();
        }
        for _ in 0..2 {
            let mut w = World::open(dir.path())?;
            assert_eq!(w.terrain_features(old)?.canopies, 4);
            w.load(new)?;
            let c = &w.columns[&new];
            let baseline = terrain.generate(
                new,
                true,
                Features {
                    canopies: 4,
                    ..Features::CURRENT
                },
            )?;
            for dx in 0..16 {
                let i = 8 * 16 + dx;
                assert_eq!(baseline.biomes[i], prior);
                assert_eq!(
                    c.level.biomes[i],
                    if dx < super::CROWN_REACH as usize {
                        prior
                    } else {
                        current
                    }
                );
                if dx < super::CROWN_REACH as usize {
                    for y in 0..=145 {
                        let p = super::BlockPos {
                            x: cx * 16 + dx as i32,
                            y,
                            z: cz * 16 + 8,
                        };
                        assert_eq!(c.level.read(p), baseline.read(p));
                    }
                }
            }
            w.save_batch([c])?;
            assert_eq!(w.saved_column(old)?.as_ref(), Some(&original));
        }
    }
    Ok(())
}

#[test]
fn ridge_upgrade_keeps_the_saved_village_and_smithy_policy_independent() -> anyhow::Result<()> {
    use super::{BlockPos, Features};
    use crate::{
        config::{Generator, Mode},
        world::{Chunk, World},
    };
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
    for residents in 0..=3 {
        let dir = tempfile::tempdir()?;
        let original;
        {
            let w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(terrain.seed),
            )?;
            let mut level = terrain.generate(
                chest.column(),
                true,
                Features {
                    canopies: 4,
                    residents,
                    ..Features::CURRENT
                },
            )?;
            if residents == 0 {
                level.extra.remove("KousakaResidents");
            }
            assert_eq!(level.read(chest).0, if residents >= 2 { 54 } else { 0 });
            w.save_batch([&Chunk {
                level,
                extra: Default::default(),
            }])?;
            original = w.saved_column(chest.column())?.unwrap();
        }
        for _ in 0..2 {
            let mut w = World::open(dir.path())?;
            let old = w.terrain_features(chest.column())?;
            assert_eq!((old.canopies, old.residents), (4, residents));
            let fresh = w.terrain_features(kiln.column())?;
            assert_eq!(fresh.canopies, Features::CURRENT.canopies);
            assert_eq!(fresh.residents_at(kiln.column(), 145, 114), residents >= 1);
            assert_eq!(fresh.smithy_at(kiln.column(), 145, 114), residents >= 2);
            assert_eq!(
                fresh.specialists_at(kiln.column(), 145, 114),
                residents >= 3
            );
            w.load(kiln.column())?;
            assert_eq!(w.block(kiln), if residents >= 2 { (61, 2) } else { (0, 0) });
            w.save_batch([&w.columns[&kiln.column()]])?;
            assert_eq!(w.saved_column(chest.column())?.unwrap(), original);
        }
    }
    Ok(())
}
