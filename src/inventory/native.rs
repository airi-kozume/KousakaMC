use super::Item;
use anyhow::{Context, Result, ensure};
use fastnbt::Value;
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use std::{
    collections::HashMap,
    io::{Read, Write},
};

impl Item {
    fn unpack_tag(&self) -> Result<Option<Value>> {
        let Some(raw) = &self.tag else {
            return Ok(None);
        };
        let bytes: Vec<_> = raw.iter().map(|&b| b as u8).collect();
        let mut data = Vec::new();
        GzDecoder::new(&bytes[..])
            .take(1024 * 1024 + 1)
            .read_to_end(&mut data)?;
        ensure!(data.len() <= 1024 * 1024, "oversized item tag");
        let tag = fastnbt::from_bytes::<Value>(&data)?;
        ensure!(matches!(tag, Value::Compound(_)), "invalid item tag");
        Ok(Some(tag))
    }
    pub(crate) fn enchantment(&self, id: i16) -> i16 {
        self.enchantment_levels([id])[0]
    }
    pub(crate) fn enchantment_levels<const N: usize>(&self, ids: [i16; N]) -> [i16; N] {
        let mut levels = [0; N];
        let Ok(Some(Value::Compound(tag))) = self.unpack_tag() else {
            return levels;
        };
        let Some(Value::List(entries)) = tag.get("ench") else {
            return levels;
        };
        for entry in entries {
            if let Value::Compound(row) = entry
                && let (Some(Value::Short(id)), Some(Value::Short(lvl))) =
                    (row.get("id"), row.get("lvl"))
                && let Some(index) = ids.iter().position(|key| key == id)
                && levels[index] == 0
            {
                levels[index] = (*lvl).clamp(0, 255);
            }
        }
        levels
    }
    pub fn matches(&self, other: &Self) -> bool {
        self.count == other.count && self.compatible(other)
    }
    pub(super) fn tags_equal(&self, other: &Self) -> bool {
        self.tag == other.tag
            || matches!((self.unpack_tag(),other.unpack_tag()),(Ok(Some(a)),Ok(Some(b))) if a==b)
    }
    pub fn from_native(value: &Value) -> Result<(usize, Self)> {
        let Value::Compound(tags) = value else {
            anyhow::bail!("invalid stored item");
        };
        let index = usize::try_from(
            tags.get("Slot")
                .and_then(Value::as_i64)
                .context("missing slot")?,
        )?;
        Ok((index, Self::from_stack(tags)?))
    }
    pub fn from_stack(tags: &HashMap<String, Value>) -> Result<Self> {
        let get = |k: &str| {
            tags.get(k)
                .and_then(Value::as_i64)
                .context("missing item field")
        };
        let mut item = Self::new(
            i16::try_from(get("id")?)?,
            i8::try_from(get("Count")?)?,
            i16::try_from(get("Damage")?)?,
        );
        ensure!(item.count > 0, "invalid item count");
        if let Some(tag) = tags.get("tag") {
            let mut gz = GzEncoder::new(Vec::new(), Compression::fast());
            gz.write_all(&fastnbt::to_bytes(tag)?)?;
            let bytes = gz.finish()?;
            ensure!(
                bytes.len() <= i16::MAX as usize,
                "tag too large for legacy slot"
            );
            item.tag = Some(fastnbt::ByteArray::new(
                bytes.into_iter().map(|b| b as i8).collect(),
            ));
        }
        Ok(item)
    }
    pub fn native(&self, slot: usize) -> Result<Value> {
        let mut tags = self.native_stack()?;
        tags.insert("Slot".into(), Value::Byte(slot as i8));
        Ok(Value::Compound(tags))
    }
    pub fn native_stack(&self) -> Result<HashMap<String, Value>> {
        let mut t = HashMap::from([
            ("id".into(), Value::Short(self.id)),
            ("Damage".into(), Value::Short(self.damage)),
            ("Count".into(), Value::Byte(self.count)),
        ]);
        if let Some(tag) = self.unpack_tag()? {
            t.insert("tag".into(), tag);
        }
        Ok(t)
    }
}
