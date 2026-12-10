//! Fleece color and shearing are stored with the sheep and the acting player's inventory.
use super::{BlockPos, Coord, Item, Mob, MobEvents, PlayerState, Pose, Tags, Value, World};
use crate::world::{
    interaction::{Change, Effects},
    mining, random,
};
use anyhow::Result;

impl World {
    pub(super) fn change_fleece(
        &mut self,
        (key, index, sheep): (Coord, usize, Mob),
        pose: Pose,
        player: &str,
        inventory: &mut PlayerState,
        slot: usize,
    ) -> Result<bool> {
        if sheep.variant & 16 != 0 {
            return Ok(false);
        }
        let held = inventory.slots[slot].as_ref().unwrap();
        let mut next = inventory.clone();
        let mut chunk = self.columns[&key].clone();
        let Value::Compound(tag) = &mut chunk.level.entities()?[index] else {
            unreachable!()
        };
        let mut drops = Vec::new();
        match held.id {
            351 if (0..16).contains(&held.damage) => {
                let color = 15 - held.damage as u8;
                if color == sheep.variant {
                    return Ok(false);
                }
                tag.insert("Color".into(), Value::Byte(color as i8));
                let dye = next.slots[slot].as_mut().unwrap();
                dye.count -= 1;
                if dye.count == 0 {
                    next.slots[slot] = None;
                }
            }
            359 if sheep.age >= 0 => {
                tag.insert("Sheared".into(), Value::Byte(1));
                mining::wear_farming_tool(&mut next.slots[slot]);
                let mut rng = random::Draw(random::seed()?);
                let wool = Item::new(35, 1, i16::from(sheep.variant));
                let [x, y, z] = sheep.pos;
                let pos = [x, y + 1., z];
                for _ in 0..=rng.next(3) {
                    let motion = rng.item_toss();
                    let i = chunk.level.append_drop(pos, &wool, 10, motion)?;
                    drops.push((i, pos, wool.clone(), motion));
                }
            }
            _ => return Ok(false),
        }
        self.save_transaction([&chunk], Some((player, Self::player_bytes(&pose, &next)?)))?;
        self.columns.insert(key, chunk);
        for (i, pos, wool, motion) in drops {
            self.register_drop(key, i, pos, wool, 10, motion);
        }
        *inventory = next;
        Ok(true)
    }
}

impl World {
    fn pasture(&self, sheep: &Mob) -> Option<Change> {
        let [x, y, z] = sheep.pos;
        if !(0.0..256.0).contains(&y) {
            return None;
        }
        let feet = BlockPos {
            x: x.floor() as i32,
            y: y.floor() as u8,
            z: z.floor() as i32,
        };
        if self.block(feet) == (31, 1) {
            return Some(Change::new(feet, 0, 0));
        }
        let floor = feet.adjacent(0)?;
        (self.block(floor).0 == 2).then_some(Change::new(floor, 3, 0))
    }

    pub(super) fn graze(
        &mut self,
        sheep: &Mob,
        tag: &mut Tags,
        index: usize,
        (clock, ticks): (i64, u32),
        out: &mut MobEvents,
    ) -> Result<bool> {
        if let Some(&start) = self.grazing_since.get(&sheep.id) {
            let elapsed = clock - start;
            if elapsed >= 36
                && elapsed - i64::from(ticks) < 36
                && let Some(bite) = self.pasture(sheep)
            {
                tag.insert("Sheared".into(), Value::Byte(0));
                if sheep.age < 0 {
                    tag.insert("Age".into(), Value::Int((sheep.age + 1200).min(0)));
                }
                let key = bite.pos.column();
                let effect = crate::protocol::world_effect(
                    bite.pos,
                    2001,
                    if bite.id == 0 { 31 + (1 << 12) } else { 2 },
                );
                let mut effects = Effects::default();
                effects.replace_entity = Some((key, index, tag.clone()));
                let updates = self.commit_blocks(&[bite], effects)?;
                out.packets.push((key, effect));
                out.packets.extend(updates.changes);
                out.records.extend(updates.records);
            }
            return Ok(elapsed < 40);
        }
        if ticks == 0 || self.pasture(sheep).is_none() {
            return Ok(false);
        }
        let chance = if sheep.age < 0 { 50 } else { 1000 };
        if !(0..ticks).any(|_| self.pasture_rng.next(chance) == 0) {
            return Ok(false);
        }
        self.grazing_since.insert(sheep.id, clock);
        let mut status = vec![0x26];
        status.extend(sheep.id.to_be_bytes());
        status.push(10);
        out.packets.push((super::combat::column(sheep.pos), status));
        Ok(true)
    }
}
