//! Period track connections. An established two-ended rail keeps its route as a third arm is laid.
use super::{
    BlockPos, World,
    interaction::{Change, Effects},
    wire,
};
use anyhow::Result;
use std::collections::{BTreeSet, VecDeque};

type Read<'a> = dyn Fn(BlockPos) -> (u16, u8) + 'a;
const ENDS: [[u8; 2]; 10] = [
    [2, 3],
    [4, 5],
    [4, 5],
    [4, 5],
    [2, 3],
    [2, 3],
    [3, 5],
    [3, 4],
    [2, 4],
    [2, 5],
];

pub(super) fn track(id: u16) -> bool {
    matches!(id, 27 | 28 | 66)
}

pub(super) fn support(id: u16) -> bool {
    super::interaction::supports_door(id) && !matches!(id, 46 | 89)
}

fn shape(id: u16, meta: u8) -> u8 {
    if id == 66 {
        meta.min(9)
    } else {
        (meta & 7).min(5)
    }
}
pub(super) fn uphill(id: u16, meta: u8) -> Option<u8> {
    match shape(id, meta) {
        2 => Some(5),
        3 => Some(4),
        4 => Some(2),
        5 => Some(3),
        _ => None,
    }
}
pub(super) fn ends(id: u16, meta: u8) -> [u8; 2] {
    ENDS[usize::from(shape(id, meta))]
}

fn neighbor(read: &Read<'_>, p: BlockPos, face: u8) -> Option<BlockPos> {
    let side = p.adjacent(face)?;
    [Some(side), side.adjacent(1), side.adjacent(0)]
        .into_iter()
        .flatten()
        .find(|&q| track(read(q).0))
}

fn reciprocal(read: &Read<'_>, p: BlockPos, face: u8) -> Option<BlockPos> {
    let q = neighbor(read, p, face)?;
    let (id, meta) = read(q);
    (ends(id, meta).contains(&(face ^ 1)) && neighbor(read, q, face ^ 1) == Some(p)).then_some(q)
}
fn connected(read: &Read<'_>, p: BlockPos) -> u8 {
    let (id, meta) = read(p);
    ends(id, meta)
        .into_iter()
        .filter(|&f| reciprocal(read, p, f).is_some())
        .fold(0, |mask, f| mask | (1 << f))
}
fn available(read: &Read<'_>, p: BlockPos) -> u8 {
    (2..6)
        .filter(|&f| {
            neighbor(read, p, f).is_some_and(|q| {
                let linked = connected(read, q);
                linked & (1 << (f ^ 1)) != 0 || linked.count_ones() < 2
            })
        })
        .fold(0, |mask, f| mask | (1 << f))
}

fn route(read: &Read<'_>, p: BlockPos, mask: u8, powered: bool) -> u8 {
    let (id, meta) = read(p);
    let has = |f: u8| mask & (1 << f) != 0;
    let east_west = has(4) || has(5);
    let mut result = u8::from(east_west);
    if id == 66 && east_west && (has(2) || has(3)) {
        let priorities = if powered { [8, 9, 7, 6] } else { [6, 7, 9, 8] };
        for bend in priorities {
            if ENDS[bend as usize].into_iter().all(has) {
                return bend;
            }
        }
    }
    let inclines = if east_west {
        [(4, 3), (5, 2)]
    } else {
        [(3, 5), (2, 4)]
    };
    for (face, slope) in inclines {
        if has(face)
            && p.adjacent(face)
                .and_then(|q| q.adjacent(1))
                .is_some_and(|q| track(read(q).0))
        {
            result = slope;
        }
    }
    if id != 66 {
        result |= meta & 8;
    }
    result
}

fn powered_neighbors<'a>(read: &'a Read<'a>, p: BlockPos) -> impl Iterator<Item = BlockPos> + 'a {
    let (id, meta) = read(p);
    ends(id, meta)
        .into_iter()
        .filter_map(move |f| reciprocal(read, p, f))
        .filter(move |&q| read(q).0 == 27)
}

// A direct supply reaches eight more powered rails along the same track.
fn powered_line(read: &Read<'_>, start: BlockPos, mut visit: impl FnMut(BlockPos) -> bool) -> bool {
    let mut queue = VecDeque::from([(start, 0)]);
    let mut seen = BTreeSet::from([start]);
    while let Some((p, depth)) = queue.pop_front() {
        if visit(p) {
            return true;
        }
        if depth < 8 {
            for q in powered_neighbors(read, p) {
                if seen.insert(q) {
                    queue.push_back((q, depth + 1));
                }
            }
        }
    }
    false
}

