//! Raised mycelium in isolated ocean basins. All columns agree on the
//! candidate, including when its shore straddles two generation cells.
use super::{BlockPos, Column, Coord, Draw, Features, SEA, Terrain, put};
use crate::world::mushrooms::giant_shape;

// 60 blocks of shelf plus the maximum brown cap overhang. A diameter
// smaller than one generation cell keeps every legacy neighbor visible.
pub(super) const REACH: i32 = 63;

#[derive(Clone, Copy)]
pub(super) struct Island {
    terrain: Terrain,
    x: i32,
    z: i32,
    peak: i32,
}

impl Terrain {
    /// Initial adult herds belong to a single generated column. Reopening,
    /// harvesting or clearing an island never reruns this population step.
    pub(in crate::world) fn populate_island(self, c: &mut Column) -> anyhow::Result<()> {
        let seed = self.hash(c.x, c.z, 0x4d4f4f);
        if !seed.is_multiple_of(10) || !c.biomes.contains(&14) {
            return Ok(());
        }
        let mut r = Draw(seed);
        let center = (4 + r.next(8), 4 + r.next(8));
        let count = 4 + r.next(5) as usize;
        let mut sites = Vec::new();
        for _ in 0..40 {
            let (dx, dz) = (center.0 + r.next(9) - 4, center.1 + r.next(9) - 4);
            let i = (dx + 16 * dz) as usize;
            let feet = BlockPos {
                x: c.x * 16 + dx,
                y: c.height_map[i] as u8,
                z: c.z * 16 + dz,
            };
            if c.biomes[i] == 14
                && c.read(feet.adjacent(0).unwrap()).0 == 110
                && c.read(feet).0 == 0
                && c.read(feet.adjacent(1).unwrap()).0 == 0
                && !sites.contains(&feet)
            {
                sites.push(feet);
                if sites.len() == count {
                    break;
                }
            }
        }
        for p in sites {
            let pos = [p.x as f64 + 0.5, p.y as f64, p.z as f64 + 0.5];
            c.entities()?
                .push(fastnbt::Value::Compound(crate::world::mob::mooshroom(pos)));
        }
        Ok(())
    }

    fn island_candidate(self, gx: i32, gz: i32) -> bool {
        self.hash(gx, gz, 0x49534c45).is_multiple_of(6)
            && self.noise(gx * 192, gz * 192, 192, 1) <= -0.78
    }

    // A new mainland feature must not change the eligibility of a saved island.
    pub(super) fn near_island_candidate(self, x: i32, z: i32, margin: i32) -> bool {
        let reach = REACH + margin;
        for gx in (x - reach).div_euclid(192)..=(x + reach).div_euclid(192) {
            for gz in (z - reach).div_euclid(192)..=(z + reach).div_euclid(192) {
                if (gx * 192 - x).abs() <= reach
                    && (gz * 192 - z).abs() <= reach
                    && self.island_candidate(gx, gz)
                {
                    return true;
                }
            }
        }
        false
    }

    pub(super) fn mushroom_island(self, key: Coord, features: Features) -> Option<Island> {
        let (ox, oz) = (key.0 * 16 + 8, key.1 * 16 + 8);
        let (gx, gz) = ((ox + 96).div_euclid(192), (oz + 96).div_euclid(192));
        let (x, z) = (gx * 192, gz * 192);
        if (x - ox).abs() > REACH + 8
            || (z - oz).abs() > REACH + 8
            || !features.island_at(key, x, z)
            || !self.island_candidate(gx, gz)
        {
            return None;
        }
        for dx in -3..=3 {
            for dz in -3..=3 {
                if dx * dx + dz * dz <= 9 && self.surface(x + 20 * dx, z + 20 * dz).0 > SEA - 5 {
                    return None;
                }
            }
        }
        for dx in [-4, 0, 4] {
            for dz in [-4, 0, 4] {
                if self
                    .villages((x / 16 + dx, z / 16 + dz))
                    .iter()
                    .any(|v| v.reserves(x, z, REACH))
                {
                    return None;
                }
            }
        }
        Some(Island {
            terrain: self,
            x,
            z,
            peak: 76 + (self.hash(gx, gz, 0x544f50) % 22) as i32,
        })
    }
}

