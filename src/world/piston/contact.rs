//! The reference pushes an intersecting body 9/16 of a block on each extension step.
use super::{BlockPos, Moving, World};
use crate::world::ground::motion::extent;
use anyhow::Result;

pub(crate) struct PistonContact {
    axis: usize,
    delta: f64,
    low: [f64; 3],
    high: [f64; 3],
}

fn bounds(p: BlockPos, id: u16, meta: u8) -> Option<([f64; 3], [f64; 3])> {
    let (bottom, top) = extent(id, meta)?;
    if top <= bottom {
        return None;
    }
    let [x, y, z] = [f64::from(p.x), f64::from(p.y), f64::from(p.z)];
    let inset = if id == 81 { 1. / 16. } else { 0. };
    Some((
        [x + inset, y + bottom, z + inset],
        [x + 1. - inset, y + top, z + 1. - inset],
    ))
}

impl Moving {
    fn direction(self) -> (usize, f64) {
        (
            [1, 1, 2, 2, 0, 0][usize::from(self.dir)],
            if self.dir & 1 == 1 { 1. } else { -1. },
        )
    }

    fn bounds(self, progress: f32) -> Option<([f64; 3], [f64; 3])> {
        let (mut low, mut high) = bounds(self.pos, self.block.into(), self.meta)?;
        let (axis, sign) = self.direction();
        let offset = sign
            * f64::from(if self.extending {
                progress - 1.
            } else {
                1. - progress
            });
        low[axis] += offset;
        high[axis] += offset;
        Some((low, high))
    }
}

impl World {
    /// Include the part of a moving block that still occupies its neighboring cell.
    pub(in crate::world) fn any_collision_box(
        &self,
        p: BlockPos,
        mut intersects: impl FnMut([f64; 3], [f64; 3]) -> bool,
    ) -> bool {
        let (id, meta) = self.block(p);
        if id != 36 && bounds(p, id, meta).is_some_and(|(lo, hi)| intersects(lo, hi)) {
            return true;
        }
        if self.moving_pistons.is_empty() {
            return false;
        }
        std::iter::once(Some(p))
            .chain((0..6).map(|side| p.adjacent(side)))
            .flatten()
            .any(|tile| {
                self.moving_pistons.contains(&tile)
                    && self.motion_at(tile).is_some_and(|m| {
                        m.bounds(m.progress)
                            .is_some_and(|(lo, hi)| intersects(lo, hi))
                    })
            })
    }

    pub(crate) fn piston_contacts(&self, elapsed: i32) -> Vec<PistonContact> {
        let mut contacts = Vec::new();
        // Keep both half-block samples when a late simulation tick spans the whole motion.
        for step in 1..=elapsed.min(2) {
            for &p in &self.moving_pistons {
                let Some(motion) = self.motion_at(p) else {
                    continue;
                };
                let before = motion.progress + (step - 1) as f32 * 0.5;
                if !motion.extending || before >= 1. {
                    continue;
                }
                let progress = (before + 0.5).min(1.);
                let Some((low, high)) = motion.bounds(progress) else {
                    continue;
                };
                let (axis, sign) = motion.direction();
                contacts.push(PistonContact {
                    axis,
                    delta: sign * (f64::from(progress - before) + 0.0625),
                    low,
                    high,
                });
            }
        }
        contacts
    }

    pub(crate) fn pushed_position(
        &mut self,
        contacts: &[PistonContact],
        pos: [f64; 3],
        half: [f64; 3],
        feet: bool,
    ) -> Result<[f64; 3]> {
        let mut shifted = pos;
        for c in contacts {
            let mut center = shifted;
            if feet {
                center[1] += half[1];
            }
            let overlaps =
                (0..3).all(|i| center[i] + half[i] > c.low[i] && center[i] - half[i] < c.high[i]);
            if overlaps {
                shifted[c.axis] += self.clip_entity(center, half, c.axis, c.delta)?;
            }
        }
        Ok(shifted)
    }
}
