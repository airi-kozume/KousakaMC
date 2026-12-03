//! Overworld ignition, manual extinguishing and scheduled fire aging.
use super::{
    BlockPos, Interaction, World,
    interaction::{Change, Effects, Updates},
};
use crate::{inventory::PlayerState, play::Pose};
use anyhow::Result;

fn fuel(id: u16) -> bool {
    matches!(
        id,
        5 | 17 | 18 | 31 | 35 | 37 | 38 | 47 | 53 | 85 | 106 | 107
    )
}

impl World {
    pub(super) fn ignite_storm_cell(
        &mut self,
        [x, y, z]: [i32; 3],
        events: &mut super::MobEvents,
    ) -> Result<()> {
        let Ok(y) = u8::try_from(y) else {
            return Ok(());
        };
        let pos = BlockPos { x, y, z };
        if self.load(pos.column())? && self.block(pos).0 == 0 && self.supported_flame(pos) {
            let updates = self.commit_blocks(&[Change::new(pos, 51, 0)], Effects::default())?;
            events.packets.extend(updates.changes);
        }
        Ok(())
    }

    fn supported_flame(&self, p: BlockPos) -> bool {
        p.adjacent(0)
            .is_some_and(|q| super::interaction::supports_door(self.block(q).0))
            || (0..6)
                .filter_map(|f| p.adjacent(f))
                .any(|q| fuel(self.block(q).0))
    }
    pub(crate) fn ignite(
        &mut self,
        action: &Interaction,
        pose: &Pose,
        name: &str,
        inv: &mut PlayerState,
        slot: usize,
    ) -> Result<Option<Updates>> {
        if inv.slots[slot].as_ref().is_none_or(|i| i.id != 259) || !action.in_reach {
            return Ok(None);
        }
        let Some(p) = action.face.and_then(|f| action.target.adjacent(f)) else {
            return Ok(None);
        };
        if !self.load(p.column())?
            || matches!(
                self.block(action.target).0,
                23 | 26 | 54 | 58 | 61 | 62 | 64 | 69 | 77
            )
        {
            return Ok(None);
        }
        if self.block(action.target).0 == 46 {
            let mut changes = vec![Change::new(action.target, 0, 0)];
            let mut effects = Effects::default();
            effects.primed.push((action.target, 80));
            self.update_attachments(&mut changes);
            self.update_power(&mut changes, &mut effects)?;
            return Ok(Some(self.commit_blocks(&changes, effects)?));
        }
        if self.block(p).0 != 0 || !self.supported_flame(p) {
            return Ok(Some(Updates::default()));
        }
        let mut effects = Effects::default();
        if !self.creative {
            let tool = inv.slots[slot].as_mut().unwrap();
            tool.damage = tool.damage.saturating_add(1);
            if tool.damage > 64 {
                inv.slots[slot] = None;
            }
            effects.player = Some((name, Self::player_bytes(pose, inv)?));
        }
        let changes = if let Some(frame) = self.ignite_frame(p)? {
            frame.interior().map(|q| Change::new(q, 90, 0)).collect()
        } else {
            vec![Change::new(p, 51, 0)]
        };
        Ok(Some(self.commit_blocks(&changes, effects)?))
    }
    pub(crate) fn extinguish(&mut self, base: BlockPos, face: u8) -> Result<Option<Updates>> {
        let Some(p) = base.adjacent(face) else {
            return Ok(None);
        };
        if !self.load(p.column())? || self.block(p).0 != 51 {
            return Ok(None);
        }
        let mut updates = self.commit_blocks(&[Change::new(p, 0, 0)], Effects::default())?;
        let (id, m) = self.block(base);
        updates
            .changes
            .push((base.column(), base.packet(id as u8, m)));
        Ok(Some(updates))
    }
    pub(crate) fn fire_ticks(&mut self, elapsed: i32) -> Result<Updates> {
        let mut changes = Vec::new();
        for (p, _) in self.due_ticks(elapsed, |id| id == 51).into_iter().take(256) {
            let (id, age) = self.block(p);
            let eternal = p.adjacent(0).is_some_and(|q| self.block(q).0 == 87);
            if id != 51 || eternal {
                self.columns.get_mut(&p.column()).unwrap().level.set_tick(
                    p,
                    (id == 51 && eternal).then_some((51, 35)),
                    |i| i == 51,
                );
                self.dirty_timers.insert(p.column());
            } else if !self.supported_flame(p) || self.rained_on(p) || age >= 12 {
                changes.push(Change::new(p, 0, 0));
            } else {
                changes.push(Change::new(p, 51, age + 1));
            }
        }
        if changes.is_empty() {
            return Ok(Updates::default());
        }
        self.commit_blocks(&changes, Effects::default())
    }
}
