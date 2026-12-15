//! A finished crossing can leave two adults standing on one another.
//! Limit separation to the sheltered side of an intact wooden entrance.
use super::{Mob, World, cell};

const GAP: f64 = 20. / 32.;

impl World {
    pub(in crate::world::mob) fn make_room_inside(
        &self,
        m: &Mob,
        mobs: &[Mob],
        day: i64,
        ticks: u32,
    ) -> Option<[f64; 3]> {
        if !self.shelter_night(day) || m.age < 0 || self.carries_mob(m.id) {
            return None;
        }
        let here = cell(m.pos)?;
        let covered = |p: super::BlockPos| {
            self.columns
                .get(&p.column())
                .is_some_and(|col| col.level.height_map[p.index() % 256] > i32::from(p.y))
        };
        if !covered(here) {
            return None;
        }
        let other = mobs.iter().find(|n| {
            n.kind == 120
                && n.id != m.id
                && n.health > 0
                && n.age >= 0
                && n.pos[1] == m.pos[1]
                && (n.pos[0] - m.pos[0]).abs() < GAP
                && (n.pos[2] - m.pos[2]).abs() < GAP
                && !self.village_passages.contains_key(&n.id)
                && !self.carries_mob(n.id)
        })?;
        let there = cell(other.pos)?;
        if !covered(there)
            || matches!(self.block(here).0, 64 | 71)
            || matches!(self.block(there).0, 64 | 71)
            || ![here, there].iter().any(|p| {
                (2..=5).any(|side| {
                    p.adjacent(side)
                        .is_some_and(|door| self.inside_face(door) == Some(side ^ 1))
                })
            })
        {
            return None;
        }
        // Prefer the smaller correction. Equal positions get opposite
        // directions even when the entity list is reordered.
        let delta = |axis: usize| m.pos[axis] - other.pos[axis];
        let first = if delta(0).abs() >= delta(2).abs() {
            0
        } else {
            2
        };
        for axis in [first, 2 - first] {
            let d = delta(axis);
            let sign = if d == 0. {
                if m.id < other.id { -1. } else { 1. }
            } else {
                d.signum()
            };
            let mut to = m.pos;
            to[axis] += sign * (GAP - d.abs()).min(0.05 * f64::from(ticks.min(2)));
            let feet = cell(to)?;
            if covered(feet)
                && !matches!(self.block(feet).0, 64 | 71)
                && self.can_stand(m, to[0], to[1], to[2])
            {
                return Some(to);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{
        BlockPos,
        mob::{SPECIES, tag},
    };
    use anyhow::Result;

    #[test]
    fn crowded_residents_respect_walls_and_door_panel() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut w = World::open(dir.path())?;
        let p = |x, y, z| BlockPos { x, y, z };
        let mut blocks = vec![(p(6, 4, 6), 64, 1), (p(6, 5, 6), 64, 8), (p(6, 7, 5), 1, 0)];
        for (x, z) in [(5, 5), (7, 5), (6, 4)] {
            for y in [4, 5] {
                blocks.push((p(x, y, z), 1, 0));
            }
        }
        w.fixture_blocks(&blocks)?;
        let species = SPECIES.iter().find(|s| s.0 == 120).unwrap();
        let resident = |id| Mob::from_tag(&tag([6.5, 4., 5.5], id, species)).unwrap();
        let mut pair = [resident(1), resident(2)];
        assert!(w.make_room_inside(&pair[0], &pair, 6000, 1).is_none());
        for _ in 0..20 {
            let steps = pair
                .each_ref()
                .map(|m| w.make_room_inside(m, &pair, 15000, 1));
            for (m, step) in pair.iter_mut().zip(steps) {
                if let Some(pos) = step {
                    assert_eq!(cell(pos), Some(p(6, 4, 5)));
                    assert!(w.can_stand(m, pos[0], pos[1], pos[2]));
                    m.pos = pos;
                }
            }
        }
        assert!(pair[0].pos[0] < 6.5 && pair[1].pos[0] > 6.5);
        assert_eq!(w.block(p(6, 4, 6)), (64, 1));
        Ok(())
    }
}
