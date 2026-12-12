//! Bucket ray hits, finite-depth Overworld currents and native Anvil liquid timers.
use super::{
    BlockPos, Chunk, Coord, World,
    interaction::{Change, Effects, Updates},
    switch::tick_entry,
};
use crate::{
    inventory::{Item, PlayerState},
    play::Pose,
};
use anyhow::Result;
use fastnbt::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn family(id: u16) -> Option<u8> {
    match id {
        8 | 9 => Some(8),
        10 | 11 => Some(10),
        _ => None,
    }
}
fn delay(base: u8) -> i32 {
    if base == 8 { 5 } else { 30 }
}
fn replaceable(id: u16) -> bool {
    matches!(
        id,
        0 | 6 | 27 | 28 | 31 | 32 | 37
            ..=40 | 50 | 51 | 55 | 59 | 66 | 75 | 76 | 78 | 104 | 105 | 115
    )
}
// The measured side materials match sign supports, including glass,
// leaves, fences and slabs. Ice supports a sign but leaves the flow open.
fn waterfall_wall(id: u16) -> bool {
    id != 79 && super::sign::support(id)
}

fn sides(p: BlockPos) -> impl Iterator<Item = BlockPos> {
    (2..6).filter_map(move |f| p.adjacent(f))
}

impl World {
    // Individual cells contribute their flow directions. The net impulse
    // keeps the magnitude measured for straight and diagonal channels.
    pub(super) fn channel_current(&self, [cx, height, cz]: [f64; 3], half: f64) -> [f64; 3] {
        let Ok(y) = u8::try_from(height.floor() as i32) else {
            return [0.; 3];
        };
        let mut sum = [0.; 3];
        for x in (cx - half).floor() as i32..=(cx + half).floor() as i32 {
            for z in (cz - half).floor() as i32..=(cz + half).floor() as i32 {
                let p = BlockPos { x, y, z };
                let (8 | 9, meta) = self.block(p) else {
                    continue;
                };
                let depth = |m: u8| if m >= 8 { 0. } else { f64::from(m) };
                let mut slope = [0.; 2];
                let mut down = false;
                for q in sides(p) {
                    let (id, other) = self.block(q);
                    if meta >= 8 {
                        down |= waterfall_wall(id)
                            || q.adjacent(1)
                                .is_some_and(|above| waterfall_wall(self.block(above).0));
                    }
                    let neighbor = if matches!(id, 8 | 9) {
                        depth(other)
                    } else if replaceable(id)
                        && let Some(below) = q.adjacent(0)
                        && let (8 | 9, lower) = self.block(below)
                    {
                        8. + depth(lower)
                    } else {
                        continue;
                    };
                    let delta = neighbor - depth(meta);
                    slope[0] += delta * f64::from(q.x - x);
                    slope[1] += delta * f64::from(q.z - z);
                }
                let length = slope[0].hypot(slope[1]);
                if length == 0. {
                    sum[1] -= if down { 1. } else { 0. };
                } else {
                    // A falling stream deflected sideways produced a
                    // six-to-one vertical to horizontal impulse.
                    let scale = if down { 37_f64.sqrt() } else { 1. };
                    sum[0] += slope[0] / (length * scale);
                    sum[2] += slope[1] / (length * scale);
                    if down {
                        sum[1] -= 6. / scale;
                    }
                }
            }
        }
        let length = sum[0].hypot(sum[2]).hypot(sum[1]);
        if length < 1e-9 {
            [0.; 3]
        } else {
            sum.map(|v| v * 0.014 / length)
        }
    }

