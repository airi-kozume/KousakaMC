//! Simulation that creates native entities and saves them with their parent.
use super::{BlockPos, Coord, Mob, SPECIES, Tags, World, combat::column, tag};
use crate::{inventory::Item, world::Chunk};
use anyhow::{Context, Result};
use fastnbt::Value;
use std::collections::BTreeMap;

fn random() -> Result<u32> {
    getrandom::u32().map_err(|_| anyhow::anyhow!("random source unavailable"))
}
impl World {
    pub(in crate::world) fn pumpkin_golem(
        &mut self,
        head: BlockPos,
    ) -> Option<(Vec<BlockPos>, Coord, Tags)> {
        let body = head.adjacent(0)?;
        let base = body.adjacent(0)?;
        let material = self.block(body).0;
        if self.block(base).0 != material {
            return None;
        }
        let mut parts = vec![head, body, base];
        let kind = match material {
            80 => 97,
            42 => {
                let arms = [(4, 5), (2, 3)].into_iter().find_map(|(a, b)| {
                    let arms = [body.adjacent(a)?, body.adjacent(b)?];
                    arms.iter().all(|p| self.block(*p).0 == 42).then_some(arms)
                })?;
                parts.extend(arms);
                99
            }
            _ => return None,
        };
        let pos = [
            f64::from(base.x) + 0.5,
            f64::from(base.y) + 0.05,
            f64::from(base.z) + 0.5,
        ];
        let mut mob = tag(
            pos,
            self.mob_id(kind),
            SPECIES.iter().find(|s| s.0 == kind)?,
        );
        if kind == 99 {
            mob.insert("PlayerCreated".into(), Value::Byte(1));
        }
        Some((parts, base.column(), mob))
    }
    pub(super) fn split_slime(&mut self, mob: &Mob, key: Coord, parent: Chunk) -> Result<()> {
        let mut staged = BTreeMap::from([(key, parent)]);
        let size = mob.variant / 2;
        let mut births = Vec::new();
        let species = SPECIES.iter().find(|s| s.0 == mob.kind).unwrap();
        for n in 0..2 + random()? % 3 {
            let spread = f64::from(mob.variant) * 0.125;
            let pos = [
                mob.pos[0] + if n & 1 == 0 { -spread } else { spread },
                mob.pos[1] + 0.1,
                mob.pos[2] + if n & 2 == 0 { -spread } else { spread },
            ];
            let dest = column(pos);
            if !self.load(dest)? {
                continue;
            }
            let mut child = tag(pos, self.mob_id(species.0), species);
            child.insert("Size".into(), Value::Int(i32::from(size) - 1));
            child.insert("Health".into(), Value::Short(i16::from(size).pow(2)));
            births.push((dest, Mob::from_tag(&child).context("new slime")?));
            staged
                .entry(dest)
                .or_insert_with(|| self.columns[&dest].clone())
                .level
                .entities()?
                .push(Value::Compound(child));
        }
        self.save_batch(staged.values())?;
        self.mob_columns.extend(staged.keys().copied());
        self.columns.extend(staged);
        for (key, mob) in births {
            self.record_birth(key, mob);
        }
        Ok(())
    }
    pub(super) fn tick_chicken(
        &mut self,
        key: Coord,
        index: usize,
        mob: &Mob,
        t: &mut Tags,
        ticks: u32,
    ) -> Result<()> {
        let interval = || random().map(|n| 6000 + (n % 6000) as i32);
        let left = match t.get("EggLayTime").and_then(Value::as_i64) {
            Some(value) => value.clamp(0, 12000) as i32,
            None => interval()?,
        } - ticks.min(12000) as i32;
        if left > 0 {
            t.insert("EggLayTime".into(), Value::Int(left));
            return Ok(());
        }
        t.insert("EggLayTime".into(), Value::Int(interval()?));
        let mut chunk = self.columns[&key].clone();
        chunk.level.entities()?[index] = Value::Compound(t.clone());
        let mut pos = mob.pos;
        pos[1] += 0.25;
        let egg = Item::new(344, 1, 0);
        let i = chunk.level.append_drop(pos, &egg, 10, [0.; 3])?;
        self.save_batch([&chunk])?;
        self.columns.insert(key, chunk);
        self.register_drop(key, i, pos, egg, 10, [0.; 3]);
        Ok(())
    }
}
