//! Directional redstone sources, solid-block conduction and wire attenuation across steps.
use super::{
    BlockPos, World,
    interaction::{Change, mount_face, supports_door, switch_active},
};
use anyhow::Result;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

type Read<'a> = dyn Fn(BlockPos) -> (u16, u8) + 'a;
fn repeater_front(meta: u8) -> u8 {
    [2, 5, 3, 4][usize::from(meta & 3)]
}

pub(super) fn component(id: u16) -> bool {
    matches!(id, 28 | 55 | 69 | 70 | 72 | 75..=77 | 93 | 94)
}

// A wire can rise over a solid side if the space above the lower wire is
// open. Looking back down that same step must find the identical connection.
fn sloped_wire(read: &Read<'_>, wire: BlockPos, face: u8) -> Option<BlockPos> {
    let side = wire.adjacent(face)?;
    let at = if supports_door(read(side).0) {
        if wire
            .adjacent(1)
            .is_none_or(|head| supports_door(read(head).0))
        {
            return None;
        }
        side.adjacent(1)?
    } else {
        side.adjacent(0)?
    };
    (read(at).0 == 55).then_some(at)
}

fn neighboring_wire(read: &Read<'_>, wire: BlockPos, face: u8) -> Option<BlockPos> {
    let side = wire.adjacent(face)?;
    if read(side).0 == 55 {
        Some(side)
    } else {
        sloped_wire(read, wire, face)
    }
}

fn wire_output(read: &Read<'_>, wire: BlockPos, face: u8) -> bool {
    if face <= 1 {
        return face == 1;
    }
    let connected = |f| {
        wire.adjacent(f).is_some_and(|n| {
            let (id, m) = read(n);
            if matches!(id, 93 | 94) {
                repeater_front(m) & !1 == f & !1
            } else {
                component(id) || sloped_wire(read, wire, f).is_some()
            }
        })
    };
    let ns = connected(2) || connected(3);
    let ew = connected(4) || connected(5);
    if face <= 3 { !ew } else { !ns }
}

// face points from the receiver to the source. Strong power also goes through
// a solid block. Dust can power a mechanism through a block, but cannot use
// that block to feed its own wire network.
fn output(read: &Read<'_>, source: BlockPos, face: u8, strong: bool, dust: bool) -> bool {
    let (id, m) = read(source);
    match id {
        55 => dust && m != 0 && wire_output(read, source, face),
        76 if strong => face == 0,
        76 => mount_face(m) != Some(face),
        94 => repeater_front(m) == face ^ 1,
        28 | 69 | 70 | 72 | 77 => {
            switch_active(id, m)
                && (!strong
                    || if matches!(id, 28 | 70 | 72) {
                        face == 1
                    } else {
                        mount_face(m) == Some(face)
                    })
        }
        _ => false,
    }
}

fn solid_power(read: &Read<'_>, p: BlockPos, dust: bool) -> bool {
    (0..6).any(|face| {
        p.adjacent(face)
            .is_some_and(|n| output(read, n, face, true, dust))
    })
}

pub(super) fn side_power(read: &Read<'_>, p: BlockPos, face: u8, dust: bool) -> bool {
    p.adjacent(face).is_some_and(|n| {
        output(read, n, face, false, dust) || supports_door(read(n).0) && solid_power(read, n, dust)
    })
}

pub(super) fn receives_signal(read: &Read<'_>, p: BlockPos) -> bool {
    (0..6).any(|face| side_power(read, p, face, true))
}

pub(super) fn device_input(read: &Read<'_>, p: BlockPos, id: u16, meta: u8) -> bool {
    if matches!(id, 75 | 76) {
        mount_face(meta).is_some_and(|f| side_power(read, p, f ^ 1, true))
    } else {
        let rear = repeater_front(meta) ^ 1;
        // Dust immediately behind a repeater supplies it even at a junction.
        side_power(read, p, rear, true)
            || p.adjacent(rear)
                .is_some_and(|n| matches!(read(n), (55, 1..=15)))
    }
}
impl World {
    pub(super) fn update_wires(&mut self, changes: &mut Vec<Change>) -> Result<()> {
        let mut seeds = HashSet::new();
        let mut columns = HashSet::new();
        for c in changes.iter() {
            let old = self.block(c.pos).0;
            let relevant = component(old)
                || component(c.id.into())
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
            let power = if (0..6).any(|face| side_power(&read, p, face, false)) {
                15
            } else {
                (2..6)
                    .filter_map(|f| neighboring_wire(&read, p, f))
                    .map(|q| read(q).1.saturating_sub(1))
                    .max()
                    .unwrap_or(0)
            };
            if old == power {
                continue;
            }
            levels.insert(p, power);
            for q in (2..6).filter_map(|f| neighboring_wire(&original, p, f)) {
                if queued.insert(q) {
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
