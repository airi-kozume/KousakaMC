//! Schedule switch releases using the legacy chunk TileTicks list.
use super::{
    BlockPos, Column, Tags, World,
    interaction::{Change, Updates},
};
use anyhow::Result;
use fastnbt::Value;

pub(super) fn tick_entry(value: &Value) -> Option<(BlockPos, u8, i32)> {
    let Value::Compound(t) = value else {
        return None;
    };
    let int = |k| match t.get(k) {
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    };
    let id = u8::try_from(int("i")?).ok()?;
    Some((
        BlockPos {
            x: int("x")?,
            y: u8::try_from(int("y")?).ok()?,
            z: int("z")?,
        },
        id,
        int("t")?,
    ))
}
fn entry(value: &Value) -> Option<(BlockPos, u8, i32)> {
    tick_entry(value).filter(|&(_, id, _)| matches!(id, 28 | 70 | 72 | 75..=77 | 93 | 94 | 124))
}
impl Column {
    pub(super) fn has_switch_tick(&self, pos: BlockPos, block: u8) -> bool {
        matches!(self.extra.get("TileTicks"), Some(Value::List(v)) if v.iter().filter_map(tick_entry).any(|(p,id,_)|p==pos && id==block))
    }
    pub(super) fn set_switch_tick(&mut self, pos: BlockPos, schedule: Option<(u8, i32)>) {
        self.set_tick(pos, schedule, |id| {
            matches!(id, 23 | 28 | 29 | 33 | 70 | 72 | 75..=77 | 93 | 94 | 124)
        });
    }
    pub(super) fn set_tick(
        &mut self,
        pos: BlockPos,
        schedule: Option<(u8, i32)>,
        accepts: impl Fn(u8) -> bool,
    ) {
        if schedule.is_none() && !self.extra.contains_key("TileTicks") {
            return;
        }
        let Value::List(ticks) = self
            .extra
            .entry("TileTicks".into())
            .or_insert_with(|| Value::List(vec![]))
        else {
            return;
        };
        ticks.retain(|v| tick_entry(v).is_none_or(|(p, id, _)| p != pos || !accepts(id)));
        if let Some((id, time)) = schedule {
            ticks.push(Value::Compound(Tags::from([
                ("i".into(), Value::Int(id.into())),
                ("t".into(), Value::Int(time)),
                ("x".into(), Value::Int(pos.x)),
                ("y".into(), Value::Int(pos.y.into())),
                ("z".into(), Value::Int(pos.z)),
            ])));
        }
    }
}
impl World {
    pub(super) fn due_ticks(
        &mut self,
        elapsed: i32,
        accepts: impl Fn(u8) -> bool,
    ) -> Vec<(BlockPos, u8)> {
        let mut due = Vec::new();
        for (&key, chunk) in &mut self.columns {
            let Some(Value::List(ticks)) = chunk.level.extra.get_mut("TileTicks") else {
                continue;
            };
            for tick in ticks {
                let Some((p, id, time)) = tick_entry(tick) else {
                    continue;
                };
                if !accepts(id) || p.column() != key {
                    continue;
                }
                let left = time.saturating_sub(elapsed).max(0);
                if time != left
                    && let Value::Compound(t) = tick
                {
                    t.insert("t".into(), Value::Int(left));
                    self.dirty_timers.insert(key);
                }
                if left == 0 {
                    due.push((p, id));
                }
            }
        }
        due.sort_unstable();
        due
    }
    pub fn switch_ticks(&mut self, elapsed: i32, players: &[[f64; 3]]) -> Result<Updates> {
        self.circuit_clock += i64::from(elapsed);
        while self
            .torch_offs
            .front()
            .is_some_and(|&(t, _)| self.circuit_clock - t > 60)
        {
            self.torch_offs.pop_front();
        }
        let players = players.iter().map(|&p| (p, 0.3, 1.8, true));
        let mobs = self.loaded_mobs().map(|p| (p.pos, 0.45, 0.9, true));
        let items = self.ground.values().flatten().map(|i| {
            let [x, y, z] = i.pos;
            ([x, y - 0.125, z], 0.125, 0.25, false)
        });
        let mut occupied = self.cart_detectors();
        for ([x, y, z], half, height, living) in players.chain(mobs).chain(items) {
            for cy in
                ((y - 0.25).floor() as i32 + 1).max(0)..=((y + height).ceil() as i32 - 1).min(255)
            {
                for cx in (x - half).floor() as i32..=(x + half).floor() as i32 {
                    for cz in (z - half).floor() as i32..=(z + half).floor() as i32 {
                        let p = BlockPos {
                            x: cx,
                            y: cy as u8,
                            z: cz,
                        };
                        let block = self.block(p).0;
                        if (block == 72 || block == 70 && living)
                            && x + half > f64::from(cx) + 0.125
                            && x - half < f64::from(cx) + 0.875
                            && z + half > f64::from(cz) + 0.125
                            && z - half < f64::from(cz) + 0.875
                        {
                            occupied.insert(p);
                        }
                    }
                }
            }
        }
        let mut changes = Vec::new();
        for &p in &occupied {
            let (id, meta) = self.block(p);
            if !super::interaction::switch_active(id, meta) {
                changes.push(Change::new(
                    p,
                    id as u8,
                    if id == 28 { meta | 8 } else { 1 },
                ));
            }
        }
        let mut timers = Vec::new();
        for (&key, chunk) in &self.columns {
            if let Some(Value::List(ticks)) = chunk.level.extra.get("TileTicks") {
                timers.extend(
                    ticks
                        .iter()
                        .filter_map(entry)
                        .filter(|(p, _, _)| p.column() == key),
                );
            }
        }
        for (p, id, remaining) in timers {
            let (block, meta) = self.block(p);
            if matches!(id, 75 | 76 | 93 | 94) {
                let remaining = remaining.saturating_sub(elapsed);
                let pending = (block == u16::from(id) && remaining > 0).then_some((id, remaining));
                self.columns
                    .get_mut(&p.column())
                    .unwrap()
                    .level
                    .set_switch_tick(p, pending);
                self.dirty_timers.insert(p.column());
                if pending.is_none() && block == u16::from(id) {
                    let input = super::wire::device_input(&|q| self.block(q), p, block, meta);
                    let next = match (id, input) {
                        (76, true) => {
                            self.torch_offs.push_back((self.circuit_clock, p));
                            75
                        }
                        (75, false)
                            if self.torch_offs.iter().filter(|(_, pos)| *pos == p).count() < 8 =>
                        {
                            76
                        }
                        (93, _) => 94,
                        (94, false) => 93,
                        _ => continue,
                    };
                    changes.push(Change::new(p, next, meta));
                }
                continue;
            }
            if id == 124 {
                let powered = super::wire::receives_signal(&|q| self.block(q), p);
                let next = remaining.saturating_sub(elapsed);
                if block == 124 && !powered && next <= 0 {
                    changes.push(Change::new(p, 123, 0));
                } else {
                    let pending = (block == 124 && !powered).then_some((id, next));
                    self.columns
                        .get_mut(&p.column())
                        .unwrap()
                        .level
                        .set_switch_tick(p, pending);
                    self.dirty_timers.insert(p.column());
                }
                continue;
            }
            let active = block == u16::from(id) && super::interaction::switch_active(block, meta);
            let next = remaining.saturating_sub(elapsed);
            if active && next <= 0 && !occupied.contains(&p) {
                changes.push(Change::new(
                    p,
                    id,
                    if matches!(id, 28 | 77) { meta & 7 } else { 0 },
                ));
            } else {
                self.columns
                    .get_mut(&p.column())
                    .unwrap()
                    .level
                    .set_switch_tick(p, active.then_some((id, if next <= 0 { 20 } else { next })));
                self.dirty_timers.insert(p.column());
            }
        }
        if changes.is_empty() {
            return Ok(Updates::default());
        }
        let mut effects = Default::default();
        self.update_power(&mut changes, &mut effects)?;
        self.commit_blocks(&changes, effects)
    }
}
