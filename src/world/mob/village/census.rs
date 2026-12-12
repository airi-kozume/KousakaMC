//! Count houses in an occupied, loaded village without generating terrain or
//! storing derived door records in a save. Always read current block states.
use super::{BlockPos, Mob, World, cell};

pub(super) struct Census {
    pub center: BlockPos,
    pub homes: usize,
    pub villagers: usize,
    pub golems: usize,
}

pub(super) fn close(p: BlockPos, center: BlockPos, radius: u32) -> bool {
    p.x.abs_diff(center.x) <= radius
        && p.z.abs_diff(center.z) <= radius
        && p.y.abs_diff(center.y) <= 4
}

impl World {
    fn shelter(&self, mut p: BlockPos, face: u8) -> Option<u8> {
        let mut shaded = 0;
        for _ in 0..5 {
            p = p.adjacent(face)?;
            let col = &self.columns.get(&p.column())?.level;
            shaded += u8::from(col.height_map[p.index() % 256] > i32::from(p.y));
        }
        Some(shaded)
    }

    pub(super) fn inside_face(&self, p: BlockPos) -> Option<u8> {
        let (64, meta @ 0..=7) = self.block(p) else {
            return None;
        };
        if !matches!(self.block(p.adjacent(1)?), (64, 8 | 9)) {
            return None;
        }
        // The lower half's orientation gives the normal even when swung open.
        let face = if meta & 1 == 0 { 4 } else { 2 };
        let a = self.shelter(p, face)?;
        let b = self.shelter(p, face + 1)?;
        (a != b).then_some(face + u8::from(a < b))
    }

    fn house(&self, p: BlockPos) -> bool {
        self.inside_face(p).is_some()
    }

    pub(super) fn census(&self, anchor: BlockPos, mobs: &[Mob]) -> Option<Census> {
        let nearby: Vec<_> = mobs
            .iter()
            .filter(|m| m.kind == 120 && m.health > 0)
            .filter_map(|m| cell(m.pos))
            .filter(|&p| close(p, anchor, 32))
            .collect();
        let mut sums = [0_i64; 3];
        let mut homes = 0_i64;
        // A fixed neighborhood bounds the work even for sprawling player builds.
        let (cx, cz) = anchor.column();
        for x in cx - 2..=cx + 2 {
            for z in cz - 2..=cz + 2 {
                let Some(col) = self.columns.get(&(x, z)) else {
                    continue;
                };
                for section in &col.level.sections {
                    let base = section.y as u8 * 16;
                    if anchor.y.saturating_add(4) < base
                        || anchor.y.saturating_sub(4) > base + 15
                        || !section.blocks.contains(&64)
                    {
                        continue;
                    }
                    for (i, &id) in section.blocks.iter().enumerate() {
                        if id != 64 {
                            continue;
                        }
                        let p = BlockPos {
                            x: x * 16 + (i % 16) as i32,
                            z: z * 16 + ((i / 16) % 16) as i32,
                            y: base + (i / 256) as u8,
                        };
                        if close(p, anchor, 32)
                            && nearby.iter().any(|&v| close(p, v, 16))
                            && self.house(p)
                        {
                            sums[0] += i64::from(p.x);
                            sums[1] += i64::from(p.y);
                            sums[2] += i64::from(p.z);
                            homes += 1;
                        }
                    }
                }
            }
        }
        if homes == 0 {
            return None;
        }
        let center = BlockPos {
            x: (sums[0] / homes) as i32,
            y: (sums[1] / homes) as u8,
            z: (sums[2] / homes) as i32,
        };
        let mut result = Census {
            center,
            homes: homes as usize,
            villagers: 0,
            golems: 0,
        };
        for m in mobs
            .iter()
            .filter(|m| m.health > 0 && cell(m.pos).is_some_and(|p| close(p, center, 32)))
        {
            match m.kind {
                120 => result.villagers += 1,
                99 => result.golems += 1,
                _ => {}
            }
        }
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Result;
    fn p(x: i32, y: u8, z: i32) -> BlockPos {
        BlockPos { x, y, z }
    }

    #[test]
    fn open_door_keeps_its_axis_and_unloaded_sky_is_not_a_wall() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let mut w = World::open(tmp.path())?;
        let door = p(14, 4, 8);
        w.fixture_blocks(&[
            (door, 64, 4),
            (p(14, 5, 8), 64, 9),
            (p(13, 7, 8), 1, 0),
            (p(14, 7, 9), 1, 0),
        ])?;
        w.view(1, (0, 0), 1, &Default::default())?;
        let adjacent = w.columns.remove(&(1, 0)).unwrap();
        assert!(!w.house(door));
        w.columns.insert((1, 0), adjacent);
        assert!(w.house(door));
        w.fixture_blocks(&[(p(16, 7, 8), 1, 0)])?;
        assert!(!w.house(door));
        w.fixture_blocks(&[(p(19, 7, 8), 1, 0)])?;
        assert!(w.house(door));
        w.fixture_blocks(&[(p(14, 5, 8), 0, 0)])?;
        assert!(!w.house(door));
        Ok(())
    }
}