impl World {
    fn rail_meta(&self, changes: &mut Vec<Change>, p: BlockPos, meta: u8) {
        let (id, old) = self.planned(changes, p);
        if old == meta {
            return;
        }
        if let Some(c) = changes.iter_mut().rev().find(|c| c.pos == p) {
            c.meta = meta;
        } else {
            changes.push(Change::new(p, id as u8, meta));
        }
    }
    fn lay_rail(&self, changes: &mut Vec<Change>, p: BlockPos) {
        let read = |q| self.planned(changes, q);
        let (id, _) = read(p);
        let meta = route(
            &read,
            p,
            available(&read, p),
            wire::receives_signal(&read, p),
        );
        self.rail_meta(changes, p, meta);
        for f in ends(id, meta) {
            let read = |q| self.planned(changes, q);
            let Some(q) = neighbor(&read, p, f) else {
                continue;
            };
            let linked = connected(&read, q);
            let incoming = 1 << (f ^ 1);
            if linked & incoming != 0 || linked.count_ones() < 2 {
                let meta = route(&read, q, linked | incoming, false);
                self.rail_meta(changes, q, meta);
            }
        }
    }
    pub(super) fn update_rails(
        &mut self,
        changes: &mut Vec<Change>,
        effects: &mut Effects<'_>,
    ) -> Result<()> {
        // A moving piston can carry a rail over a hole or remove the support underneath it.
        let mut check_support = BTreeSet::new();
        for c in changes.iter() {
            if track(c.id.into()) {
                check_support.insert(c.pos);
            }
            if !support(c.id.into()) {
                check_support.extend(
                    (1..6)
                        .filter_map(|f| c.pos.adjacent(f))
                        .filter(|&q| track(self.block(q).0)),
                );
            }
        }
        for p in check_support {
            let (id, meta) = self.planned(changes, p);
            let supported = |face| {
                p.adjacent(face)
                    .is_some_and(|q| support(self.planned(changes, q).0))
            };
            if track(id) && (!supported(0) || uphill(id, meta).is_some_and(|f| !supported(f))) {
                changes.push(Change::new(p, 0, 0));
                effects
                    .drops
                    .push((p, crate::inventory::Item::new(id as i16, 1, 0)));
            }
        }
        let mut supplies = BTreeSet::new();
        let mut junctions = BTreeSet::new();
        for i in 0..changes.len() {
            let c = changes[i];
            let old = self.block(c.pos).0;
            if track(c.id.into())
                && old != u16::from(c.id)
                && self.planned(changes, c.pos).0 == u16::from(c.id)
            {
                self.lay_rail(changes, c.pos);
            }
            let source = wire::component(c.id.into()) || wire::component(old);
            if c.id == 27 {
                supplies.insert(c.pos);
            }
            for q in (0..6)
                .filter_map(|f| c.pos.adjacent(f))
                .flat_map(|n| std::iter::once(n).chain((0..6).filter_map(move |f| n.adjacent(f))))
            {
                match self.block(q).0 {
                    27 => {
                        supplies.insert(q);
                    }
                    66 if source => {
                        junctions.insert(q);
                    }
                    _ => {}
                }
            }
        }
        for p in junctions {
            if self.planned(changes, p).0 != 66 {
                continue;
            }
            let read = |q| self.planned(changes, q);
            if (2..6).filter(|&f| neighbor(&read, p, f).is_some()).count() == 3 {
                self.lay_rail(changes, p);
            }
        }
        let mut columns = BTreeSet::new();
        for p in &supplies {
            for x in (p.x - 17).div_euclid(16)..=(p.x + 17).div_euclid(16) {
                for z in (p.z - 17).div_euclid(16)..=(p.z + 17).div_euclid(16) {
                    columns.insert((x, z));
                }
            }
        }
        for key in columns {
            if !self.columns.contains_key(&key) {
                self.load(key)?;
            }
        }
        let read = |q| self.planned(changes, q);
        let mut affected = BTreeSet::new();
        for p in supplies {
            if read(p).0 != 27 {
                continue;
            }
            powered_line(&read, p, |q| {
                affected.insert(q);
                false
            });
        }
        for p in affected {
            let read = |q| self.planned(changes, q);
            let lit = powered_line(&read, p, |q| wire::receives_signal(&read, q));
            self.rail_meta(changes, p, read(p).1 & 7 | (u8::from(lit) << 3));
        }
        Ok(())
    }
}
