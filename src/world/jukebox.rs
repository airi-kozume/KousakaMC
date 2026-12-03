//! Protocol-29 record players store one item ID in their native tile.
use super::{
    BlockPos, Interaction, Tags, Updates, World,
    interaction::{Change, Effects},
};
use crate::{inventory::PlayerState, play::Pose};
use anyhow::Result;
use fastnbt::Value;

pub(super) fn tile(p: BlockPos) -> Tags {
    Tags::from([
        ("id".into(), Value::String("RecordPlayer".into())),
        ("x".into(), Value::Int(p.x)),
        ("y".into(), Value::Int(p.y.into())),
        ("z".into(), Value::Int(p.z)),
        ("Record".into(), Value::Int(0)),
    ])
}
pub(super) fn record(tile: Option<&Tags>) -> Option<i16> {
    let id = i16::try_from(tile?.get("Record")?.as_i64()?).ok()?;
    (2256..=2266).contains(&id).then_some(id)
}

pub(super) fn eject(p: BlockPos) -> Result<([f64; 3], [f64; 3])> {
    let mut rng = super::random::Draw(super::random::seed()?);
    let mut unit = || f64::from(rng.next(65536)) / 65536.;
    let pos = [
        f64::from(p.x) + 0.15 + 0.7 * unit(),
        f64::from(p.y) + 0.65 + 0.7 * unit(),
        f64::from(p.z) + 0.15 + 0.7 * unit(),
    ];
    let velocity = rng.item_toss();
    Ok((pos, velocity))
}

impl World {
    pub(crate) fn use_jukebox(
        &mut self,
        action: &Interaction,
        pose: &Pose,
        name: &str,
        inv: &mut PlayerState,
        slot: usize,
    ) -> Result<Option<Updates>> {
        let p = action.target;
        if !action.in_reach
            || action.face.is_none_or(|f| f >= 6)
            || !self.load(p.column())?
            || self.block(p).0 != 84
        {
            return Ok(None);
        }
        let existing = self.columns[&p.column()].level.tile(p);
        let occupied = self.block(p).1 != 0 || record(existing).is_some();
        let disc = if occupied {
            0
        } else if let Some(item) = inv.slots[slot]
            .as_ref()
            .filter(|i| (2256..=2266).contains(&i.id))
        {
            item.id
        } else {
            return Ok(None);
        };
        let mut tag = existing.cloned().unwrap_or_else(|| tile(p));
        tag.insert("Record".into(), Value::Int(disc.into()));
        let mut effects = Effects::default();
        effects.tile = Some((p, tag));
        if disc != 0 && !self.creative {
            let item = inv.slots[slot].as_mut().unwrap();
            item.count -= 1;
            if item.count == 0 {
                inv.slots[slot] = None;
            }
            effects.player = Some((name, Self::player_bytes(pose, inv)?));
        }
        let mut updates =
            self.commit_blocks(&[Change::new(p, 84, u8::from(disc != 0))], effects)?;
        if disc != 0 {
            updates.records.push((p, disc));
        }
        Ok(Some(updates))
    }
}
