//! Protocol 29 stores the pitch in a Music tile. Power edges and sounds are transient.
use super::{BlockPos, Tags, World};
use anyhow::Result;
use fastnbt::Value;

pub(super) fn tile(p: BlockPos) -> Tags {
    Tags::from([
        ("id".into(), Value::String("Music".into())),
        ("x".into(), Value::Int(p.x)),
        ("y".into(), Value::Int(p.y.into())),
        ("z".into(), Value::Int(p.z)),
        ("note".into(), Value::Byte(0)),
    ])
}

fn pitch(tag: Option<&Tags>) -> u8 {
    tag.and_then(|t| t.get("note")?.as_i64())
        .unwrap_or(0)
        .clamp(0, 24) as u8
}

fn instrument(below: u16) -> u8 {
    match below {
        1
        | 4
        | 7
        | 14..=16
        | 21..=24
        | 43..=45
        | 48
        | 49
        | 52
        | 56
        | 61
        | 62
        | 67
        | 70
        | 73
        | 74
        | 87
        | 98
        | 108
        | 109
        | 112..=114
        | 116
        | 121 => 1,
        12 | 13 | 88 => 2,
        20 | 89 | 102 => 3,
        5 | 17 | 25 | 47 | 53 | 54 | 58 | 63 | 64 | 68 | 72 | 84 | 85 | 96 | 107 => 4,
        _ => 0,
    }
}

impl World {
    pub(crate) fn tune_note(&mut self, p: BlockPos) -> Result<()> {
        let mut chunk = self.columns[&p.column()].clone();
        let mut tag = chunk.level.tile(p).cloned().unwrap_or_else(|| tile(p));
        let next = (pitch(Some(&tag)) + 1) % 25;
        tag.insert("note".into(), Value::Byte(next as i8));
        chunk.level.put_tile(p, tag);
        self.save_batch([&chunk])?;
        self.columns.insert(p.column(), chunk);
        self.revision += 1;
        self.play_note(p);
        Ok(())
    }

    pub(super) fn note_power(&mut self, p: BlockPos, powered: bool) {
        if !powered {
            self.powered_notes.remove(&p);
        } else if self.powered_notes.insert(p) {
            self.play_note(p);
        }
    }

    pub(crate) fn play_note(&mut self, p: BlockPos) {
        if p.adjacent(1).is_some_and(|q| self.block(q).0 != 0) {
            return;
        }
        let below = p.adjacent(0).map_or(0, |q| self.block(q).0);
        let note = pitch(self.columns[&p.column()].level.tile(p));
        self.pending_notes.push((p, instrument(below), note));
    }

    pub(crate) fn take_notes(&mut self) -> Vec<(BlockPos, u8, u8)> {
        std::mem::take(&mut self.pending_notes)
    }
}
