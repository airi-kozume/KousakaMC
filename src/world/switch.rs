//! Schedule switch releases using the legacy chunk TileTicks list.
use super::{
    BlockPos, Column, Tags, World,
    interaction::{Change, Updates},
};
use anyhow::Result;
use fastnbt::Value;
use std::collections::BTreeSet;

fn entry(value: &Value) -> Option<(BlockPos, u8, i32)> {
    let Value::Compound(t) = value else {
        return None;
    };
    let int = |k| match t.get(k) {
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    };
    let id = u8::try_from(int("i")?).ok()?;
    if !matches!(id, 70 | 72 | 77) {
        return None;
    }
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
impl Column {
    pub(super) fn set_switch_tick(&mut self, pos: BlockPos, schedule: Option<(u8, i32)>) {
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
        ticks.retain(|v| entry(v).is_none_or(|(p, _, _)| p != pos));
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
    pub fn switch_ticks(&mut self, elapsed: i32, players: &[[f64; 3]]) -> Result<Updates> {
        let mut occupied = BTreeSet::new();
        for &[x, y, z] in players {
            let Ok(height) = u8::try_from(y.floor() as i32) else {
                continue;
            };
            for cy in [Some(height), height.checked_sub(1)].into_iter().flatten() {
                if y >= f64::from(cy) + 0.25 || y + 1.8 <= f64::from(cy) {
                    continue;
                }
                for cx in (x - 0.3).floor() as i32..=(x + 0.3).floor() as i32 {
                    for cz in (z - 0.3).floor() as i32..=(z + 0.3).floor() as i32 {
                        let p = BlockPos {
                            x: cx,
                            y: cy,
                            z: cz,
                        };
                        if x + 0.3 > f64::from(cx) + 0.125
                            && x - 0.3 < f64::from(cx) + 0.875
                            && z + 0.3 > f64::from(cz) + 0.125
                            && z - 0.3 < f64::from(cz) + 0.875
                            && matches!(self.block(p).0, 70 | 72)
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
            if meta == 0 {
                changes.push(Change::new(p, id as u8, 1));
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
            let active = block == id as u16
                && if id == 77 {
                    meta & 8 != 0
                } else {
                    meta & 1 != 0
                };
            let next = remaining.saturating_sub(elapsed);
            if active && next <= 0 && !occupied.contains(&p) {
                changes.push(Change::new(p, id, if id == 77 { meta & 7 } else { 0 }));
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
        self.update_wires(&mut changes)?;
        self.update_power(&mut changes);
        self.commit_blocks(&changes, Default::default())
    }
}