    pub(super) fn item_ray(&mut self, pose: &Pose, scoop: bool) -> Result<Option<(BlockPos, u8)>> {
        let [yaw, pitch] = pose.look.map(|v| f64::from(v).to_radians());
        let dir = [
            -yaw.sin() * pitch.cos(),
            -pitch.sin(),
            yaw.cos() * pitch.cos(),
        ];
        let [x, y, z] = pose.pos;
        let origin = [x, y + f64::from(1.62_f32), z];
        let mut cell = origin.map(|v| v.floor() as i32);
        let step = dir.map(|v| if v < 0. { -1 } else { 1 });
        let delta = dir.map(|v| {
            if v.abs() < 1e-12 {
                f64::INFINITY
            } else {
                1. / v.abs()
            }
        });
        let mut edge: [f64; 3] = std::array::from_fn(|i| {
            if delta[i].is_infinite() {
                return f64::INFINITY;
            }
            let boundary = cell[i] + i32::from(step[i] > 0);
            (f64::from(boundary) - origin[i]) / dir[i]
        });
        loop {
            let axis = (0..3).min_by(|&a, &b| edge[a].total_cmp(&edge[b])).unwrap();
            if edge[axis] > 5. {
                return Ok(None);
            }
            cell[axis] += step[axis];
            edge[axis] += delta[axis];
            let [x, y, z] = cell;
            let Ok(y) = y.try_into() else { continue };
            let p = BlockPos { x, y, z };
            if !self.contains(p) && !self.load(p.column())? {
                return Ok(None);
            }
            let (id, meta) = self.block(p);
            if family(id).is_some() {
                if !scoop || meta != 0 {
                    continue;
                }
            } else if id == 0 || id == 51 {
                continue;
            }
            let face = if step[axis] > 0 {
                [4, 0, 2][axis]
            } else {
                [5, 1, 3][axis]
            };
            return Ok(Some((p, face)));
        }
    }

    pub(crate) fn use_bucket(
        &mut self,
        pose: &Pose,
        name: &str,
        inv: &mut PlayerState,
        slot: usize,
    ) -> Result<Updates> {
        let Some(item) = inv.slots[slot].as_ref() else {
            return Ok(Updates::default());
        };
        let bucket = item.id;
        let Some((hit, face)) = self.item_ray(pose, bucket == 325)? else {
            return Ok(Updates::default());
        };
        let (change, replacement) = if bucket == 325 {
            let (id, m) = self.block(hit);
            let Some(base) = family(id).filter(|_| m == 0) else {
                return Ok(Updates::default());
            };
            (Change::new(hit, 0, 0), if base == 8 { 326 } else { 327 })
        } else {
            let Some(p) = hit.adjacent(face) else {
                return Ok(Updates::default());
            };
            if !self.load(p.column())? {
                return Ok(Updates::default());
            }
            let id = self.block(p).0;
            if !replaceable(id) && family(id).is_none() {
                return Ok(Updates::default());
            }
            (Change::new(p, if bucket == 326 { 8 } else { 10 }, 0), 325)
        };
        let evaporates = bucket == 326 && self.dimension == super::Dimension::Nether;
        let mut effects = Effects::default();
        if !self.creative {
            inv.slots[slot] = Some(Item::new(replacement, 1, 0));
            if evaporates {
                self.save_player(name, pose, inv)?;
            } else {
                effects.player = Some((name, Self::player_bytes(pose, inv)?));
            }
        }
        if evaporates {
            return Ok(Updates::default());
        }
        self.commit_blocks(&[change], effects)
    }

    pub(super) fn schedule_flow(
        &self,
        wake: BTreeSet<BlockPos>,
        staged: &mut BTreeMap<Coord, Chunk>,
        packets: &mut BTreeMap<Coord, Vec<u8>>,
    ) {
        for p in wake {
            let key = p.column();
            let Some(chunk) = staged.get(&key).or_else(|| self.columns.get(&key)) else {
                continue;
            };
            let (id, m) = chunk.level.read(p);
            let Some(base) = family(id) else { continue };
            if matches!(chunk.level.extra.get("TileTicks"), Some(Value::List(t)) if t.iter().filter_map(tick_entry).any(|(q,i,_)| q == p && i == base))
            {
                continue;
            }
            let col = &mut staged
                .entry(key)
                .or_insert_with(|| self.columns[&key].clone())
                .level;
            col.set_tick(p, Some((base, delay(base))), |i| matches!(i, 8..=11));
            if id != u16::from(base) {
                col.set(p, base, m);
                packets.entry(key).or_default().extend(p.packet(base, m));
            }
        }
    }
}

