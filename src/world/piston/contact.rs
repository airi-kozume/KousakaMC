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
    // Rungs obstruct movement without providing a solid placement surface.
    let (bottom, top) = if id == 65 && (2..=5).contains(&meta) {
        (0., 1.)
    } else {
        extent(id, meta)?
    };
    if top <= bottom {
        return None;
    }
    let [x, y, z] = [f64::from(p.x), f64::from(p.y), f64::from(p.z)];
    let inset = if matches!(id, 81 | 92) { 1. / 16. } else { 0. };
    let mut low = [x + inset, y + bottom, z + inset];
    let mut high = [x + 1. - inset, y + top, z + 1. - inset];
    match id {
        // The west edge retreats by 1/8 per bite until the last slice is gone.
        92 => low[0] += f64::from(meta.min(5)) / 8.,
        107 => {
            let axis = if meta & 1 == 0 { 2 } else { 0 };
            low[axis] += 3. / 8.;
            high[axis] -= 3. / 8.;
        }
        65 => {
            let axis = if meta < 4 { 2 } else { 0 };
            if meta & 1 == 0 {
                low[axis] += 7. / 8.;
            } else {
                high[axis] -= 7. / 8.;
            }
        }
        96 if meta & 4 != 0 => {
            let axis = if meta & 2 == 0 { 2 } else { 0 };
            if meta & 1 == 0 {
                low[axis] += 13. / 16.;
            } else {
                high[axis] -= 13. / 16.;
            }
        }
        _ => {}
    }
    Some((low, high))
}

