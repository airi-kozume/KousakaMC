//! Pet ownership and inventory changes are committed together in native records.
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
    pub(crate) fn use_on_pet(
        &mut self,
        (actor, target): (i32, i32),
        pose: Pose,
        name: &str,
        inventory: &mut PlayerState,
        slot: usize,
    ) -> Result<Option<MobEvents>> {
        let Some((key, index, pet)) = self.locate_mob(target) else {
            return Ok(None);
        };
        if !matches!(pet.kind, 95 | 98) || pet.health <= 0 || distance(pet.pos, pose.pos) >= 6. {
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
        if pet.kind == 98 && pet.owner.is_empty() {
            if item != Some(349)
                || distance(pet.pos, pose.pos) >= 3.
                || self.mob_targets.get(&pet.id) != Some(&actor)
            {
                return Ok(None);
            }
            consume = true;
            if self.pet_rng.next(3) == 0 {
                tag.insert("Owner".into(), Value::String(name.to_owned()));
                tag.insert("Sitting".into(), Value::Byte(1));
                tag.insert("CatType".into(), Value::Int(1 + self.pet_rng.next(3)));
                status = Some(7);
            } else {
                status = Some(6);
            }
        } else if pet.owner.is_empty() {
            if item != Some(352) || pet.aggro {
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
        } else if pet.kind == 98 && item == Some(349) {
            if pet.age != 0 {
                return Ok(None);
            }
            tag.insert("InLove".into(), Value::Int(600));
            consume = true;
        } else if pet.kind == 95
            && let Some(healing) = item.and_then(meat)
        {
            if pet.health < 20 {
                tag.insert(
                    "Health".into(),
                    Value::Short((pet.health + healing).min(20) as i16),
                );
            } else if pet.age == 0 {
                tag.insert("InLove".into(), Value::Int(600));
            } else {
                return Ok(None);
            }
            consume = true;
        } else if pet.owner.eq_ignore_ascii_case(name) {
            tag.insert("Sitting".into(), Value::Byte(i8::from(pet.flags & 1 == 0)));
            consume = false;
        } else {
            return Ok(None);
        }
        // Original Creative players also spend fish on wild ocelots.
        if consume && (!self.creative || pet.kind == 98 && pet.owner.is_empty()) {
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
        if status != Some(6) {
            self.mob_targets.remove(&pet.id);
        }
        self.revision += 1;
        *inventory = next;
        let mut events = MobEvents::default();
        if let Some(status) = status {
            let mut packet = vec![0x26];
            packet.extend(pet.id.to_be_bytes());
            packet.push(status);
            events.packets.push((key, packet));
        }
        Ok(Some(events))
    }
}

// Temporary attention belongs to the wild animal, not its saved owner record.
#[derive(Default)]
pub(in crate::world) struct Lure {
    following: Option<(i32, [f64; 3], [f32; 2])>,
    retry: Option<i64>,
}

impl Lure {
    pub(super) fn follows(
        &mut self,
        player: Option<&super::MobPlayer>,
        gap: f64,
        clock: i64,
    ) -> bool {
        let previous = self.following;
        let Some(p) = player.filter(|p| p.held == 349) else {
            self.following = None;
            return false;
        };
        if self.retry.is_some_and(|end| clock < end) {
            return false;
        }
        // On a retry the cat tolerated a new position, but turning back
        // toward the last accepted look shortened the wait in the pen.
        let retrying = self.retry.take().is_some();
        let mut anchor = p.pos;
        if let Some((id, start, look)) = previous
            && id == p.id
            && gap < 6.
        {
            if (!retrying && distance(p.pos, start) > 0.1)
                || (p.look[0] - look[0]).abs() > 5.
                || (p.look[1] - look[1]).abs() > 5.
            {
                self.retry = Some(clock + 100);
                return false;
            }
            if !retrying {
                anchor = start;
            }
        }
        self.following = Some((p.id, anchor, p.look));
        true
    }
}

// Overlay combat posture without changing the owner's saved sit command.
pub(in crate::world) struct WolfOrder {
    pub(super) target: i32,
    defend: bool,
}
impl WolfOrder {
    pub(super) fn apply(&self, wolf: &mut super::Mob) {
        if self.target < 1 << 30 {
            wolf.flags |= 2;
        }
        if self.defend {
            wolf.flags &= !1;
        }
    }
}

impl World {
    pub(crate) fn defend_owner(&mut self, owner: &str, attacker: i32) {
        let Some((_, _, enemy)) = self.locate_mob(attacker) else {
            return;
        };
        self.direct_wolves(owner, &enemy, true);
    }

    pub(super) fn direct_wolves(&mut self, owner: &str, enemy: &super::Mob, defend: bool) {
        if enemy.health <= 0
            || matches!(enemy.kind, 50 | 56)
            || enemy.owner.eq_ignore_ascii_case(owner)
        {
            return;
        }
        self.assign_wolves(owner, enemy.id, enemy.pos, defend);
    }

    pub(crate) fn guard_against_archer(&mut self, owner: &str, shooter: i32, pos: [f64; 3]) {
        // An arrow provokes the victim's wolves only.
        self.assign_wolves(owner, shooter, pos, true);
    }

    fn assign_wolves(&mut self, owner: &str, target: i32, pos: [f64; 3], defend: bool) {
        let guards: Vec<_> = self
            .loaded_mobs()
            .filter(|wolf| {
                wolf.kind == 95
                    && wolf.health > 0
                    && (defend || wolf.flags & 1 == 0)
                    && wolf.owner.eq_ignore_ascii_case(owner)
                    && distance(wolf.pos, pos) < 16.
            })
            .map(|wolf| wolf.id)
            .collect();
        for id in guards {
            self.wolf_orders.insert(id, WolfOrder { target, defend });
        }
    }

    pub(crate) fn alert_wolves(
        &mut self,
        players: &[super::MobPlayer],
        attacker: i32,
        victim: i32,
    ) {
        let (Some(a), Some(b)) = (
            players.iter().find(|p| p.id == attacker),
            players.iter().find(|p| p.id == victim),
        ) else {
            return;
        };
        let orders: Vec<_> = self
            .loaded_mobs()
            .filter(|m| m.kind == 95 && m.health > 0 && !m.owner.is_empty())
            .filter_map(|m| {
                let defend = m.owner.eq_ignore_ascii_case(&b.name);
                if !defend && !m.owner.eq_ignore_ascii_case(&a.name) {
                    return None;
                }
                let target = if defend { a } else { b };
                (distance(m.pos, target.pos) < 16.).then_some((
                    m.id,
                    WolfOrder {
                        target: target.id,
                        defend,
                    },
                ))
            })
            .collect();
        self.wolf_orders.extend(orders);
    }
}
