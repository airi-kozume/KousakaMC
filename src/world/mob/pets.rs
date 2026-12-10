//! Wolf ownership and inventory changes are committed together in native records.
use super::{MobEvents, PlayerState, Pose, Result, Value, World, combat::distance};

fn meat(item: i16) -> Option<i32> {
    Some(match item {
        319 | 363 => 3,
        320 | 364 => 8,
        365 => 2,
        366 => 6,
        367 => 4,
        _ => return None,
    })
}

impl World {
    pub(crate) fn use_on_wolf(
        &mut self,
        target: i32,
        pose: Pose,
        name: &str,
        inventory: &mut PlayerState,
        slot: usize,
    ) -> Result<Option<MobEvents>> {
        let Some((key, index, wolf)) = self.locate_mob(target) else {
            return Ok(None);
        };
        if wolf.kind != 95 || wolf.health <= 0 || distance(wolf.pos, pose.pos) >= 6. {
            return Ok(None);
        }
        let item = inventory.slots[slot].as_ref().map(|s| s.id);
        let mut next = inventory.clone();
        let mut chunk = self.columns[&key].clone();
        let Value::Compound(tag) = &mut chunk.level.entities()?[index] else {
            unreachable!()
        };
        let mut status = None;
        let consume;
        if wolf.owner.is_empty() {
            if item != Some(352) || wolf.aggro {
                return Ok(None);
            }
            consume = true;
            if self.pet_rng.next(3) == 0 {
                tag.insert("Owner".into(), Value::String(name.to_owned()));
                tag.insert("Sitting".into(), Value::Byte(1));
                tag.insert("Health".into(), Value::Short(20));
                tag.insert("Angry".into(), Value::Byte(0));
                tag.remove("Anger");
                tag.remove("KousakaOpponent");
                status = Some(7);
            } else {
                status = Some(6);
            }
        } else if let Some(healing) = item.and_then(meat) {
            if wolf.health < 20 {
                tag.insert(
                    "Health".into(),
                    Value::Short((wolf.health + healing).min(20) as i16),
                );
            } else if wolf.age == 0 {
                tag.insert("InLove".into(), Value::Int(600));
            } else {
                return Ok(None);
            }
            consume = true;
        } else if wolf.owner.eq_ignore_ascii_case(name) {
            tag.insert("Sitting".into(), Value::Byte(i8::from(wolf.flags & 1 == 0)));
            consume = false;
        } else {
            return Ok(None);
        }
        if consume && !self.creative {
            let held = next.slots[slot].as_mut().unwrap();
            held.count -= 1;
            if held.count == 0 {
                next.slots[slot] = None;
            }
        }
        self.save_transaction(
            [&chunk],
            Some((
                &name.to_ascii_lowercase(),
                Self::player_bytes(&pose, &next)?,
            )),
        )?;
        self.columns.insert(key, chunk);
        self.mob_targets.remove(&wolf.id);
        self.revision += 1;
        *inventory = next;
        let mut events = MobEvents::default();
        if let Some(status) = status {
            let mut packet = vec![0x26];
            packet.extend(wolf.id.to_be_bytes());
            packet.push(status);
            events.packets.push((key, packet));
        }
        Ok(Some(events))
    }
}
