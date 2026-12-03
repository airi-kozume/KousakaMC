//! Protocol-29 horizontal dispensers and native nine-slot Trap inventories.
use super::{
    BlockPos, Mob, MobEvents, World, chest,
    random::{self, Draw},
};
use anyhow::{Context, Result};
use fastnbt::Value;
use std::collections::BTreeMap;

pub(super) fn powered(read: &dyn Fn(BlockPos) -> (u16, u8), p: BlockPos) -> bool {
    super::wire::receives_signal(read, p)
        || p.adjacent(1)
            .is_some_and(|above| super::wire::receives_signal(read, above))
}

pub(super) fn effect(p: BlockPos, kind: i32, data: i32) -> Vec<u8> {
    let mut packet = vec![0x3d];
    packet.extend(kind.to_be_bytes());
    packet.extend(p.x.to_be_bytes());
    packet.push(p.y);
    packet.extend(p.z.to_be_bytes());
    packet.extend(data.to_be_bytes());
    packet
}

impl World {
    pub(crate) fn ready_dispensers(&mut self, elapsed: i32) -> Vec<BlockPos> {
        self.due_ticks(elapsed, |id| id == 23)
            .into_iter()
            .map(|(p, _)| p)
            .collect()
    }

    pub(crate) fn dispense(&mut self, p: BlockPos) -> Result<MobEvents> {
        let mut events = MobEvents::default();
        let key = p.column();
        // The source of power can be across a column boundary after a cold restart.
        for x in [p.x - 2, p.x + 2] {
            for z in [p.z - 2, p.z + 2] {
                self.load((x.div_euclid(16), z.div_euclid(16)))?;
            }
        }
        if !self.load(key)? {
            return Ok(events);
        }
        let (block, face) = self.block(p);
        let mut source = self.columns[&key].clone();
        source.level.set_switch_tick(p, None);
        if block != 23 || !(2..=5).contains(&face) || !powered(&|q| self.block(q), p) {
            self.save_transaction([&source], None)?;
            self.columns.insert(key, source);
            return Ok(events);
        }
        let front = p.adjacent(face).unwrap();
        let out = front.column();
        if !self.load(out)? {
            return Ok(events);
        }
        if source.level.tile(p).is_none() {
            source.level.new_container(p, "Trap");
        }
        let mut tag = source
            .level
            .tile(p)
            .cloned()
            .context("missing dispenser inventory")?;
        let mut slots = chest::contents(&tag, 9)?;
        let choices: Vec<_> = slots
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.as_ref().map(|_| i))
            .collect();
        if choices.is_empty() {
            self.save_transaction([&source], None)?;
            self.columns.insert(key, source);
            events.packets.push((key, effect(p, 1001, 0)));
            return Ok(events);
        }
        let mut draw = Draw(random::seed()?);
        let index = choices[draw.next(choices.len() as i32) as usize];
        let stack = slots[index].as_mut().unwrap();
        let mut item = stack.clone();
        item.count = 1;
        stack.count -= 1;
        if stack.count == 0 {
            slots[index] = None;
        }
        chest::write_contents(&mut tag, &slots)?;
        let dx = front.x - p.x;
        let dz = front.z - p.z;
        let direction = [f64::from(dx), 0., f64::from(dz)];
        let center = [
            f64::from(p.x) + 0.5,
            f64::from(p.y) + 0.5,
            f64::from(p.z) + 0.5,
        ];
        let mut staged = BTreeMap::from([(key, source)]);
        let mut birth = None;
        let mut drop = None;
        let mut projectile = None;
        let dest = &mut staged
            .entry(out)
            .or_insert_with(|| self.columns[&out].clone())
            .level;
        let sound = match item.id {
            383 => {
                let pos = [
                    center[0] + direction[0] * 0.9,
                    f64::from(p.y),
                    center[2] + direction[2] * 0.9,
                ];
                if let Some(t) = self.egg_record(item.damage, pos) {
                    birth = Some(Mob::from_tag(&t).context("dispensed creature")?);
                    dest.entities()?.push(Value::Compound(t));
                }
                1002
            }
            262 | 332 | 344 | 384 | 385 | 373 if item.id != 373 || item.damage & 0x4000 != 0 => {
                let Some(shot) = self.dispenser_projectile(&item, center, direction, &mut draw)
                else {
                    // Keep the stock and the pending tick when the destination is saturated.
                    return Ok(events);
                };
                if let Some(record) = shot.native_record() {
                    dest.entities()?.push(Value::Compound(record));
                }
                projectile = Some(shot);
                if item.id == 385 { 1009 } else { 1002 }
            }
            _ => {
                let speed = 0.2 + f64::from(draw.next(1001)) / 10000.;
                let pos = [
                    center[0] + direction[0] * 0.6,
                    center[1] - 0.3,
                    center[2] + direction[2] * 0.6,
                ];
                let motion = std::array::from_fn(|i| {
                    let spread = f64::from(draw.next(129) + draw.next(129) - 128) / 1500.;
                    direction[i] * speed + if i == 1 { 0.2 } else { 0. } + spread
                });
                let i = dest.append_drop(pos, &item, 10, motion)?;
                drop = Some((i, pos, item, motion));
                1000
            }
        };
        staged.get_mut(&key).unwrap().level.put_tile(p, tag);
        self.save_transaction(staged.values(), None)?;
        self.columns.extend(staged);
        if let Some(mob) = birth {
            self.record_birth(out, mob);
        }
        if let Some((i, pos, item, motion)) = drop {
            self.register_drop(out, i, pos, item, 10, motion);
        }
        if let Some(shot) = projectile {
            self.publish_dispenser_projectile(shot, &mut events);
        }
        events.packets.push((key, effect(p, sound, 0)));
        events.packets.push((key, effect(p, 2000, 4 + dx + dz * 3)));
        Ok(events)
    }
}
