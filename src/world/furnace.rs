//! Loaded furnace tile entities use the period input, fuel and output slot order.
use super::{
    BlockPos, Column, Tags, World,
    chest::{Container, contents, write_contents},
    interaction::Updates,
};
use crate::inventory::Item;
use anyhow::Result;
use fastnbt::Value;

pub fn smelt(input: i16) -> Option<Item> {
    let (id, damage) = match input {
        4 => (1, 0),
        12 => (20, 0),
        14 => (266, 0),
        15 => (265, 0),
        16 => (263, 0),
        17 => (263, 1),
        21 => (351, 4),
        56 => (264, 0),
        73 => (331, 0),
        81 => (351, 2),
        319 => (320, 0),
        337 => (336, 0),
        349 => (350, 0),
        363 => (364, 0),
        365 => (366, 0),
        _ => return None,
    };
    Some(Item::new(id, 1, damage))
}
pub fn fuel(id: i16) -> i16 {
    match id {
        263 => 1600,
        // The original burns wooden block IDs, including signs and doors
        // supplied as blocks. Their ordinary inventory items do not burn.
        5 | 17 | 25 | 47 | 53 | 54 | 58 | 63 | 64 | 68 | 72 | 84 | 85 | 96 | 107 => 300,
        6 | 280 => 100,
        369 => 2400,
        327 => 20000,
        _ => 0,
    }
}

impl Column {
    /// Original saves omit window property 2. Derive it once on load from
    /// the fuel still in slot 1, even when BurnTime is zero or exceeds it.
    pub(super) fn restore_furnace_totals(&mut self) {
        let Some(Value::List(tiles)) = self.extra.get_mut("TileEntities") else {
            return;
        };
        for tile in tiles {
            if let Value::Compound(t) = tile
                && matches!(t.get("id"),Some(Value::String(id)) if id=="Furnace")
                && !t.contains_key("KousakaBurnTotal")
                && let Ok(slots) = contents(t, 3)
                && let Some(item) = &slots[1]
                && fuel(item.id) > 0
            {
                t.insert("KousakaBurnTotal".into(), Value::Short(fuel(item.id)));
            }
        }
    }
}

fn progress(tag: &Tags) -> [i16; 3] {
    ["CookTime", "BurnTime", "KousakaBurnTotal"].map(|key| match tag.get(key) {
        Some(Value::Short(v)) => (*v).max(0),
        _ => 0,
    })
}
fn consume(slot: &mut Option<Item>) {
    if let Some(s) = slot {
        s.count -= 1;
        if s.count <= 0 {
            *slot = None;
        }
    }
}
impl World {
    pub fn furnace_progress(&self, p: BlockPos) -> Option<[i16; 3]> {
        self.columns.get(&p.column())?.level.tile(p).map(progress)
    }
    pub fn loaded_stations(&self) -> Vec<Container> {
        let mut positions = Vec::new();
        for (&col, chunk) in &self.columns {
            let Some(Value::List(tiles)) = chunk.level.extra.get("TileEntities") else {
                continue;
            };
            for v in tiles {
                if let Value::Compound(t) = v
                    && let Some(Value::String(id)) = t.get("id")
                    && let (Some(Value::Int(x)), Some(Value::Int(y)), Some(Value::Int(z))) =
                        (t.get("x"), t.get("y"), t.get("z"))
                    && let Ok(y) = u8::try_from(*y)
                {
                    let pos = BlockPos { x: *x, y, z: *z };
                    if pos.column() == col {
                        match id.as_str() {
                            "Furnace" => positions.push(Container::Furnace(pos)),
                            "Cauldron" => positions.push(Container::Brewing(pos)),
                            _ => (),
                        }
                    }
                }
            }
        }
        positions
    }
    pub fn heat_furnace(&mut self, p: BlockPos, ticks: u32) -> Result<Option<Updates>> {
        let key = p.column();
        if !self.contains(p) {
            return Ok(None);
        }
        let (block, meta) = self.block(p);
        if !matches!(block, 61 | 62) {
            return Ok(None);
        }
        let Some(tile) = self.columns[&key].level.tile(p) else {
            return Ok(None);
        };
        let initial = progress(tile);
        let [mut cook, mut burn, mut total] = initial;
        let mut slots = contents(tile, 3)?;
        if burn == 0 && cook == 0 && (slots[0].is_none() || slots[1].is_none()) && block == 61 {
            return Ok(None);
        }
        let mut changed_items = false;
        for _ in 0..ticks {
            burn = (burn - 1).max(0);
            let product = slots[0].as_ref().and_then(|s| smelt(s.id)).filter(|item| {
                slots[2]
                    .as_ref()
                    .is_none_or(|s| s.compatible(item) && s.count < 64)
            });
            if burn == 0
                && product.is_some()
                && let Some(item) = slots[1].as_ref()
            {
                let duration = fuel(item.id);
                if duration > 0 {
                    total = duration;
                    burn = duration;
                    // The 1.2.5 furnace consumes the lava bucket itself.
                    consume(&mut slots[1]);
                    changed_items = true;
                }
            }
            if let Some(output) = product
                && burn > 0
            {
                cook = cook.saturating_add(1);
                if cook >= 200 {
                    cook = 0;
                    consume(&mut slots[0]);
                    if let Some(s) = &mut slots[2] {
                        s.count += 1;
                    } else {
                        slots[2] = Some(output);
                    }
                    changed_items = true;
                }
            } else {
                cook = 0;
            }
        }
        let id = if burn > 0 { 62 } else { 61 };
        if initial == [cook, burn, total] && !changed_items && block == id {
            return Ok(None);
        }
        let mut tag = tile.clone();
        for (key, value) in ["CookTime", "BurnTime", "KousakaBurnTotal"]
            .into_iter()
            .zip([cook, burn, total])
        {
            tag.insert(key.into(), Value::Short(value));
        }
        write_contents(&mut tag, &slots)?;
        if id != block {
            return Ok(Some(self.change_furnace(p, id as u8, meta, tag)?));
        }
        let mut chunk = self.columns[&key].clone();
        chunk.level.put_tile(p, tag);
        self.save_batch([&chunk])?;
        self.columns.insert(key, chunk);
        Ok(Some(Updates::default()))
    }
}

#[cfg(test)]
impl World {
    /// Stage native furnace contents and remaining burn time with no custom tags.
    pub(crate) fn fixture_furnace(
        &mut self,
        p: BlockPos,
        slots: [Option<Item>; 3],
        burn: i16,
    ) -> Result<()> {
        self.fixture_blocks(&[(p, if burn > 0 { 62 } else { 61 }, 2)])?;
        let mut chunk = self.columns[&p.column()].clone();
        let mut tile = chunk.level.tile(p).unwrap().clone();
        write_contents(&mut tile, &slots)?;
        tile.insert("BurnTime".into(), Value::Short(burn));
        tile.remove("KousakaBurnTotal");
        chunk.level.put_tile(p, tile);
        self.save_batch([&chunk])?;
        self.columns.insert(p.column(), chunk);
        Ok(())
    }
}
