//! Continuous channel contours with variable floors and banks. Terrain and
//! plants sample the same grade, including across a column boundary.
use super::{Coord, Features, SEA, Terrain, smooth, structures::Village};
impl Terrain {
    pub(super) fn land_surface(
        self,
        key: Coord,
        features: Features,
        x: i32,
        z: i32,
        villages: &[Village],
    ) -> (i32, i8) {
        let base = self.surface(x, z);
        let biome = self.land_biome(key, features, (x, z), base, villages);
        let h = base.0;
        // Deep sea normally lies below the limit for snowy shore cover.
        // The coldest ocean pockets also freeze across the full basin.
        if base.1 == 0
            && self.noise(x, z, 360, 132) < -0.63
            && features.river_weight(key, x, z) >= 0.5
            && features.winter_at(key, x, z)
            && !villages.iter().any(|v| v.distance(x, z) <= 32)
        {
            return (h, 10);
        }
        if features.canopies < 7 || !(SEA - 5..85).contains(&h) {
            return (h, biome);
        }
        let contour = self.noise(x, z, 215, 0x5249564552)
            + 0.22 * self.noise(x, z, 55, 0x42454e44)
            + 0.05 * self.noise(x, z, 19, 0x4355525645);
        let band = (contour - 0.25).abs();
        if band >= 0.09 {
            return (h, biome);
        }
        // Ease back into existing bathymetry at the ocean margin. Cutting
        // every contour to the same depth also erodes adjacent beaches.
        let low = [(16, 0), (-16, 0), (0, 16), (0, -16)]
            .into_iter()
            .map(|(dx, dz)| self.surface(x + dx, z + dz).0)
            .fold(h, i32::min);
        let inland = smooth((f64::from(low - (SEA - 4)) / 6.).clamp(0., 1.));
        let mut weight = inland * features.river_weight(key, x, z);
        for v in villages {
            weight = weight.min(smooth(((v.distance(x, z) - 21) as f64 / 11.).clamp(0., 1.)));
        }
        if weight == 0. {
            return (h, biome);
        }
        let bank = smooth(((0.09 - band) / 0.065).clamp(0., 1.));
        let high = smooth(((85 - h) as f64 / 13.).clamp(0., 1.));
        let floor = f64::from(SEA - 7) + self.noise(x, z, 21, 0x424544) * 2.3;
        let depth = (f64::from(h) - floor).clamp(0., 18.) * weight * bank * high;
        let y = h - depth.round() as i32;
        if y <= SEA + 1 && weight * bank > 0.2 {
            return (
                y,
                if matches!(biome, 5 | 12 | 13 | 19) {
                    11
                } else {
                    7
                },
            );
        }
        (y, biome)
    }
}

#[test]
fn river_bank_at_a_v6_save_and_a_new_crossing_in_either_order() -> anyhow::Result<()> {
    use super::BlockPos;
    use crate::{
        config::{Generator, Mode},
        world::{Chunk, World},
    };
    let terrain = Terrain { seed: 12613 };
    let west = (-25, 8);
    let east = (-24, 8);
    let west_ice = BlockPos {
        x: -385,
        y: 62,
        z: 128,
    };
    let east_ice = BlockPos {
        x: -384,
        ..west_ice
    };
    for (first, second) in [(west, east), (east, west)] {
        for version in [6, 7] {
            let dir = tempfile::tempdir()?;
            let old = Features {
                canopies: version,
                ..Features::CURRENT
            };
            let before;
            {
                let w = World::open_generated(
                    dir.path(),
                    Some(Mode::Survival),
                    Generator::Overworld,
                    Some(terrain.seed),
                )?;
                let level = terrain.generate(first, true, old)?;
                w.save_batch([&Chunk {
                    level,
                    extra: Default::default(),
                }])?;
                before = w.saved_column(first)?.unwrap();
            }
            let expected = terrain.generate(second, true, old)?;
            let anchor = if second == east { east_ice } else { west_ice };
            assert_eq!(expected.read(anchor).0 == 79, version == 7);
            for _ in 0..2 {
                let mut w = World::open(dir.path())?;
                w.load(second)?;
                let c = &w.columns[&second];
                for dx in 0..8 {
                    let x = if second == east {
                        anchor.x + dx
                    } else {
                        anchor.x - dx
                    };
                    assert_eq!(
                        c.level.biomes[x.rem_euclid(16) as usize],
                        expected.biomes[x.rem_euclid(16) as usize]
                    );
                    for y in 0..=100 {
                        let p = BlockPos { x, y, z: anchor.z };
                        assert_eq!(
                            c.level.read(p),
                            expected.read(p),
                            "site {p:?}, first {first:?}, version {version}"
                        );
                    }
                }
                w.save_batch([c])?;
                assert_eq!(w.saved_column(first)?.as_ref(), Some(&before));
            }
        }
    }
    Ok(())
}

#[test]
fn old_ocean_remains_open_at_an_ice_basin_frontier() -> anyhow::Result<()> {
    use super::{BlockPos, Features};
    use crate::{
        config::{Generator, Mode},
        world::{Chunk, World},
    };
    let terrain = Terrain { seed: 12613 };
    let old = (-41, -16);
    let new = (-40, -16);
    let dir = tempfile::tempdir()?;
    let prior = Features {
        canopies: 6,
        ..Features::CURRENT
    };
    let before;
    {
        let w = World::open_generated(
            dir.path(),
            Some(Mode::Survival),
            Generator::Overworld,
            Some(terrain.seed),
        )?;
        let level = terrain.generate(old, true, prior)?;
        let p = BlockPos {
            x: -641,
            y: 62,
            z: -248,
        };
        assert_eq!(level.read(p).0, 9);
        w.save_batch([&Chunk {
            level,
            extra: Default::default(),
        }])?;
        before = w.saved_column(old)?.unwrap();
    }
    let p = BlockPos {
        x: -640,
        y: 62,
        z: -248,
    };
    assert_eq!(terrain.column(new)?.read(p).0, 79);
    for _ in 0..2 {
        let mut w = World::open(dir.path())?;
        w.load(new)?;
        let c = &w.columns[&new];
        assert_eq!(c.level.read(p).0, 9);
        assert_eq!(c.level.biomes[128], 0);
        w.save_batch([c])?;
        assert_eq!(w.saved_column(old)?.unwrap(), before);
    }
    Ok(())
}