impl Island {
    pub(super) fn surface(self, x: i32, z: i32) -> Option<(i32, i8)> {
        let distance = f64::from(x - self.x).hypot(f64::from(z - self.z));
        if distance >= 60. {
            return None;
        }
        let t = self.terrain;
        let sea = f64::from(SEA);
        let bed = t.surface(x, z).0;
        let rim = ((60. - distance) / 15.).min(1.);
        let r = (distance + rim * (t.noise(x, z, 19, 181) * 3. + t.noise(x, z, 37, 182) * 4.))
            .clamp(0., 60.);
        let height = if r < 40. {
            sea + (1. - r / 40.) * f64::from(self.peak - SEA) + t.noise(x, z, 11, 183) * 3.5
        } else {
            sea + super::smooth((r - 40.) / 20.) * f64::from(bed - SEA)
        };
        Some((
            bed.max(height.round() as i32),
            if r < 45. { 14 } else { 15 },
        ))
    }

    pub(super) fn decorate(self, c: &mut Column) {
        let t = self.terrain;
        let (ox, oz) = (c.x * 16, c.z * 16);
        // One candidate per 12-block tile with a gap between caps.
        for gx in (ox - 3).div_euclid(12)..=(ox + 18).div_euclid(12) {
            for gz in (oz - 3).div_euclid(12)..=(oz + 18).div_euclid(12) {
                let mut r = Draw(t.hash(gx, gz, 0x4749414e54));
                if r.next(100) >= 26 {
                    continue;
                }
                let (x, z) = (gx * 12 + 3 + r.next(6), gz * 12 + 3 + r.next(6));
                let Some((h, 14)) = self.surface(x, z) else {
                    continue;
                };
                if h < SEA {
                    continue;
                }
                let root = BlockPos {
                    x,
                    y: (h + 1) as u8,
                    z,
                };
                let kind = 39 + r.next(2) as u16;
                let shape = giant_shape(root, kind, root.y + 4 + r.next(3) as u8);
                if shape.iter().any(|ch| {
                    self.surface(ch.pos.x, ch.pos.z)
                        .is_some_and(|(height, _)| height >= i32::from(ch.pos.y))
                }) {
                    continue;
                }
                put(c, x, h, z, 3, 0);
                for ch in shape {
                    put(c, ch.pos.x, i32::from(ch.pos.y), ch.pos.z, ch.id, ch.meta);
                }
            }
        }
        for i in 0..256 {
            if c.biomes[i] != 14 {
                continue;
            }
            let x = ox + i as i32 % 16;
            let z = oz + i as i32 / 16;
            let roll = t.hash(x, z, 0x46554e4749) % 1000;
            if roll >= 9 {
                continue;
            }
            let p = BlockPos {
                x,
                y: c.height_map[i] as u8,
                z,
            };
            if c.read(p).0 == 0 && c.read(p.adjacent(0).unwrap()).0 == 110 {
                c.set(p, if roll < 7 { 39 } else { 40 }, 0);
            }
        }
    }
}