// Both active fluids and newly generated cave springs use this read-only
// view. Exploring terrain for light must not arm a wave of liquid timers.
pub(super) trait FlowSpace {
    fn contains(&self, p: BlockPos) -> bool;
    fn block(&self, p: BlockPos) -> (u16, u8);
    fn nether(&self) -> bool;

    fn open_to_flow(&self, p: BlockPos, base: u8) -> bool {
        if !self.contains(p) {
            return false;
        }
        let (id, m) = self.block(p);
        replaceable(id) || (family(id) == Some(base) && m != 0)
    }

    // When a ledge is nearby, spread first in the directions with the nearest descent.
    fn drop_distance(&self, p: BlockPos, from: BlockPos, base: u8, steps: u8) -> u8 {
        if p.adjacent(0).is_some_and(|q| self.open_to_flow(q, base)) {
            return steps;
        }
        if steps == 4 {
            return 5;
        }
        sides(p)
            .filter(|&q| q != from && self.open_to_flow(q, base))
            .map(|q| self.drop_distance(q, p, base, steps + 1))
            .min()
            .unwrap_or(5)
    }

    fn plan_flow(&self, p: BlockPos, base: u8, meta: u8, plan: &mut BTreeMap<BlockPos, (u8, u8)>) {
        self.flow_step(p, base, meta, plan, false);
    }

    fn flow_step(
        &self,
        p: BlockPos,
        base: u8,
        meta: u8,
        plan: &mut BTreeMap<BlockPos, (u8, u8)>,
        hold: bool,
    ) {
        // A lava fall may have solidified this water cell earlier in this same batch.
        if plan.get(&p) == Some(&(1, 0)) {
            return;
        }
        let level = |q| {
            let (id, m) = self.block(q);
            (family(id) == Some(base)).then_some(m)
        };
        let below = p.adjacent(0);
        let stride = if base == 8 || self.nether() { 1 } else { 2 };
        if base == 10
            && (1..6)
                .filter_map(|f| p.adjacent(f))
                .any(|q| family(self.block(q).0) == Some(8))
            && meta <= 4
        {
            plan.insert(p, (if meta == 0 { 49 } else { 4 }, 0));
            return;
        }
        let new_meta = if meta == 0 {
            Some(0)
        } else {
            let neighbors: Vec<_> = sides(p).filter_map(level).collect();
            if base == 8
                && neighbors.iter().filter(|&&m| m == 0).count() >= 2
                && below.is_some_and(|q| {
                    level(q) == Some(0)
                        || (!replaceable(self.block(q).0) && family(self.block(q).0).is_none())
                })
            {
                Some(0)
            } else if let Some(m) = p.adjacent(1).and_then(level) {
                Some(8 | (m & 7))
            } else {
                neighbors
                    .into_iter()
                    .map(|m| if m >= 8 { 0 } else { m })
                    .min()
                    .map(|m| m + stride)
                    .filter(|&m| m < 8)
            }
        };
        let Some(m) = new_meta else {
            plan.insert(p, (0, 0));
            return;
        };
        // Original disconnected lava lanes often keep a flowing head
        // with no scheduled tick. Only a shallower horizontal stream can
        // stall here. A cell without a contributor still disappears.
        if hold && base == 10 && meta < m && m < 8 {
            return;
        }
        plan.insert(p, (if m == meta { base + 1 } else { base }, m));
        if let Some(q) = below {
            let (id, old) = self.block(q);
            if base == 10 && family(id) == Some(8) {
                plan.insert(q, (1, 0));
                return;
            }
            if replaceable(id) && self.contains(q) {
                plan.insert(q, (base, 8 | (m & 7)));
                return;
            }
            if family(id) == Some(base) && old != 0 && m != 0 {
                return;
            }
        }
        let depth = (if m >= 8 { 0 } else { m }) + stride;
        if depth >= 8 {
            return;
        }
        let routes: Vec<_> = sides(p)
            .filter(|&q| self.open_to_flow(q, base))
            .map(|q| (q, self.drop_distance(q, p, base, 0)))
            .collect();
        let best = routes.iter().map(|&(_, d)| d).min();
        for (q, d) in routes {
            if Some(d) != best || !replaceable(self.block(q).0) {
                continue;
            }
            let value = plan.entry(q).or_insert((base, depth));
            if value.0 == base && value.1 < 8 {
                value.1 = value.1.min(depth)
            }
        }
    }
}

