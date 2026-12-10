//! Fleece color and shearing are stored with the sheep and the acting player's inventory.
use super::{Coord, Item, Mob, PlayerState, Pose, Value, World};
use crate::world::{mining, random};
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