#[test]
fn island_survey() {
    let t = Terrain { seed: 12613 };
    let mut shore = 0;
    let mut counts = std::collections::BTreeMap::new();
    for cz in -4..4 {
        for cx in 56..64 {
            let c = t.column((cx, cz)).unwrap();
            for i in 0..256 {
                let (x, z) = (cx * 16 + i as i32 % 16, cz * 16 + i as i32 / 16);
                let y = c.height_map[i] as u8;
                let id = c.read(BlockPos { x, y, z });
                let ground = c.read(BlockPos { x, y: y - 1, z }).0;
                match c.biomes[i] {
                    14 => {
                        assert!(matches!(ground, 3 | 9 | 110));
                        if matches!(id.0, 39 | 40) {
                            assert_eq!(ground, 110);
                        }
                        if id.1 == 10 {
                            assert_eq!(ground, 3);
                            let peak = (y + 4..=y + 6)
                                .find(|&y| c.read(BlockPos { x, y, z }) == (id.0, 5))
                                .unwrap();
                            for y in y..peak {
                                assert_eq!(c.read(BlockPos { x, y, z }), id);
                            }
                        }
                        *counts.entry((ground, id.0)).or_insert(0) += 1;
                    }
                    15 => {
                        assert_eq!((i32::from(y), ground), (SEA + 1, 9));
                        shore += 1;
                    }
                    _ => {}
                }
            }
        }
    }
    eprintln!("Island surfaces {counts:?}, shore {shore}");
    assert!(shore > 3000 && counts[&(110, 0)] > 4000 && counts[&(9, 0)] > 500);
    assert!(counts[&(3, 99)] > 0 && counts[&(3, 100)] > 0);
    assert!(counts[&(110, 39)] > counts[&(110, 40)] && counts[&(110, 40)] > 0);
}

#[test]
fn whole_island_or_open_water_on_both_sides_of_upgrade_boundary() -> anyhow::Result<()> {
    use crate::{
        config::{Generator, Mode},
        world::{Chunk, World},
    };
    let terrain = Terrain { seed: 12613 };
    let north = (60, -1);
    let south = (60, 0);
    for (first, second) in [(north, south), (south, north)] {
        for version in [3, 4] {
            let dir = tempfile::tempdir()?;
            let original;
            {
                let w = World::open_generated(
                    dir.path(),
                    Some(Mode::Survival),
                    Generator::Overworld,
                    Some(terrain.seed),
                )?;
                let level = terrain.generate(
                    first,
                    true,
                    Features {
                        canopies: version,
                        ..Features::CURRENT
                    },
                )?;
                assert!(
                    level
                        .biomes
                        .iter()
                        .all(|&b| b == if version == 3 { 0 } else { 14 })
                );
                w.save_batch([&Chunk {
                    level,
                    extra: Default::default(),
                }])?;
                original = w.saved_column(first)?.unwrap();
            }
            for _ in 0..2 {
                let mut w = World::open(dir.path())?;
                assert_eq!(w.terrain_features(first)?.canopies, version);
                assert_eq!(
                    w.terrain_features(second)?.canopies,
                    Features::CURRENT.canopies
                );
                w.load(second)?;
                let c = &w.columns[&second];
                assert!(
                    c.level
                        .biomes
                        .iter()
                        .all(|&b| b == if version == 3 { 0 } else { 14 })
                );
                w.save_batch([c])?;
                assert_eq!(w.saved_column(first)?.as_ref(), Some(&original));
            }
        }
    }
    Ok(())
}

#[test]
fn island_herds_begin_on_unique_mycelium_sites_before_the_first_tick() -> anyhow::Result<()> {
    use crate::{
        config::{Generator, Mode},
        world::World,
    };
    let dir = tempfile::tempdir()?;
    let mut w = World::open_generated(
        dir.path(),
        Some(Mode::Survival),
        Generator::Overworld,
        Some(12613),
    )?;
    for cz in -3..=1 {
        for cx in 59..=63 {
            w.load((cx, cz))?;
        }
    }
    let mut sites = std::collections::BTreeSet::new();
    let mut ids = std::collections::BTreeSet::new();
    for m in w.loaded_mobs().filter(|m| m.kind == 96) {
        let [x, y, z] = m.pos.map(|v| v.floor() as i32);
        let p = BlockPos { x, y: y as u8, z };
        assert_eq!(w.block(p.adjacent(0).unwrap()).0, 110);
        assert_eq!(
            w.columns[&p.column()].level.biomes
                [(x.rem_euclid(16) + 16 * z.rem_euclid(16)) as usize],
            14
        );
        assert!(sites.insert([x, y, z]));
        assert!(ids.insert(m.id));
    }
    assert_eq!(sites.len(), 9);
    assert!(sites.contains(&[985, 68, -7]));
    Ok(())
}
