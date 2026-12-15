pub(crate) mod armor;
pub(crate) mod brewing;
mod click;
mod native;
mod recipe;
use anyhow::{Result, ensure};
pub use click::Click;
use tokio::io::{AsyncRead, AsyncReadExt};

#[derive(Clone, serde::Serialize, serde::Deserialize, Debug, PartialEq)]
pub struct Item {
    pub id: i16,
    #[serde(rename = "Count")]
    pub count: i8,
    #[serde(rename = "Damage")]
    pub damage: i16,
    // Compressed legacy item tag, retained opaquely for the owning player's slot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tag: Option<fastnbt::ByteArray>,
}
fn tagged(id: i16) -> bool {
    matches!(id,256..=259|261|267..=279|283..=286|290..=294|298..=317|346|359)
}
pub fn known_item(id: i16) -> bool {
    matches!(id,1..=124|256..=385|2256..=2266)
}

pub async fn read_item(r: &mut (impl AsyncRead + Unpin)) -> Result<Option<Item>> {
    let id = r.read_i16().await?;
    if id == -1 {
        return Ok(None);
    }
    ensure!(known_item(id), "Unknown 1.2.5 item ID");
    let count = r.read_i8().await?;
    let damage = r.read_i16().await?;
    let tag = if tagged(id) {
        let len = r.read_i16().await?;
        ensure!(len >= -1, "Invalid item tag length");
        if len >= 0 {
            let mut buf = vec![0; len as usize];
            r.read_exact(&mut buf).await?;
            Some(fastnbt::ByteArray::new(
                buf.into_iter().map(|b| b as i8).collect(),
            ))
        } else {
            None
        }
    } else {
        None
    };
    Ok(Some(Item {
        id,
        count,
        damage,
        tag,
    }))
}

impl Item {
    pub(crate) fn tool_wear_limit(&self) -> Option<i16> {
        Some(match self.id {
            268..=271 | 290 => 59,
            272..=275 | 291 => 131,
            256..=258 | 267 | 292 => 250,
            276..=279 | 293 => 1561,
            283..=286 | 294 => 32,
            359 => 238,
            _ => return None,
        })
    }

    pub fn block(&self) -> Option<(u8, u8)> {
        if self.count <= 0 {
            return None;
        }
        let block = match self.id {
            323 => 63,
            324 => 64,
            354 => 92,
            355 => 26,
            356 => 93,
            379 => 117,
            380 => 118,
            330 => 71,
            331 => 55,
            338 => 83,
            1..=124 => self.id as u8,
            _ => return None,
        };
        Some((
            block,
            if matches!(block, 25 | 84 | 85 | 97 | 101 | 102 | 113 | 118) {
                0
            } else if block == 18 {
                4 | (self.damage as u8 & 3)
            } else {
                self.damage as u8 & 15
            },
        ))
    }
}

pub fn write_slot(out: &mut Vec<u8>, item: Option<&Item>) {
    if let Some(item) = item {
        out.extend(item.id.to_be_bytes());
        out.push(item.count as u8);
        out.extend(item.damage.to_be_bytes());
        if tagged(item.id) {
            if let Some(tag) = &item.tag {
                out.extend((tag.len() as i16).to_be_bytes());
                out.extend(tag.iter().map(|&b| b as u8));
            } else {
                out.extend((-1i16).to_be_bytes());
            }
        }
    } else {
        out.extend((-1i16).to_be_bytes());
    }
}
pub fn window_slot(window: u8, slot: i16, item: Option<&Item>) -> Vec<u8> {
    let mut out = vec![0x67, window];
    out.extend(slot.to_be_bytes());
    write_slot(&mut out, item);
    out
}
pub fn slot_packet(slot: i16, item: Option<&Item>) -> Vec<u8> {
    window_slot(0, slot, item)
}

pub fn window_items(window: u8, slots: &[Option<Item>]) -> Vec<u8> {
    let mut out = vec![0x68, window];
    out.extend((slots.len() as i16).to_be_bytes());
    for item in slots {
        write_slot(&mut out, item.as_ref());
    }
    out
}