impl FlowSpace for World {
    fn contains(&self, p: BlockPos) -> bool {
        self.contains(p)
    }
    fn block(&self, p: BlockPos) -> (u16, u8) {
        self.block(p)
    }
    fn nether(&self) -> bool {
        self.dimension == super::Dimension::Nether
    }
}

impl World {
    pub(super) fn retry_lava(&self, p: BlockPos, meta: u8, changes: &mut Vec<Change>) {
        if self.nether()
            || self.columns[&p.column()].level.has_switch_tick(p, 10)
            || sides(p).any(|q| !self.contains(q))
        {
            return;
        }
        let mut plan = BTreeMap::new();
        self.plan_flow(p, 10, meta, &mut plan);
        for (q, (id, m)) in plan {
            if self.block(q) != (u16::from(id), m) && !changes.iter().any(|c| c.pos == q) {
                changes.push(Change::new(q, id, m));
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn replay_lava(&mut self, positions: &[BlockPos]) -> Result<Updates> {
        let mut changes = Vec::new();
        for &p in positions {
            if let (10, m @ 1..=6) = self.block(p) {
                self.retry_lava(p, m, &mut changes);
            }
        }
        if changes.is_empty() {
            return Ok(Updates::default());
        }
        self.commit_blocks(&changes, Effects::default())
    }

    pub(crate) fn fluid_ticks(&mut self, elapsed: i32) -> Result<Updates> {
        let due = self.due_ticks(elapsed, |id| matches!(id, 8..=11));
        let mut plan = BTreeMap::new();
        let mut done = Vec::new();
        for (p, id) in due {
            // Keep the pending native tick when the other half of a chunk edge is unloaded.
            if sides(p).any(|q| !self.contains(q)) {
                continue;
            }
            done.push(p);
            let (actual, m) = self.block(p);
            if let Some(base) = family(actual)
                && Some(base) == family(id.into())
            {
                let hold = actual == 10
                    && (1..7).contains(&m)
                    && !self.nether()
                    && self.lava_rng.next(4) != 0;
                self.flow_step(p, base, m, &mut plan, hold);
            }
            if done.len() >= 512 {
                break;
            }
        }
        if done.is_empty() {
            return Ok(Updates::default());
        }
        let mut changes: Vec<_> = plan
            .into_iter()
            .filter(|&(p, (id, m))| self.block(p) != (id.into(), m))
            .map(|(p, (id, m))| Change::new(p, id, m))
            .collect();
        let mut effects = Effects::default();
        effects.fluid_done.extend(done);
        for change in &changes {
            let (id, meta) = self.block(change.pos);
            if change.id == 8
                && id != 0
                && replaceable(id)
                && let Some(item) = super::mining::harvest(id, meta, 0)?
            {
                effects.drops.push((change.pos, item));
            }
        }
        self.update_power(&mut changes, &mut effects)?;
        self.commit_blocks(&changes, effects)
    }
}
