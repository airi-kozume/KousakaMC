use super::{BlockPos, Column, Tags, World};
use crate::protocol::put_string;
use anyhow::Result;
use fastnbt::Value;

// Glass, posts, plates and even existing signs can support a new sign.
// Torches, track, snow layers and plants failed the same placement trials.
pub(super) fn support(id: u16) -> bool {
    super::interaction::supports_door(id)
        || matches!(
            id,
            18 | 20
                | 30
                | 44
                | 53
                | 63
                | 67
                | 68
                | 70
                | 72
                | 79
                | 85
                | 101
                | 102
                | 108
                | 109
                | 113
                | 114
        )
}

fn sign_tags(p: BlockPos) -> Tags {
    let mut tags = Tags::from([
        ("id".into(), Value::String("Sign".into())),
        ("x".into(), Value::Int(p.x)),
        ("y".into(), Value::Int(p.y.into())),
        ("z".into(), Value::Int(p.z)),
    ]);
    for i in 1..=4 {
        tags.insert(format!("Text{i}"), Value::String(String::new()));
    }
    tags
}
fn sign_packet(tags: &Tags) -> Option<Vec<u8>> {
    let coord = |k| match tags.get(k) {
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    };
    if tags.get("id") != Some(&Value::String("Sign".into())) {
        return None;
    }
    let mut out = vec![0x82];
    out.extend(coord("x")?.to_be_bytes());
    out.extend(i16::try_from(coord("y")?).ok()?.to_be_bytes());
    out.extend(coord("z")?.to_be_bytes());
    for i in 1..=4 {
        let text = match tags.get(&format!("Text{i}")) {
            Some(Value::String(t)) if t.encode_utf16().count() <= 15 => t.as_str(),
            _ => "",
        };
        put_string(&mut out, text);
    }
    Some(out)
}
impl Column {
    pub(super) fn add_sign(&mut self, p: BlockPos) {
        let entities = self
            .extra
            .entry("TileEntities".into())
            .or_insert_with(|| Value::List(vec![]));
        if let Value::List(entities) = entities {
            entities.push(Value::Compound(sign_tags(p)));
        }
    }
    pub(super) fn tile_packets(&self) -> Vec<u8> {
        let mut packets = Vec::new();
        if let Some(Value::List(list)) = self.extra.get("TileEntities") {
            for tag in list {
                if let Value::Compound(t) = tag
                    && let Some(packet) =
                        sign_packet(t).or_else(|| super::mob::spawner::description(self, t))
                {
                    packets.extend(packet);
                }
            }
        }
        packets
    }
}
impl World {
    pub fn write_sign(&mut self, p: BlockPos, lines: [String; 4]) -> Result<Option<Vec<u8>>> {
        if !self.load(p.column())? || !matches!(self.block(p).0, 63 | 68) {
            return Ok(None);
        }
        let mut chunk = self.columns[&p.column()].clone();
        chunk.level.remove_tile_entity(p);
        let mut tags = sign_tags(p);
        for (i, line) in lines.into_iter().enumerate() {
            tags.insert(format!("Text{}", i + 1), Value::String(line));
        }
        let packet = sign_packet(&tags);
        if let Some(Value::List(entities)) = chunk.level.extra.get_mut("TileEntities") {
            entities.push(Value::Compound(tags));
        }
        self.save_batch([&chunk])?;
        self.columns.insert(p.column(), chunk);
        self.revision += 1;
        Ok(packet)
    }
}