#[derive(Clone)]
pub struct PlayerState {
    // Opaque, per-player storage extensions never affect protocol or permissions.
    pub(crate) extra: std::sync::Arc<std::collections::HashMap<String, fastnbt::Value>>,
    pub dimension: crate::world::Dimension,
    pub flying: bool,
    pub bed_spawn: Option<crate::world::BlockPos>,
    pub life: crate::play::Life,
    pub(crate) effects: Vec<crate::play::Effect>,
    pub slots: Vec<Option<Item>>,
    pub cursor: Option<Item>,
    pub bench: Vec<Option<Item>>,
    pub drop_cursor_on_close: bool,
    pub enchant_item: Option<Item>,
    pub enchant_costs: [i16; 3],
}
impl PlayerState {
    pub fn empty() -> Self {
        Self {
            slots: vec![None; 45],
            cursor: None,
            bench: vec![None; 9],
            drop_cursor_on_close: false,
            enchant_item: None,
            enchant_costs: [0; 3],
            bed_spawn: None,
            extra: Default::default(),
            dimension: Default::default(),
            flying: false,
            life: Default::default(),
            effects: Vec::new(),
        }
    }
    pub(crate) fn after_death(&self) -> Self {
        Self {
            bed_spawn: self.bed_spawn,
            extra: self.extra.clone(),
            ..Self::empty()
        }
    }
    pub fn starter() -> Self {
        let mut slots = vec![None; 45];
        for (i, id) in [1, 2, 3, 4, 5].into_iter().enumerate() {
            slots[36 + i] = Some(Item {
                id,
                count: 64,
                damage: 0,
                tag: None,
            });
        }
        Self {
            slots,
            cursor: None,
            bench: vec![None; 9],
            drop_cursor_on_close: false,
            enchant_item: None,
            enchant_costs: [0; 3],
            bed_spawn: None,
            extra: Default::default(),
            dimension: Default::default(),
            flying: false,
            life: Default::default(),
            effects: Vec::new(),
        }
    }
    pub fn cursor_packet(&self) -> Vec<u8> {
        window_slot(255, -1, self.cursor.as_ref())
    }
    pub fn packets(&self) -> Vec<u8> {
        self.slots
            .iter()
            .enumerate()
            .flat_map(|(i, item)| slot_packet(i as i16, item.as_ref()))
            .collect()
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct SavedSlot {
    #[serde(rename = "Slot")]
    index: u8,
    #[serde(flatten)]
    item: Item,
}
impl PlayerState {
    pub fn bench_records(&self) -> Vec<SavedSlot> {
        self.bench
            .iter()
            .enumerate()
            .filter_map(|(index, item)| {
                item.clone().map(|item| SavedSlot {
                    index: index as u8,
                    item,
                })
            })
            .collect()
    }
    pub fn restore_bench(&mut self, records: Vec<SavedSlot>) -> Result<()> {
        for row in records {
            let n = usize::from(row.index);
            ensure!(
                n < 9 && self.bench[n].is_none(),
                "invalid stored table grid"
            );
            self.bench[n] = Some(row.item);
        }
        Ok(())
    }
    pub fn records(&self) -> Vec<SavedSlot> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(i, slot)| {
                slot.clone().map(|item| SavedSlot {
                    index: i as u8,
                    item,
                })
            })
            .collect()
    }
    pub fn restore(slots: Option<Vec<SavedSlot>>) -> Result<Self> {
        let Some(records) = slots else {
            return Ok(Self::starter());
        };
        ensure!(records.len() <= 45, "invalid saved inventory");
        let mut slots = vec![None; 45];
        for record in records {
            let index = usize::from(record.index);
            ensure!(index < 45 && slots[index].is_none(), "invalid saved slot");
            slots[index] = Some(record.item);
        }
        Ok(Self {
            slots,
            cursor: None,
            bench: vec![None; 9],
            drop_cursor_on_close: false,
            enchant_item: None,
            enchant_costs: [0; 3],
            bed_spawn: None,
            extra: Default::default(),
            dimension: Default::default(),
            flying: false,
            life: Default::default(),
            effects: Vec::new(),
        })
    }
}
