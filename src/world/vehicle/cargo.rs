//! A storage cart carries its inventory in the same native record as its position.
use super::{Vehicle, VehicleBody, World, column, object};
use crate::{
    inventory::Item,
    world::{
        Chunk, Coord, chest,
        random::{self, Draw},
    },
};
use anyhow::{Context, Result, ensure};
use fastnbt::Value;
use std::collections::BTreeMap;

impl World {
    pub(crate) fn cargo_in_reach(&self, id: i32, feet: [f64; 3], opening: bool) -> bool {
        self.vehicles.get(&id).is_some_and(|cart| {
            cart.body == VehicleBody::Chest
                && if opening {
                    cart.in_reach(feet)
                } else {
                    cart.pos
                        .iter()
                        .zip(feet)
                        .map(|(c, p)| (c - p).powi(2))
                        .sum::<f64>()
                        <= 64.
                }
        })
    }
    fn cargo_record(&self, id: i32) -> Option<(Coord, usize)> {
        let cart = self
            .vehicles
            .get(&id)
            .filter(|c| c.body == VehicleBody::Chest)?;
        let key = column(cart.pos);
        Some((key, object::record(&self.columns.get(&key)?.level, id)?))
    }
    pub(in crate::world) fn cargo_items(&self, id: i32) -> Result<Option<Vec<Option<Item>>>> {
        let Some((key, index)) = self.cargo_record(id) else {
            return Ok(None);
        };
        let Some(Value::List(rows)) = self.columns[&key].level.extra.get("Entities") else {
            anyhow::bail!("missing storage cart record");
        };
        let Value::Compound(tag) = &rows[index] else {
            anyhow::bail!("invalid storage cart");
        };
        Ok(Some(chest::contents(tag, 27)?))
    }
    pub(in crate::world) fn stage_cargo(
        &self,
        id: i32,
        slots: &[Option<Item>],
    ) -> Result<(Coord, Chunk)> {
        let (key, index) = self.cargo_record(id).context("missing storage cart")?;
        let mut chunk = self.columns[&key].clone();
        let Value::Compound(tag) = &mut chunk.level.entities()?[index] else {
            anyhow::bail!("invalid storage cart");
        };
        chest::write_contents(tag, slots)?;
        Ok((key, chunk))
    }
    pub(super) fn dismantle_vehicle(&mut self, cart: &Vehicle, key: Coord) -> Result<()> {
        let mut chunk = self.columns[&key].clone();
        let index = object::record(&chunk.level, cart.id).context("missing broken cart")?;
        let Value::Compound(tag) = chunk.level.entities()?.remove(index) else {
            anyhow::bail!("invalid cart");
        };
        let mut staged = BTreeMap::from([(key, chunk)]);
        let mut draw = Draw(random::seed()?);
        let mut drops = Vec::new();
        if cart.body == VehicleBody::Chest {
            for mut stack in chest::contents(&tag, 27)?.into_iter().flatten() {
                let pos = cart
                    .pos
                    .map(|n| n + 0.1 + f64::from(draw.next(8000)) / 10000.);
                while stack.count > 0 {
                    let mut pile = stack.clone();
                    pile.count = pile.count.min((10 + draw.next(21)) as i8);
                    stack.count -= pile.count;
                    let mut scatter = || f64::from(draw.next(1001) - draw.next(1001)) / 10000.;
                    let motion = [scatter(), 0.2 + scatter(), scatter()];
                    drops.push((pos, pile, motion));
                }
            }
        }
        let pieces: &[i16] = match cart.body {
            VehicleBody::Passenger => &[328],
            VehicleBody::Boat(_) => &[5, 5, 5, 280, 280],
            VehicleBody::Chest => &[328, 54],
            VehicleBody::Furnace(_) => &[328, 61],
        };
        for &id in pieces {
            let mut scatter = || f64::from(draw.next(2001) - 1000) / 10000.;
            drops.push((cart.pos, Item::new(id, 1, 0), [scatter(), 0.2, scatter()]));
        }
        let mut released = Vec::with_capacity(drops.len());
        for (pos, item, motion) in drops {
            let dest = column(pos);
            if let std::collections::btree_map::Entry::Vacant(entry) = staged.entry(dest) {
                ensure!(self.load(dest)?, "missing destination for cart contents");
                entry.insert(self.columns[&dest].clone());
            }
            let i = staged
                .get_mut(&dest)
                .unwrap()
                .level
                .append_drop(pos, &item, 10, motion)?;
            released.push((dest, i, pos, item, motion));
        }
        self.save_batch(staged.values())?;
        self.entity_removed(key, index);
        self.columns.extend(staged);
        for (dest, i, pos, item, motion) in released {
            self.register_drop(dest, i, pos, item, 10, motion);
        }
        Ok(())
    }
}
