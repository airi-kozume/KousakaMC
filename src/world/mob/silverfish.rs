//! Commit a hiding mob with its new host, or a broken host with its occupant.
use super::{BlockPos, MobEvents, World};
use crate::world::interaction::{Change, Effects};
use anyhow::Result;

impl World {
    pub(super) fn hide_silverfish(
        &mut self,
        feet: BlockPos,
        index: usize,
        ticks: u32,
        out: &mut MobEvents,
    ) -> Result<bool> {
        for _ in 0..ticks.min(40) {
            if self.colony_rng.next(10) != 0 {
                continue;
            }
            let Some(host) = feet.adjacent(self.colony_rng.next(6) as u8) else {
                continue;
            };
            if !self.contains(host) {
                continue;
            }
            let data = match self.block(host).0 {
                1 => 0,
                4 => 1,
                98 => 2,
                _ => continue,
            };
            let mut effects = Effects::default();
            effects.remove_entity = Some((feet.column(), index));
            let updates = self.commit_blocks(&[Change::new(host, 97, data)], effects)?;
            out.packets.extend(updates.changes);
            return Ok(true);
        }
        Ok(false)
    }

    pub(super) fn call_colony(&mut self, feet: BlockPos, out: &mut MobEvents) -> Result<()> {
        // Visit nearby offsets first. The observed alarm can stop after one
        // release or continue through multiple occupied blocks in a tick.
        fn offsets(n: i32) -> impl Iterator<Item = i32> {
            std::iter::once(0).chain((1..=n).flat_map(|d| [d, -d]))
        }
        for dy in offsets(5) {
            let Ok(y) = u8::try_from(i32::from(feet.y) + dy) else {
                continue;
            };
            for dx in offsets(10) {
                for dz in offsets(10) {
                    let p = BlockPos {
                        x: feet.x + dx,
                        y,
                        z: feet.z + dz,
                    };
                    if !self.contains(p) || self.block(p).0 != 97 {
                        continue;
                    }
                    let mut effects = Effects::default();
                    effects.new_mob = Some(self.hatch_silverfish(p));
                    let mut changes = vec![Change::new(p, 0, 0)];
                    self.update_attachments(&mut changes);
                    self.update_power(&mut changes, &mut effects)?;
                    let updates = self.commit_blocks(&changes, effects)?;
                    out.packets.extend(updates.changes);
                    if self.colony_rng.next(2) == 0 {
                        return Ok(());
                    }
                }
            }
        }
        Ok(())
    }
}
