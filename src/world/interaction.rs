//! Plan paired and single-block changes against one authoritative world revision.
use super::{BlockPos, Coord, World, light::opacity};
use anyhow::Result;

#[derive(Clone, Copy)]
struct Change {
    pos: BlockPos,
    id: u8,
    meta: u8,
}
impl Change {
    fn new(pos: BlockPos, id: u8, meta: u8) -> Self {
        Self { pos, id, meta }
    }
}
fn door(id: u16) -> bool {
    matches!(id, 64 | 71)
}

#[derive(Default)]
pub struct Updates {
    pub changes: Vec<(Coord, Vec<u8>)>,
    pub correction: Vec<u8>,
}
impl World {
    fn correction(&self, positions: &[BlockPos]) -> Vec<u8> {
        let mut out = Vec::new();
        for &p in positions {
            if self.contains(p) {
                let (id, meta) = self.block(p);
                out.extend(p.packet(id as u8, meta));
            }
        }
        out
    }

    // Return a broadcast after a committed edit, or an authoritative correction
    // for the acting client after a failed prediction.
    pub fn interact(
        &mut self,
        p: BlockPos,
        face: Option<u8>,
        held: (u8, u8),
        yaw: f32,
        in_reach: bool,
    ) -> Result<Updates> {
        if !in_reach || !self.load(p.column())? {
            return Ok(Updates::default());
        }
        let (clicked, meta) = self.block(p);
        let mut correct = vec![p];
        let mut changes = Vec::new();
        match face {
            None if clicked != 0 => {
                changes.push(Change::new(p, 0, 0));
                if door(clicked) {
                    let top = meta & 8 != 0;
                    if let Some(other) = p.adjacent(if top { 0 } else { 1 }) {
                        let (id, m) = self.block(other);
                        if id == clicked && (m & 8 != 0) != top {
                            changes.push(Change::new(other, 0, 0));
                        }
                    }
                } else if let Some(base) = p.adjacent(1) {
                    let (id, m) = self.block(base);
                    if door(id) && m & 8 == 0 {
                        changes.push(Change::new(base, 0, 0));
                        if let Some(top) = base.adjacent(1)
                            && self.block(top).0 == id
                        {
                            changes.push(Change::new(top, 0, 0));
                        }
                    }
                }
            }
            Some(_) if door(clicked) => {
                let bottom = if meta & 8 == 0 {
                    Some(p)
                } else {
                    p.adjacent(0)
                };
                if let Some(base) = bottom
                    && let Some(top) = base.adjacent(1)
                {
                    let (id, lower) = self.block(base);
                    let (upper_id, upper) = self.block(top);
                    correct.extend([base, top]);
                    if clicked == 64
                        && id == clicked
                        && upper_id == id
                        && lower & 8 == 0
                        && upper & 8 != 0
                    {
                        changes.push(Change::new(base, 64, lower ^ 4));
                        changes.push(Change::new(top, 64, upper));
                    }
                }
            }
            Some(side) => {
                if let Some(target) = p.adjacent(side)
                    && self.load(target.column())?
                {
                    correct.push(target);
                    let (id, damage) = held;
                    if door(u16::from(id)) {
                        if let Some(top) = target.adjacent(1) {
                            correct.push(top);
                            if side == 1
                                && supports_door(clicked)
                                && self.block(target).0 == 0
                                && self.block(top).0 == 0
                            {
                                let facing = ((yaw.rem_euclid(360.) / 90. + 1.5).floor() as u8) % 4;
                                let hinge = self.hinge(target, id, facing);
                                changes.extend([
                                    Change::new(target, id, facing),
                                    Change::new(top, id, 8 | hinge),
                                ]);
                            }
                        }
                    } else if clicked != 0 && id != 0 && self.block(target).0 == 0 {
                        changes.push(Change::new(target, id, damage));
                    }
                }
            }
            _ => {}
        }
        if changes.is_empty() {
            return Ok(Updates {
                changes: vec![],
                correction: self.correction(&correct),
            });
        }
        self.commit_blocks(&changes)
    }

    fn hinge(&self, p: BlockPos, id: u8, facing: u8) -> u8 {
        let right = [3, 4, 2, 5][facing as usize];
        let side = |face| {
            let q = p.adjacent(face).unwrap();
            if !self.contains(q) {
                return (false, 0);
            }
            let side = self.block(q).0;
            let top = self.block(q.adjacent(1).unwrap()).0;
            (
                side == u16::from(id) || top == u16::from(id),
                u8::from(supports_door(side)) + u8::from(supports_door(top)),
            )
        };
        let (right_door, r) = side(right);
        let (left_door, l) = side(right ^ 1);
        u8::from((left_door && !right_door) || r > l)
    }

    fn commit_blocks(&mut self, changes: &[Change]) -> Result<Updates> {
        let key = changes[0].pos.column();
        anyhow::ensure!(
            changes.iter().all(|c| c.pos.column() == key),
            "edit spans multiple columns"
        );
        let mut next = self.columns[&key].clone();
        let mut packet = Vec::new();
        let mut changed_light = false;
        for &Change { pos, id, meta } in changes {
            changed_light |= next.level.read(pos).0 != u16::from(id);
            next.level.set(pos, id, meta);
            if id == 0 {
                next.level.remove_tile_entity(pos);
            }
            packet.extend(pos.packet(id, meta));
        }
        let grid = if changed_light {
            Some(self.light_grid(key, 2, Some(&next.level))?)
        } else {
            None
        };
        if let Some(g) = &grid {
            g.apply(&mut next.level);
            packet.extend(next.level.packet()?);
        }
        self.save(&next)?;
        self.columns.insert(key, next);
        self.lit.insert(key);
        let mut updates = vec![(key, packet)];
        if let Some(grid) = grid {
            for x in key.0 - 1..=key.0 + 1 {
                for z in key.1 - 1..=key.1 + 1 {
                    if (x, z) == key {
                        continue;
                    }
                    if let Some(neighbor) = self.columns.get_mut(&(x, z)) {
                        if grid.apply(&mut neighbor.level) {
                            updates.push(((x, z), neighbor.level.packet()?));
                        }
                        self.lit.insert((x, z));
                    }
                }
            }
        }
        self.revision += 1;
        Ok(Updates {
            changes: updates,
            correction: vec![],
        })
    }
}

fn supports_door(id: u16) -> bool {
    opacity(id) == 15 && !matches!(id, 44 | 53 | 60 | 67 | 85 | 108 | 109 | 114)
}
