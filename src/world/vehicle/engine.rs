//! Furnace-cart fuel, thrust and native save fields.
use super::{VehicleBody, World, column, object};
use crate::{inventory::PlayerState, play::Pose, world::Tags};
use anyhow::{Context, Result};
use fastnbt::Value;

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Engine {
    pub fuel: i32,
    push: [f64; 2],
}

impl Engine {
    pub fn read(tag: &Tags) -> Self {
        let push = ["PushX", "PushZ"].map(|key| {
            tag.get(key)
                .and_then(Value::as_f64)
                .filter(|v| v.is_finite())
                .unwrap_or(0.)
        });
        Self {
            fuel: tag
                .get("Fuel")
                .and_then(Value::as_i64)
                .unwrap_or(0)
                .clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i32,
            push,
        }
    }
    pub fn write(&self, tag: &mut Tags) {
        tag.insert("Fuel".into(), Value::Short(self.fuel as i16));
        tag.insert("PushX".into(), Value::Double(self.push[0]));
        tag.insert("PushZ".into(), Value::Double(self.push[1]));
    }
    pub fn thrust(&self, drive: [f64; 2]) -> [f64; 2] {
        let norm = self.push[0].hypot(self.push[1]);
        if norm > 0.01 {
            std::array::from_fn(|i| drive[i] * 0.8 + self.push[i] / norm * 0.04)
        } else {
            drive.map(|v| v * 0.9)
        }
    }
    pub fn follow(&mut self, drive: [f64; 2]) {
        if self.push[0].hypot(self.push[1]) > 0.01 && drive[0].hypot(drive[1]) > 0.03 {
            self.push = if self.push[0] * drive[0] + self.push[1] * drive[1] < 0. {
                [0.; 2]
            } else {
                drive
            };
        }
    }
    pub fn tick(&mut self) {
        if self.fuel > 0 {
            self.fuel -= 1;
        }
        if self.fuel <= 0 {
            self.push = [0.; 2];
        }
    }
}

impl World {
    pub(crate) fn tend_engine(
        &mut self,
        id: i32,
        pose: Pose,
        name: &str,
        inventory: &mut PlayerState,
        slot: usize,
    ) -> Result<bool> {
        let Some(mut cart) = self
            .vehicles
            .get(&id)
            .filter(|c| c.in_reach(pose.pos))
            .cloned()
        else {
            return Ok(false);
        };
        let VehicleBody::Furnace(ref mut engine) = cart.body else {
            return Ok(false);
        };
        let mut edited = inventory.clone();
        let has_coal = edited.slots[slot].as_ref().is_some_and(|s| s.id == 263);
        if has_coal {
            engine.fuel = engine.fuel.saturating_add(3600);
            let stack = edited.slots[slot].as_mut().unwrap();
            stack.count -= 1;
            if stack.count == 0 {
                edited.slots[slot] = None;
            }
        }
        engine.push = [cart.pos[0] - pose.pos[0], cart.pos[2] - pose.pos[2]];
        let key = column(cart.pos);
        let mut chunk = self.columns[&key].clone();
        let index = object::record(&chunk.level, id).context("missing furnace cart")?;
        let Value::Compound(tag) = &mut chunk.level.entities()?[index] else {
            anyhow::bail!("invalid furnace cart");
        };
        engine.write(tag);
        let player = if has_coal {
            Some((name, Self::player_bytes(&pose, &edited)?))
        } else {
            None
        };
        self.save_transaction([&chunk], player)?;
        self.columns.insert(key, chunk);
        self.vehicles.insert(id, cart);
        *inventory = edited;
        Ok(true)
    }
}
