use super::{BlockPos, Column, Tags, World, light::opacity};
use crate::{
    inventory::{Click, Item, PlayerState},
    play::Pose,
};
use anyhow::{Result, ensure};
use fastnbt::Value;
use std::collections::BTreeMap;

#[derive(Clone)]
pub enum Container {
    Chest(Vec<BlockPos>),
    Cart(i32),
    Furnace(BlockPos),
    Dispenser(BlockPos),
    Brewing(BlockPos),
    Workbench(BlockPos),
    Enchant(BlockPos),
}
impl Container {
    pub fn positions(&self) -> &[BlockPos] {
        match self {
            Self::Chest(chest) => chest,
            Self::Cart(_) => &[],
            Self::Dispenser(p)
            | Self::Furnace(p)
            | Self::Brewing(p)
            | Self::Enchant(p)
            | Self::Workbench(p) => std::slice::from_ref(p),
        }
    }
    pub fn slots_per_block(&self) -> usize {
        match self {
            Self::Chest(_) | Self::Cart(_) => 27,
            Self::Furnace(_) => 3,
            Self::Brewing(_) => 4,
            Self::Dispenser(_) | Self::Workbench(_) => 9,
            Self::Enchant(_) => 1,
        }
    }
}

pub(super) fn contents(tag: &Tags, count: usize) -> Result<Vec<Option<Item>>> {
    let mut slots = vec![None; count];
    if let Some(Value::List(items)) = tag.get("Items") {
        for value in items {
            let (index, item) = Item::from_native(value)?;
            ensure!(
                index < count && slots[index].is_none(),
                "invalid container slot"
            );
            slots[index] = Some(item);
        }
    }
    Ok(slots)
}
pub(super) fn write_contents(tag: &mut Tags, slots: &[Option<Item>]) -> Result<()> {
    let items = slots
        .iter()
        .enumerate()
        .filter_map(|(i, s)| s.as_ref().map(|v| v.native(i)))
        .collect::<Result<Vec<_>>>()?;
    tag.insert("Items".into(), Value::List(items));
    Ok(())
}

fn at(tag: &Tags, p: BlockPos) -> bool {
    tag.get("x") == Some(&Value::Int(p.x))
        && tag.get("y") == Some(&Value::Int(p.y.into()))
        && tag.get("z") == Some(&Value::Int(p.z))
}

