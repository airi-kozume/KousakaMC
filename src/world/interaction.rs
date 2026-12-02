//! Plan paired and single-block changes against one authoritative world revision.
use super::{BlockPos, Container, Coord, Tags, World, light::opacity};
use anyhow::Result;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy)]
pub(super) struct Change {
    pos: BlockPos,
    id: u8,
    meta: u8,
}
impl Change {
    pub(super) fn new(pos: BlockPos, id: u8, meta: u8) -> Self {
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
    pub sign: Option<BlockPos>,
    pub container: Option<Container>,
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
        // Interactions may use neighboring blocks after their view cache entries were evicted.
        for dx in [-3, 3] {
            for dz in [-3, 3] {
                self.load(((p.x + dx).div_euclid(16), (p.z + dz).div_euclid(16)))?;
            }
        }
        let (clicked, meta) = self.block(p);
        let mut correct = vec![p];
        let mut changes = Vec::new();
        match face {
            None if clicked != 0 => {
                changes.push(Change::new(p, 0, 0));
                if clicked == 26 {
                    let other_face = [3, 4, 2, 5][usize::from(meta & 3)] ^ u8::from(meta & 8 != 0);
                    if let Some(other) = p.adjacent(other_face)
                        && self.block(other) == (26, meta ^ 8)
                    {
                        changes.push(Change::new(other, 0, 0));
                    }
                } else if door(clicked) {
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
            Some(_) if clicked == 54 => {
                return Ok(Updates {
                    container: self.chest_halves(p)?.map(Container::Chest),
                    ..Default::default()
                });
            }
            Some(_) if matches!(clicked, 61 | 62) => {
                return Ok(Updates {
                    container: Some(Container::Furnace(p)),
                    ..Default::default()
                });
            }
            Some(_) if clicked == 77 => {
                if meta & 8 == 0 {
                    changes.push(Change::new(p, 77, meta | 8));
                }
            }
            Some(_) if clicked == 69 => {
                changes.push(Change::new(p, 69, meta ^ 8));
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
                    if id == 54 && clicked != 0 && self.block(target).0 == 0 {
                        let neighbors: Vec<_> = (2..6)
                            .filter_map(|f| target.adjacent(f))
                            .filter(|&q| self.block(q).0 == 54)
                            .collect();
                        if neighbors.len() <= 1
                            && neighbors.iter().all(|q| {
                                (2..6)
                                    .filter_map(|f| q.adjacent(f))
                                    .all(|n| self.block(n).0 != 54)
                            })
                        {
                            let meta = [2, 5, 3, 4]
                                [((yaw.rem_euclid(360.) / 90. + 0.5).floor() as usize) % 4];
                            changes.push(Change::new(target, 54, meta));
                        }
                    } else if matches!(id, 70 | 72) {
                        if clicked != 0
                            && self.block(target).0 == 0
                            && target
                                .adjacent(0)
                                .is_some_and(|q| supports_door(self.block(q).0))
                        {
                            changes.push(Change::new(target, id, 0));
                        }
                    } else if id == 61 && clicked != 0 && self.block(target).0 == 0 {
                        let facing =
                            [2, 5, 3, 4][((yaw.rem_euclid(360.) / 90. + 0.5).floor() as usize) % 4];
                        changes.push(Change::new(target, 61, facing));
                    } else if matches!(id, 63 | 68) {
                        if side != 0 && supports_door(clicked) && self.block(target).0 == 0 {
                            let (id, meta) = if side == 1 {
                                (63, ((yaw.rem_euclid(360.) / 22.5 + 8.5).floor() as u8) % 16)
                            } else {
                                (68, side)
                            };
                            changes.push(Change::new(target, id, meta));
                        }
                    } else if id == 26 {
                        let facing = ((yaw.rem_euclid(360.) / 90. + 0.5).floor() as u8) % 4;
                        let head = target.adjacent([3, 4, 2, 5][usize::from(facing)]).unwrap();
                        correct.push(head);
                        if side == 1
                            && supports_door(clicked)
                            && self.contains(head)
                            && self.block(target).0 == 0
                            && self.block(head).0 == 0
                            && head
                                .adjacent(0)
                                .is_some_and(|base| supports_door(self.block(base).0))
                        {
                            changes.extend([
                                Change::new(target, 26, facing),
                                Change::new(head, 26, facing | 8),
                            ]);
                        }
                    } else if matches!(id, 50 | 69 | 75 | 76 | 77) {
                        if side != 0
                            && (id != 77 || side != 1)
                            && supports_door(clicked)
                            && self.block(target).0 == 0
                        {
                            let mut mount = [0, 5, 4, 3, 2, 1][side as usize];
                            if side == 1 && id == 69 {
                                mount += (getrandom::u32()
                                    .map_err(|_| anyhow::anyhow!("random source unavailable"))?
                                    & 1) as u8;
                            }
                            changes.push(Change::new(target, id, mount));
                        }
                    } else if door(u16::from(id)) {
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
                sign: None,
                container: None,
            });
        }
        self.update_attachments(&mut changes);
        self.update_power(&mut changes);
        self.commit_blocks(&changes, None)
    }

    fn planned(&self, changes: &[Change], p: BlockPos) -> (u16, u8) {
        changes
            .iter()
            .rev()
            .find(|c| c.pos == p)
            .map_or_else(|| self.block(p), |c| (u16::from(c.id), c.meta))
    }

    fn update_attachments(&self, changes: &mut Vec<Change>) {
        for i in 0..changes.len() {
            let c = changes[i];
            if c.id != 0 {
                continue;
            }
            for face in 0..6 {
                let Some(q) = c.pos.adjacent(face) else {
                    continue;
                };
                let (id, meta) = self.planned(changes, q);
                if matches!(id, 50 | 69 | 75 | 76 | 77) && mount_face(meta) == Some(face)
                    || matches!(id, 70 | 72) && face == 1
                {
                    changes.push(Change::new(q, 0, 0));
                } else if face == 1 && id == 26 {
                    changes.push(Change::new(q, 0, 0));
                    let direction = [3, 4, 2, 5][usize::from(meta & 3)] ^ u8::from(meta & 8 != 0);
                    if let Some(other) = q.adjacent(direction)
                        && self.planned(changes, other) == (26, meta ^ 8)
                    {
                        changes.push(Change::new(other, 0, 0));
                    }
                }
            }
        }
    }

    pub(super) fn update_power(&self, changes: &mut Vec<Change>) {
        let mut candidates = Vec::new();
        for c in changes.iter() {
            let (old, meta) = self.block(c.pos);
            if matches!(c.id, 69 | 70 | 72 | 77) || matches!(old, 69 | 70 | 72 | 77) {
                candidates.extend((0..6).filter_map(|f| c.pos.adjacent(f)));
                if let Some(mount) = if matches!(old, 70 | 72) || matches!(c.id, 70 | 72) {
                    Some(1)
                } else {
                    mount_face(if c.id == 0 { meta } else { c.meta })
                } && let Some(support) = c.pos.adjacent(mount ^ 1)
                {
                    candidates.extend((0..6).filter_map(|f| support.adjacent(f)));
                }
            } else if door(u16::from(c.id)) && old == 0 && c.meta & 8 == 0 {
                candidates.push(c.pos);
            }
        }
        for p in candidates {
            let (id, meta) = self.planned(changes, p);
            if !door(id) {
                continue;
            }
            let base = if meta & 8 == 0 {
                p
            } else if let Some(b) = p.adjacent(0) {
                b
            } else {
                continue;
            };
            let Some(top) = base.adjacent(1) else {
                continue;
            };
            let power = [base, top].into_iter().any(|q| {
                (0..6).filter_map(|f| q.adjacent(f)).any(|n| {
                    let (id, m) = self.planned(changes, n);
                    if switch_active(id, m) {
                        return true;
                    }
                    supports_door(id)
                        && (0..6).any(|f| {
                            n.adjacent(f).is_some_and(|source| {
                                let (id, m) = self.planned(changes, source);
                                switch_active(id, m)
                                    && (if matches!(id, 70 | 72) {
                                        Some(1)
                                    } else {
                                        mount_face(m)
                                    }) == Some(f)
                            })
                        })
                })
            });
            let (id, m) = self.planned(changes, base);
            if (m & 4 != 0) != power {
                changes.push(Change::new(base, id as u8, m ^ 4));
            }
        }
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

    pub(super) fn change_furnace(
        &mut self,
        p: BlockPos,
        id: u8,
        meta: u8,
        tag: Tags,
    ) -> Result<Updates> {
        self.commit_blocks(&[Change::new(p, id, meta)], Some((p, tag)))
    }
    pub(super) fn commit_blocks(
        &mut self,
        changes: &[Change],
        tile: Option<(BlockPos, Tags)>,
    ) -> Result<Updates> {
        let mut staged = BTreeMap::new();
        let mut packets = BTreeMap::<Coord, Vec<u8>>::new();
        let mut lighting = BTreeSet::new();
        let mut drops = Vec::new();
        for &Change { pos, id, meta } in changes {
            let key = pos.column();
            let next = staged
                .entry(key)
                .or_insert_with(|| self.columns[&key].clone());
            if next.level.read(pos).0 != u16::from(id) {
                lighting.insert(key);
            }
            let old_id = next.level.read(pos).0;
            if id == 0
                && matches!(old_id, 54 | 61 | 62)
                && let Some(tag) = next.level.tile(pos)
            {
                let stacks = super::chest::contents(tag, if old_id == 54 { 27 } else { 3 })?;
                let location = [
                    f64::from(pos.x) + 0.5,
                    f64::from(pos.y) + 0.25,
                    f64::from(pos.z) + 0.5,
                ];
                for item in stacks.into_iter().flatten() {
                    let index = next.level.append_drop(location, &item, 10)?;
                    drops.push((key, index, location, item));
                }
            }
            next.level.set(pos, id, meta);
            if matches!(old_id, 70 | 72 | 77) || matches!(id, 70 | 72 | 77) {
                next.level
                    .set_switch_tick(pos, switch_active(u16::from(id), meta).then_some((id, 20)));
            }
            if id == 54 {
                next.level.new_container(pos, "Chest");
            } else if matches!(id, 61 | 62) && next.level.tile(pos).is_none() {
                next.level.new_container(pos, "Furnace");
            }
            if matches!(id, 63 | 68) {
                next.level.remove_tile_entity(pos);
                next.level.add_sign(pos);
            }
            if id == 0 {
                next.level.remove_tile_entity(pos);
            }
            packets.entry(key).or_default().extend(pos.packet(id, meta));
        }
        if let Some((p, tag)) = tile {
            staged.get_mut(&p.column()).unwrap().level.put_tile(p, tag);
        }
        // Compute each affected column against the complete proposed geometry.
        // Include neighbor-only light changes in the same durable storage transaction.
        let mut refreshed = BTreeSet::new();
        for &key in &lighting {
            let grid = self.light_grid(key, 2, &staged)?;
            for x in key.0 - 1..=key.0 + 1 {
                for z in key.1 - 1..=key.1 + 1 {
                    let k = (x, z);
                    if !refreshed.insert(k) {
                        continue;
                    }
                    if let Some(mut chunk) =
                        staged.get(&k).or_else(|| self.columns.get(&k)).cloned()
                    {
                        let changed = grid.apply(&mut chunk.level);
                        if changed || lighting.contains(&k) {
                            packets.entry(k).or_default().extend(chunk.level.packet()?);
                            staged.insert(k, chunk);
                        }
                    }
                }
            }
        }
        self.save_batch(staged.values())?;
        self.columns.extend(staged);
        for (key, index, pos, item) in drops {
            self.register_drop(key, index, pos, item, 10);
        }
        self.lit.extend(refreshed);
        self.revision += 1;
        Ok(Updates {
            changes: packets.into_iter().collect(),
            correction: vec![],
            container: None,
            sign: changes
                .iter()
                .find(|c| matches!(c.id, 63 | 68))
                .map(|c| c.pos),
        })
    }
}

fn switch_active(id: u16, meta: u8) -> bool {
    matches!(id, 69 | 77) && meta & 8 != 0 || matches!(id, 70 | 72) && meta & 1 != 0
}

fn supports_door(id: u16) -> bool {
    opacity(id) == 15 && !matches!(id, 44 | 53 | 60 | 67 | 85 | 108 | 109 | 114)
}

fn mount_face(meta: u8) -> Option<u8> {
    match meta & 7 {
        1 => Some(5),
        2 => Some(4),
        3 => Some(3),
        4 => Some(2),
        5 | 6 => Some(1),
        _ => None,
    }
}
