use super::{BlockPos, Column, Tags, World, light::opacity};
use crate::{
    inventory::{Click, Inventory, Item},
    play::Pose,
};
use anyhow::{Result, ensure};
use fastnbt::Value;
use std::collections::BTreeMap;

impl Column {
    pub(super) fn tile(&self, p: BlockPos) -> Option<&Tags> {
        let Value::List(tiles) = self.extra.get("TileEntities")? else {
            return None;
        };
        tiles.iter().find_map(|v| match v {
            Value::Compound(t)
                if t.get("x") == Some(&Value::Int(p.x))
                    && t.get("y") == Some(&Value::Int(p.y.into()))
                    && t.get("z") == Some(&Value::Int(p.z)) =>
            {
                Some(t)
            }
            _ => None,
        })
    }
    pub(super) fn put_tile(&mut self, p: BlockPos, tags: Tags) {
        self.remove_tile_entity(p);
        if let Value::List(tiles) = self
            .extra
            .entry("TileEntities".into())
            .or_insert_with(|| Value::List(vec![]))
        {
            tiles.push(Value::Compound(tags));
        }
    }
    pub(super) fn new_chest(&mut self, p: BlockPos) {
        let t = Tags::from([
            ("id".into(), Value::String("Chest".into())),
            ("x".into(), Value::Int(p.x)),
            ("y".into(), Value::Int(p.y.into())),
            ("z".into(), Value::Int(p.z)),
            ("Items".into(), Value::List(vec![])),
        ]);
        self.put_tile(p, t);
    }
}

impl World {
    pub fn chest_halves(&mut self, p: BlockPos) -> Result<Option<Vec<BlockPos>>> {
        if !self.load(p.column())? || self.block(p).0 != 54 {
            return Ok(None);
        }
        let mut positions = vec![p];
        for f in 2..6 {
            let q = p.adjacent(f).unwrap();
            if self.load(q.column())? && self.block(q).0 == 54 {
                positions.push(q);
            }
        }
        if positions.len() > 2
            || positions.iter().any(|q| {
                q.adjacent(1)
                    .is_some_and(|above| opacity(self.block(above).0) == 15)
            })
        {
            return Ok(None);
        }
        positions.sort_by_key(|q| (q.z, q.x));
        Ok(Some(positions))
    }

    pub fn chest_items(&mut self, chest: &[BlockPos]) -> Result<Option<Vec<Option<Item>>>> {
        if self.chest_halves(chest[0])?.as_deref() != Some(chest) {
            return Ok(None);
        }
        let mut slots = vec![None; chest.len() * 27];
        for (h, &p) in chest.iter().enumerate() {
            if let Some(tag) = self.columns[&p.column()].level.tile(p)
                && let Some(Value::List(items)) = tag.get("Items")
            {
                for value in items {
                    let (index, item) = Item::from_native(value)?;
                    ensure!(
                        index < 27 && slots[h * 27 + index].is_none(),
                        "invalid chest slot"
                    );
                    slots[h * 27 + index] = Some(item);
                }
            }
        }
        Ok(Some(slots))
    }

    pub fn chest_click(
        &mut self,
        chest: &[BlockPos],
        inv: &mut Inventory,
        click: &Click,
        name: &str,
        pose: &Pose,
    ) -> Result<Option<(bool, Vec<Option<Item>>)>> {
        let Some(mut slots) = self.chest_items(chest)? else {
            return Ok(None);
        };
        let mut edited = inv.clone();
        let accepted = edited.chest_click(&mut slots, click);
        if accepted {
            let mut staged = BTreeMap::new();
            for (h, &p) in chest.iter().enumerate() {
                let key = p.column();
                let col = &mut staged
                    .entry(key)
                    .or_insert_with(|| self.columns[&key].clone())
                    .level;
                if col.tile(p).is_none() {
                    col.new_chest(p);
                }
                let mut tag = col.tile(p).unwrap().clone();
                let mut items = Vec::new();
                for (i, slot) in slots[h * 27..(h + 1) * 27].iter().enumerate() {
                    if let Some(item) = slot {
                        items.push(item.native(i)?);
                    }
                }
                tag.insert("Items".into(), Value::List(items));
                col.put_tile(p, tag);
            }
            self.save_transaction(
                staged.values(),
                Some((name, Self::player_bytes(pose, &edited)?)),
            )?;
            self.columns.extend(staged);
            *inv = edited;
        }
        slots.extend_from_slice(&inv.slots[9..]);
        Ok(Some((accepted, slots)))
    }
}
