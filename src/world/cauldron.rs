//! Placed water cauldrons use block metadata. They are separate from the
//! brewing stand tile entity whose historical save name is also Cauldron.
use super::{
    BlockPos, Updates, World,
    interaction::{Change, Effects},
};
use crate::{
    inventory::{Item, PlayerState, window_items},
    play::Pose,
};
use anyhow::Result;

impl World {
    pub(crate) fn use_cauldron(
        &mut self,
        p: BlockPos,
        level: u8,
        pose: &Pose,
        name: &str,
        inv: &mut PlayerState,
        slot: usize,
    ) -> Result<Updates> {
        let mut state = inv.clone();
        let mut effects = Effects::default();
        let next = match state.slots[slot].as_ref().map(|s| s.id) {
            Some(326) if level < 3 => {
                if !self.creative {
                    state.slots[slot] = Some(Item::new(325, 1, 0));
                }
                3
            }
            Some(374) if (1..=3).contains(&level) => {
                // The original finds room for the water bottle before using
                // the empty one, including the last bottle in Creative.
                let water = Item::new(373, 1, 0);
                if state.collect(&water) == 0 {
                    effects.drops.push((p, water));
                }
                let empty = state.slots[slot].as_mut().unwrap();
                empty.count -= 1;
                if empty.count <= 0 {
                    state.slots[slot] = None;
                }
                level - 1
            }
            _ => return Ok(Updates::default()),
        };
        effects.player = Some((name, Self::player_bytes(pose, &state)?));
        let mut updates = self.commit_blocks(&[Change::new(p, 118, next)], effects)?;
        if next < level {
            updates.correction.extend(window_items(0, &state.slots));
        }
        *inv = state;
        Ok(updates)
    }
}
