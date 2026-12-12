//! Native livestock feeding and an atomic commit of both parents and their offspring.
use super::{
    BTreeMap, Coord, Mob, MobPlayer, PlayerState, Pose, Result, SPECIES, Value, World,
    combat::{column, distance},
};

impl Mob {
    fn ready_to_mate(&self) -> bool {
        (matches!(self.kind, 90..=93 | 96)
            || self.kind == 95 && !self.owner.is_empty() && self.flags & 1 == 0
            || self.kind == 98 && !self.owner.is_empty())
            && self.health > 0
            && self.age == 0
            && self.love > 0
    }

    pub(super) fn mate<'a>(&self, herd: &'a [Self]) -> Option<&'a Self> {
        // A sitting cat can be approached, but cannot initiate courtship.
        if !self.ready_to_mate() || self.kind == 98 && self.flags & 1 != 0 {
            return None;
        }
        herd.iter()
            .filter(|other| other.id != self.id && other.kind == self.kind && other.ready_to_mate())
            .map(|other| (other, distance(self.pos, other.pos)))
            .filter(|(_, gap)| *gap < 8.)
            .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.id.cmp(&b.0.id)))
            .map(|(other, _)| other)
    }
}

impl World {
    pub(super) fn feed_animal(
        &mut self,
        (key, index, animal): (Coord, usize, Mob),
        pose: Pose,
        name: &str,
        inventory: &mut PlayerState,
        slot: usize,
    ) -> Result<bool> {
        if !matches!(animal.kind, 90..=93 | 96) || animal.age != 0 {
            return Ok(false);
        }
        let mut next = inventory.clone();
        if !self.creative {
            let wheat = next.slots[slot].as_mut().unwrap();
            wheat.count -= 1;
            if wheat.count == 0 {
                next.slots[slot] = None;
            }
        }
        let mut chunk = self.columns[&key].clone();
        let Value::Compound(tag) = &mut chunk.level.entities()?[index] else {
            unreachable!()
        };
        tag.insert("InLove".into(), Value::Int(600));
        self.save_transaction([&chunk], Some((name, Self::player_bytes(&pose, &next)?)))?;
        self.columns.insert(key, chunk);
        *inventory = next;
        Ok(true)
    }

    pub(super) fn breed_livestock(&mut self, players: &[MobPlayer], clock: i64) -> Result<()> {
        let herd: Vec<_> = self
            .loaded_mobs()
            .filter(|mob| {
                mob.ready_to_mate() && players.iter().any(|p| distance(p.pos, mob.pos) < 56.)
            })
            .collect();
        self.mating_since
            .retain(|id, _| herd.iter().any(|mob| mob.id == *id));
        for adult in &herd {
            let Some(mate) = adult.mate(&herd) else {
                self.mating_since.remove(&adult.id);
                continue;
            };
            let entry = self
                .mating_since
                .entry(adult.id)
                .or_insert((mate.id, clock));
            if entry.0 != mate.id {
                *entry = (mate.id, clock);
            }
            if clock - entry.1 < 60 || distance(adult.pos, mate.pos) >= 3. {
                continue;
            }
            // Earlier pairs may already have consumed a partner from this snapshot.
            let Some((first_key, first_index, first)) = self.locate_mob(adult.id) else {
                continue;
            };
            let Some((second_key, second_index, second)) = self.locate_mob(mate.id) else {
                continue;
            };
            if !first.ready_to_mate() || !second.ready_to_mate() {
                continue;
            }
            let species = SPECIES.iter().find(|s| s.0 == first.kind).unwrap();
            let mut child = super::tag(first.pos, self.mob_id(first.kind), species);
            child.insert("Age".into(), Value::Int(-24000));
            child.insert("InLove".into(), Value::Int(0));
            if matches!(first.kind, 95 | 98) {
                child.insert("Owner".into(), Value::String(first.owner.clone()));
                child.insert("Sitting".into(), Value::Byte(0));
                if first.kind == 98 {
                    child.insert("CatType".into(), Value::Int(first.variant.into()));
                } else {
                    // Original newborns are tame but begin with the wild wolf's 8 HP.
                    child.insert("Health".into(), Value::Short(8));
                }
            }
            if first.kind == 91 {
                let parent = if crate::world::random::seed()? & 1 == 0 {
                    &first
                } else {
                    &second
                };
                child.insert("Color".into(), Value::Byte((parent.variant & 15) as i8));
                child.insert("Sheared".into(), Value::Byte(0));
            }
            self.commit_birth(
                [(first_key, first_index), (second_key, second_index)],
                child,
            )?;
            self.mating_since.remove(&first.id);
            self.mating_since.remove(&second.id);
        }
        Ok(())
    }

    // Commit both cooldowns and the newborn in one save, even across a chunk seam.
    pub(super) fn commit_birth(
        &mut self,
        parents: [(Coord, usize); 2],
        child: super::Tags,
    ) -> Result<()> {
        let [(first_key, _), (second_key, _)] = parents;
        let newborn = Mob::from_tag(&child).unwrap();
        let child_key = column(newborn.pos);
        let mut staged = BTreeMap::new();
        for key in [first_key, second_key, child_key] {
            staged
                .entry(key)
                .or_insert_with(|| self.columns[&key].clone());
        }
        for (key, index) in parents {
            let Value::Compound(tag) = &mut staged.get_mut(&key).unwrap().level.entities()?[index]
            else {
                unreachable!()
            };
            tag.insert("Age".into(), Value::Int(6000));
            if newborn.kind != 120 {
                tag.insert("InLove".into(), Value::Int(0));
            }
        }
        staged
            .get_mut(&child_key)
            .unwrap()
            .level
            .entities()?
            .push(Value::Compound(child));
        self.save_batch(staged.values())?;
        self.columns.extend(staged);
        self.record_birth(child_key, newborn);
        Ok(())
    }
}