// Stationary compound shapes are checked one box at a time.
fn static_boxes(
    world: &World,
    p: BlockPos,
    id: u16,
    meta: u8,
    mut intersects: impl FnMut([f64; 3], [f64; 3]) -> bool,
) -> bool {
    let Some((low, high)) = bounds(p, id, meta) else {
        return false;
    };
    if matches!(id, 29 | 33 | 34) && (meta & 7) < 6 {
        let face = meta & 7;
        let axis = [1, 1, 2, 2, 0, 0][usize::from(face)];
        let mut block = (low, high);
        if id != 34 {
            if meta & 8 != 0 {
                // The extended base leaves its front quarter clear.
                if face & 1 == 0 {
                    block.0[axis] += 0.25;
                } else {
                    block.1[axis] -= 0.25;
                }
            }
            return intersects(block.0, block.1);
        }
        // The head plate occupies a quarter of the adjacent cell.
        if face & 1 == 0 {
            block.1[axis] -= 0.75;
        } else {
            block.0[axis] += 0.75;
        }
        if intersects(block.0, block.1) {
            return true;
        }
        // Measured shaft bounds in eighths. On 1.2.5 the west-facing
        // shaft is taller and extends towards positive Z.
        let (start, end) = match face {
            0 | 1 => ([3, 0, 3], [5, 8, 5]),
            2 | 3 => ([2, 3, 0], [6, 5, 8]),
            4 => ([3, 2, 2], [5, 6, 8]),
            _ => ([0, 3, 2], [8, 5, 6]),
        };
        let corner = |v: [i32; 3]| std::array::from_fn(|i| low[i] + f64::from(v[i]) / 8.);
        return intersects(corner(start), corner(end));
    }
    if matches!(id, 85 | 113) {
        // Original corner, T and cross measurements give one rectangle.
        // Only unconnected faces are inset to the edge of the central post.
        let (mut lo, mut hi) = (low, high);
        for (axis, side) in [(0, 4), (0, 5), (2, 2), (2, 3)] {
            let connected = p.adjacent(side).is_some_and(|q| {
                let next = world.block(q).0;
                next == id
                    || next == 107
                    || (crate::world::interaction::supports_door(next)
                        && !matches!(next, 46 | 86 | 89 | 91 | 103))
            });
            if !connected {
                if side % 2 == 0 {
                    lo[axis] += 3. / 8.;
                } else {
                    hi[axis] -= 3. / 8.;
                }
            }
        }
        return intersects(lo, hi);
    }
    if matches!(id, 101 | 102) {
        let [west, east, north, south] = [4, 5, 2, 3].map(|side| {
            p.adjacent(side).is_some_and(|q| {
                let next = world.block(q).0;
                next == id
                    || matches!(next, 18 | 20)
                    || crate::world::interaction::supports_door(next)
            })
        });
        // An isolated pane has a full cross. A lone connection ends at
        // the middle of the cell, leaving its opposite half passable.
        let isolated = !(west || east || north || south);
        for (axis, near, far) in [(0, west, east), (2, north, south)] {
            if !(isolated || near || far) {
                continue;
            }
            let (mut lo, mut hi) = (low, high);
            lo[2 - axis] += 7. / 16.;
            hi[2 - axis] -= 7. / 16.;
            if !isolated {
                if !near {
                    lo[axis] += 0.5;
                }
                if !far {
                    hi[axis] -= 0.5;
                }
            }
            if intersects(lo, hi) {
                return true;
            }
        }
        return false;
    }
    if matches!(id, 64 | 71) {
        // Both halves occupy the same edge. The lower half stores facing and
        // open state, while the upper half selects the direction of rotation.
        let lower = meta & 8 == 0;
        let other = p
            .adjacent(u8::from(lower))
            .map(|q| world.block(q))
            .filter(|&(block, m)| block == id && (m ^ meta) & 8 != 0)
            .map_or(0, |(_, m)| m);
        let (base, hinge) = if lower { (meta, other) } else { (other, meta) };
        let edge = match (base & 4, hinge & 1) {
            (0, _) => base & 3,
            (_, 0) => (base + 1) & 3,
            _ => (base + 3) & 3,
        };
        let axis = if edge & 1 == 0 { 0 } else { 2 };
        let (mut lo, mut hi) = (low, high);
        if edge < 2 {
            hi[axis] -= 13. / 16.;
        } else {
            lo[axis] += 13. / 16.;
        }
        return intersects(lo, hi);
    }
    if matches!(id, 53 | 67 | 108 | 109 | 114) {
        // A continuous half slab and a half-width step. Inversion exchanges
        // their vertical halves while leaving the facing axis unchanged.
        let mut base = (low, high);
        let mut step = (low, high);
        if meta & 4 == 0 {
            base.1[1] -= 0.5;
            step.0[1] += 0.5;
        } else {
            base.0[1] += 0.5;
            step.1[1] -= 0.5;
        }
        let axis = if meta & 2 == 0 { 0 } else { 2 };
        if meta & 1 == 0 {
            step.0[axis] += 0.5;
        } else {
            step.1[axis] -= 0.5;
        }
        return intersects(base.0, base.1) || intersects(step.0, step.1);
    }
    if id == 120 && meta & 4 != 0 {
        // A filled End portal frame has a raised 6/16-square eye.
        let mut rim = high;
        rim[1] -= 3. / 16.;
        let mut eye = (low, high);
        eye.0[1] = rim[1];
        for axis in [0, 2] {
            eye.0[axis] += 5. / 16.;
            eye.1[axis] -= 5. / 16.;
        }
        return intersects(low, rim) || intersects(eye.0, eye.1);
    }
    if id == 117 {
        // The stand has a full-width base and one narrow central post.
        let mut base = high;
        base[1] = low[1] + 1. / 8.;
        let mut post = (low, high);
        for axis in [0, 2] {
            post.0[axis] += 7. / 16.;
            post.1[axis] -= 7. / 16.;
        }
        return intersects(low, base) || intersects(post.0, post.1);
    }
    if id != 118 {
        return intersects(low, high);
    }
    // The cauldron opening is unchanged across all four water levels.
    let mut base = high;
    base[1] = low[1] + 5. / 16.;
    if intersects(low, base) {
        return true;
    }
    for axis in [0, 2] {
        let mut near = high;
        near[axis] = low[axis] + 1. / 8.;
        let mut far = low;
        far[axis] = high[axis] - 1. / 8.;
        if intersects(low, near) || intersects(far, high) {
            return true;
        }
    }
    false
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
        if id != 36 && static_boxes(self, p, id, meta, &mut intersects) {
            return true;
        }
        // The upper half block of a fence or closed gate extends into the cell above.
        if let Some(below) = p.adjacent(0)
            && let (tall @ (85 | 107 | 113), facing) = self.block(below)
            && static_boxes(self, below, tall, facing, &mut intersects)
        {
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

    // Recheck only shapes measured against player movement packets.
    pub(in crate::world) fn partial_shape(id: u16) -> bool {
        matches!(
            id,
            26 | 29 | 33 | 34 | 43 | 44
                | 53
                | 54
                | 60
                | 64
                | 65
                | 67
                | 71
                | 78
                | 85
                | 88
                | 92..=94
                | 96
                | 101
                | 102
                | 107
                | 108
                | 109
                | 111
                | 113
                | 114
                | 116..=118
                | 120
        )
    }

    pub(in crate::world) fn partial_floor(&self, [x, y, z]: [f64; 3], inset: f64) -> Option<f64> {
        let radius = 0.3 - inset;
        let mut top: Option<f64> = None;
        for cx in (x - radius).floor() as i32..=(x + radius).floor() as i32 {
            for cz in (z - radius).floor() as i32..=(z + radius).floor() as i32 {
                for cy in
                    ((y.floor() as i32) - 1).max(0)..=((y + 1.8 - inset).floor() as i32).min(255)
                {
                    let p = BlockPos {
                        x: cx,
                        y: cy as u8,
                        z: cz,
                    };
                    let (id, meta) = self.block(p);
                    if !Self::partial_shape(id) {
                        continue;
                    }
                    static_boxes(self, p, id, meta, |lo, hi| {
                        if x + radius > lo[0]
                            && x - radius < hi[0]
                            && y + 1.8 - inset > lo[1]
                            && y + inset < hi[1]
                            && z + radius > lo[2]
                            && z - radius < hi[2]
                        {
                            top = Some(top.map_or(hi[1], |prev| prev.max(hi[1])));
                        }
                        false
                    });
                }
            }
        }
        top
    }

    pub(crate) fn enters_obstacle(&self, from: [f64; 3], to: [f64; 3]) -> bool {
        // The original allows 1/16 block of overlap on each face. A player
        // enclosed by a closing hinge still needs to be able to move away.
        let overlaps =
            |pos| self.partial_floor(pos, 1. / 16.).is_some() || self.overlaps_boat(pos, 1. / 16.);
        overlaps(to) && !overlaps(from)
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
