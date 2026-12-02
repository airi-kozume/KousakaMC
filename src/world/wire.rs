//! Planar redstone wire. Each wire loses one level per horizontal hop.
use super::{
    BlockPos, World,
    interaction::{Change, mount_face, supports_door, switch_active},
};
use anyhow::Result;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

type Read<'a> = dyn Fn(BlockPos) -> (u16, u8) + 'a;
fn switch_on_support(read: &Read<'_>, p: BlockPos) -> bool {
    (0..6).any(|face| {
        p.adjacent(face).is_some_and(|q| {
            let (id, m) = read(q);
            switch_active(id, m)
                && (if matches!(id, 70 | 72) {
                    Some(1)
                } else {
                    mount_face(m)
                }) == Some(face)
        })
    })
}
fn direct_power(read: &Read<'_>, p: BlockPos) -> bool {
    (0..6).filter_map(|f| p.adjacent(f)).any(|q| {
        let (id, m) = read(q);
        switch_active(id, m) || supports_door(id) && switch_on_support(read, q)
    })
}
fn wire_output(read: &Read<'_>, wire: BlockPos, face: u8) -> bool {
    if face <= 1 {
        return face == 1;
    }
    let connected = |f| {
        wire.adjacent(f)
            .is_some_and(|n| matches!(read(n).0, 55 | 69 | 70 | 72 | 77))
    };
    let ns = connected(2) || connected(3);
    let ew = connected(4) || connected(5);
    if face <= 3 { !ew } else { !ns }
}
pub(super) fn receives_signal(read: &Read<'_>, p: BlockPos) -> bool {
    direct_power(read, p)
        || (0..6).any(|face| {
            p.adjacent(face).is_some_and(|n| {
                let (id, meta) = read(n);
                (id == 55 && meta > 0 && wire_output(read, n, face))
                    || (supports_door(id)
                        && n.adjacent(1)
                            .is_some_and(|q| matches!(read(q), (55, 1..=15))))
            })
        })
}
impl World {
    pub(super) fn update_wires(&mut self, changes: &mut Vec<Change>) -> Result<()> {
        let mut seeds = HashSet::new();
        let mut columns = HashSet::new();
        for c in changes.iter() {
            let old = self.block(c.pos).0;
            let relevant = matches!(old, 55 | 69 | 70 | 72 | 77)
                || matches!(c.id, 55 | 69 | 70 | 72 | 77)
                || (0..6)
                    .filter_map(|f| c.pos.adjacent(f))
                    .any(|p| self.block(p).0 == 55);
            if !relevant {
                continue;
            }
            seeds.insert(c.pos);
            for q in (0..6).filter_map(|f| c.pos.adjacent(f)) {
                seeds.insert(q);
                seeds.extend((0..6).filter_map(|f| q.adjacent(f)));
            }
            for x in (c.pos.x - 18).div_euclid(16)..=(c.pos.x + 18).div_euclid(16) {
                for z in (c.pos.z - 18).div_euclid(16)..=(c.pos.z + 18).div_euclid(16) {
                    columns.insert((x, z));
                }
            }
        }
        if seeds.is_empty() {
            return Ok(());
        }
        for key in columns {
            self.load(key)?;
        }
        let initial: HashMap<_, _> = changes
            .iter()
            .map(|c| (c.pos, (u16::from(c.id), c.meta)))
            .collect();
        let original = |p: BlockPos| initial.get(&p).copied().unwrap_or_else(|| self.block(p));
        let mut levels = BTreeMap::new();
        let mut work: VecDeque<_> = seeds.into_iter().filter(|p| original(*p).0 == 55).collect();
        let mut queued: HashSet<_> = work.iter().copied().collect();
        while let Some(p) = work.pop_front() {
            queued.remove(&p);
            let read = |q| {
                levels
                    .get(&q)
                    .copied()
                    .map_or_else(|| original(q), |power| (55, power))
            };
            let old = read(p).1;
            let power = if direct_power(&read, p) {
                15
            } else {
                (2..6)
                    .filter_map(|f| p.adjacent(f))
                    .map(read)
                    .filter_map(|(id, m)| (id == 55).then_some(m.saturating_sub(1)))
                    .max()
                    .unwrap_or(0)
            };
            if old == power {
                continue;
            }
            levels.insert(p, power);
            for q in (2..6).filter_map(|f| p.adjacent(f)) {
                if original(q).0 == 55 && queued.insert(q) {
                    work.push_back(q);
                }
            }
        }
        for (p, m) in levels {
            if original(p).1 != m {
                changes.push(Change::new(p, 55, m));
            }
        }
        Ok(())
    }
}
