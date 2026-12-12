//! Raised and submerged sand along the existing ocean boundary.
use super::{SEA, Terrain};
impl Terrain {
    pub(super) fn sandy_shore(self, x: i32, z: i32, height: i32) -> bool {
        let mut inland = height >= SEA;
        let mut ocean = height < SEA - 3;
        for (dx, dz) in [
            (0, 12),
            (0, -12),
            (12, 0),
            (-12, 0),
            (8, 8),
            (-8, 8),
            (8, -8),
            (-8, -8),
        ] {
            let y = self.surface(x + dx, z + dz).0;
            inland |= y >= SEA;
            ocean |= y < SEA - 3;
            if inland && ocean {
                return true;
            }
        }
        false
    }
}

#[test]
fn beach_stays_back_from_an_inhabited_v5_coast() -> anyhow::Result<()> {
    use super::{BlockPos, Features};
    use crate::{
        config::{Generator, Mode},
        world::{Chunk, World},
    };
    let dir = tempfile::tempdir()?;
    let terrain = Terrain { seed: 12613 };
    let old = (7, -3);
    let fresh = (8, -3);
    let prior = Features {
        canopies: 5,
        ..Features::CURRENT
    };
    let edit = BlockPos {
        x: 127,
        y: 72,
        z: -40,
    };
    let before;
    {
        let w = World::open_generated(
            dir.path(),
            Some(Mode::Survival),
            Generator::Overworld,
            Some(terrain.seed),
        )?;
        let mut level = terrain.generate(old, true, prior)?;
        level.set(edit, 5, 2);
        w.save_batch([&Chunk {
            level,
            extra: Default::default(),
        }])?;
        before = w.saved_column(old)?.unwrap();
    }
    let baseline = terrain.generate(fresh, true, prior)?;
    for _ in 0..2 {
        let mut w = World::open(dir.path())?;
        assert_eq!(w.terrain_features(old)?.canopies, 5);
        w.load(old)?;
        assert_eq!(w.block(edit), (5, 2));
        w.load(fresh)?;
        let c = &w.columns[&fresh];
        for dx in 0..16 {
            let i = 128 + dx;
            if dx < super::CROWN_REACH as usize {
                assert_ne!(baseline.biomes[i], 16);
                assert_eq!(c.level.biomes[i], baseline.biomes[i]);
                for y in 0..96 {
                    let p = BlockPos {
                        x: 128 + dx as i32,
                        y,
                        z: -40,
                    };
                    assert_eq!(c.level.read(p), baseline.read(p));
                }
            } else {
                assert_eq!(c.level.biomes[i], 16);
            }
        }
        w.save_batch([c])?;
        assert_eq!(w.saved_column(old)?.as_ref(), Some(&before));
    }
    Ok(())
}

#[test]
fn beach_survey_counts_dry_sand_and_shelves_below_sea_level() -> anyhow::Result<()> {
    let t = Terrain { seed: 12613 };
    let (mut dry, mut wet, mut cane) = (0, 0, 0);
    for cz in 6..10 {
        for cx in 3..7 {
            let c = t.column((cx, cz))?;
            for i in 0..256 {
                if c.biomes[i] != 16 {
                    continue;
                }
                let x = cx * 16 + i as i32 % 16;
                let z = cz * 16 + i as i32 / 16;
                let read = |y| c.read(super::BlockPos { x, y, z }).0;
                let y = c.height_map[i] as u8 - 1;
                if read(y) == 9 {
                    assert_eq!(y as i32, SEA);
                    let floor = (1..y).rev().find(|&i| read(i) != 9).unwrap();
                    if matches!(read(floor), 12 | 82) {
                        wet += 1;
                    }
                } else if read(y) == 12 {
                    dry += 1;
                    assert_ne!(read(y + 1), 17);
                    if read(y + 1) == 83 {
                        cane += 1;
                    }
                }
            }
        }
    }
    eprintln!("Beach surface sand {dry}, submerged sand or clay {wet}, cane {cane}");
    assert!(dry > 100 && wet > 100);
    Ok(())
}