impl Column {
    pub(super) fn tile(&self, p: BlockPos) -> Option<&Tags> {
        let Value::List(tiles) = self.extra.get("TileEntities")? else {
            return None;
        };
        tiles.iter().find_map(|v| match v {
            Value::Compound(t) if at(t, p) => Some(t),
            _ => None,
        })
    }
    pub(super) fn tile_mut(&mut self, p: BlockPos) -> Option<&mut Tags> {
        let Value::List(tiles) = self.extra.get_mut("TileEntities")? else {
            return None;
        };
        tiles.iter_mut().find_map(|v| match v {
            Value::Compound(t) if at(t, p) => Some(t),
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
    pub(super) fn new_container(&mut self, p: BlockPos, id: &str) {
        let mut t = Tags::from([
            ("id".into(), Value::String(id.into())),
            ("x".into(), Value::Int(p.x)),
            ("y".into(), Value::Int(p.y.into())),
            ("z".into(), Value::Int(p.z)),
        ]);
        if id != "EnchantTable" {
            t.insert("Items".into(), Value::List(vec![]));
        }
        if id == "Cauldron" {
            t.insert("BrewTime".into(), Value::Short(0));
        }
        if id == "Furnace" {
            t.insert("CookTime".into(), Value::Short(0));
            t.insert("BurnTime".into(), Value::Short(0));
        }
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

    pub fn container_items(&mut self, container: &Container) -> Result<Option<Vec<Option<Item>>>> {
        match container {
            Container::Cart(id) => return self.cargo_items(*id),
            Container::Enchant(p) => {
                return Ok((self.load(p.column())? && self.block(*p).0 == 116).then(Vec::new));
            }
            Container::Workbench(p) => {
                return Ok((self.load(p.column())? && self.block(*p).0 == 58).then(Vec::new));
            }
            Container::Chest(chest) if self.chest_halves(chest[0])?.as_deref() != Some(chest) => {
                return Ok(None);
            }
            Container::Dispenser(p) if !self.load(p.column())? || self.block(*p).0 != 23 => {
                return Ok(None);
            }
            Container::Brewing(p) if !self.load(p.column())? || self.block(*p).0 != 117 => {
                return Ok(None);
            }
            Container::Furnace(p)
                if !self.load(p.column())? || !matches!(self.block(*p).0, 61 | 62) =>
            {
                return Ok(None);
            }
            _ => {}
        }
        let count = container.slots_per_block();
        let mut slots = Vec::new();
        for &p in container.positions() {
            if let Some(tag) = self.columns[&p.column()].level.tile(p) {
                slots.extend(contents(tag, count)?);
            } else {
                slots.extend(vec![None; count]);
            }
        }
        Ok(Some(slots))
    }

    pub fn container_click(
        &mut self,
        container: &Container,
        inv: &mut PlayerState,
        click: &Click,
        name: &str,
        pose: &Pose,
    ) -> Result<Option<(bool, Vec<Option<Item>>)>> {
        if let Container::Cart(id) = container
            && !self.cargo_in_reach(*id, pose.pos, false)
        {
            return Ok(None);
        }
        let Some(mut slots) = self.container_items(container)? else {
            return Ok(None);
        };
        if matches!(container, Container::Workbench(_)) {
            let mut state = inv.clone();
            let accepted = state.bench_click(click);
            if accepted {
                if click.slot == 0 && click.predicted.as_ref().is_some_and(|s| s.id == 358) {
                    self.number_maps(inv, &mut state, *pose)?;
                }
                self.save_player(name, pose, &state)?;
                *inv = state;
            }
            return Ok(Some((accepted, inv.bench_contents())));
        }
        if let Container::Enchant(p) = container {
            let mut edited = inv.clone();
            let mut input = [edited.enchant_item.take()];
            let accepted = edited.container_click(&mut input, click, container);
            if accepted {
                edited.drop_cursor_on_close = true;
                edited.enchant_item = input[0].take();
                if edited.enchant_item != inv.enchant_item {
                    edited.enchant_costs = self.enchant_offers(*p, edited.enchant_item.as_ref())?;
                }
                self.save_player(name, pose, &edited)?;
                *inv = edited;
            }
            let mut slots = vec![inv.enchant_item.clone()];
            slots.extend_from_slice(&inv.slots[9..]);
            return Ok(Some((accepted, slots)));
        }
        let count = container.slots_per_block();
        let mut edited = inv.clone();
        let accepted = edited.container_click(&mut slots, click, container);
        if accepted {
            let mut staged = BTreeMap::new();
            if let Container::Cart(id) = container {
                let (key, chunk) = self.stage_cargo(*id, &slots)?;
                staged.insert(key, chunk);
            }
            for (h, &p) in container.positions().iter().enumerate() {
                let key = p.column();
                let col = &mut staged
                    .entry(key)
                    .or_insert_with(|| self.columns[&key].clone())
                    .level;
                if col.tile(p).is_none() {
                    col.new_container(
                        p,
                        match container {
                            Container::Chest(_) => "Chest",
                            Container::Dispenser(_) => "Trap",
                            Container::Furnace(_) => "Furnace",
                            Container::Brewing(_) => "Cauldron",
                            Container::Workbench(_)
                            | Container::Enchant(_)
                            | Container::Cart(_) => unreachable!(),
                        },
                    );
                }
                let mut tag = col.tile(p).unwrap().clone();
                if matches!(container, Container::Brewing(_)) {
                    let old = contents(&tag, 4)?;
                    super::brewing::changed(&mut tag, &old, &slots);
                    col.set(p, 117, super::brewing::bottle_mask(&slots));
                }
                write_contents(&mut tag, &slots[h * count..(h + 1) * count])?;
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
