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

    fn door_axis(&self, p: BlockPos) -> Option<u8> {
        let (64, meta @ 0..=7) = self.block(p) else {
            return None;
        };
        if !matches!(self.block(p.adjacent(1)?), (64, 8 | 9)) {
            return None;
        }
        // The lower half's orientation gives the normal even when swung open.
        Some(if meta & 1 == 0 { 4 } else { 2 })
    }

    pub(super) fn inside_face(&self, p: BlockPos) -> Option<u8> {
        self.shaded_side(p, self.door_axis(p)?)
    }

    fn shaded_side(&self, p: BlockPos, face: u8) -> Option<u8> {
        let a = self.shelter(p, face)?;
        let b = self.shelter(p, face + 1)?;
        (a != b).then_some(face + u8::from(a < b))
    }

    // In the single-door patrol trials either half could qualify. Check
    // the lower half first and include at most one position per doorway.
    fn known_home(
        &self,
        base: BlockPos,
        anchor: BlockPos,
        residents: &[BlockPos],
    ) -> Option<BlockPos> {
        let face = self.door_axis(base)?;
        [base, base.adjacent(1)?].into_iter().find(|&p| {
            close(p, anchor, 32)
                && residents.iter().any(|v| {
                    (-16..16).contains(&(p.x - v.x))
                        && (-16..16).contains(&(p.z - v.z))
                        && (-4..4).contains(&(i16::from(p.y) - i16::from(v.y)))
                })
                && self.shaded_side(p, face).is_some()
        })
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
                    // A qualifying top half at the bottom of a section
                    // needs the doorway base from the preceding section.
                    if anchor.y.saturating_add(4) < base
                        || anchor.y.saturating_sub(5) > base + 15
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
                        if let Some(p) = self.known_home(p, anchor, &nearby) {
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

    fn resident(pos: BlockPos) -> Mob {
        use crate::world::mob::{SPECIES, tag};
        let species = SPECIES.iter().find(|s| s.0 == 120).unwrap();
        let at = [
            f64::from(pos.x) + 0.5,
            f64::from(pos.y),
            f64::from(pos.z) + 0.5,
        ];
        Mob::from_tag(&tag(at, 1, species)).unwrap()
    }

    #[test]
    fn door_discovery_straddles_negative_columns_and_section_boundary() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let mut w = World::open(tmp.path())?;
        let base = p(-16, 15, -16);
        let top = p(-16, 16, -16);
        w.fixture_blocks(&[(base, 64, 1), (top, 64, 8), (p(-16, 18, -17), 1, 0)])?;
        for (offset, found) in [(-17, false), (-16, true), (15, true), (16, false)] {
            for at in [
                p(base.x - offset, 15, base.z),
                p(base.x, 15, base.z - offset),
            ] {
                let home = w.census(at, &[resident(at)]);
                assert_eq!(
                    home.map(|c| (c.homes, c.center)),
                    found.then_some((1, base)),
                    "{at:?}"
                );
            }
        }
        for (height, expected) in [
            (11, None),
            (12, Some(base)),
            (19, Some(base)),
            (20, Some(top)),
            (21, None),
        ] {
            let at = p(-10, height, -16);
            let home = w.census(at, &[resident(at)]);
            assert_eq!(
                home.map(|c| (c.homes, c.center)),
                expected.map(|q| (1, q)),
                "y={height}"
            );
        }
        // Balanced at y=15, asymmetric at y=16. A villager with
        // both halves in range still counts exactly one entrance.
        w.fixture_blocks(&[(p(-16, 15, -15), 1, 0)])?;
        let low = p(-10, 12, -16);
        let high = p(-10, 15, -16);
        assert!(w.census(low, &[resident(low)]).is_none());
        let home = w.census(high, &[resident(high), resident(low)]).unwrap();
        assert_eq!((home.homes, home.center), (1, top));
        w.fixture_blocks(&[(p(-16, 18, -17), 0, 0)])?;
        let above = p(-10, 20, -16);
        assert!(w.census(above, &[resident(above)]).is_none());
        Ok(())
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
        assert!(w.inside_face(door).is_none());
        w.columns.insert((1, 0), adjacent);
        assert!(w.inside_face(door).is_some());
        w.fixture_blocks(&[(p(16, 7, 8), 1, 0)])?;
        assert!(w.inside_face(door).is_none());
        w.fixture_blocks(&[(p(19, 7, 8), 1, 0)])?;
        assert!(w.inside_face(door).is_some());
        w.fixture_blocks(&[(p(14, 5, 8), 0, 0)])?;
        assert!(w.inside_face(door).is_none());
        Ok(())
    }
}
