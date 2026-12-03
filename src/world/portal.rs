//! Complete an inward-facing frame ring as an atomic multi-column edit.
use super::{
    BlockPos, Interaction, Tags, World,
    interaction::{Change, Effects, Updates},
    terrain::frame,
};
use crate::{inventory::PlayerState, play::Pose};
use anyhow::Result;
use fastnbt::Value;

pub(super) fn tile(p: BlockPos) -> Tags {
    Tags::from([
        ("id".into(), Value::String("Airportal".into())),
        ("x".into(), Value::Int(p.x)),
        ("y".into(), Value::Int(p.y.into())),
        ("z".into(), Value::Int(p.z)),
    ])
}
fn around(p: BlockPos, dx: i32, dz: i32) -> BlockPos {
    BlockPos {
        x: p.x + dx,
        z: p.z + dz,
        ..p
    }
}
fn ring() -> impl Iterator<Item = (i32, i32, u8)> {
    (-2..=2).flat_map(|dx| (-2..=2).filter_map(move |dz| frame(dx, dz).map(|m| (dx, dz, m))))
}
impl World {
    pub(crate) fn insert_eye(
        &mut self,
        action: &Interaction,
        pose: &Pose,
        name: &str,
        inv: &mut PlayerState,
        slot: usize,
    ) -> Result<Option<Updates>> {
        if !action.in_reach
            || action.face.is_none()
            || inv.slots[slot].as_ref().is_none_or(|i| i.id != 381)
        {
            return Ok(None);
        }
        let p = action.target;
        let (id, meta) = self.block(p);
        if id != 120 {
            return Ok(None);
        }
        if meta & 4 != 0 {
            return Ok(Some(Updates::default()));
        }
        for dx in [-4, 4] {
            for dz in [-4, 4] {
                self.load(around(p, dx, dz).column())?;
            }
        }
        let mut changes = vec![Change::new(p, 120, meta | 4)];
        for (dx, dz, _) in ring().filter(|&(_, _, m)| m == meta & 3) {
            let center = around(p, -dx, -dz);
            if ring().all(|(x, z, m)| {
                let q = around(center, x, z);
                q == p || self.block(q) == (120, m | 4)
            }) {
                for x in -1..=1 {
                    for z in -1..=1 {
                        changes.push(Change::new(around(center, x, z), 119, 0));
                    }
                }
                break;
            }
        }
        let mut effects = Effects::default();
        if !self.creative {
            let held = inv.slots[slot].as_mut().unwrap();
            held.count -= 1;
            if held.count == 0 {
                inv.slots[slot] = None;
            }
            effects.player = Some((name, Self::player_bytes(pose, inv)?));
        }
        Ok(Some(self.commit_blocks(&changes, effects)?))
    }
}
