//! Ignition, extinguishing and bounded fire propagation on native TileTicks.
use super::{
    BlockPos, Interaction, World,
    interaction::{Change, Effects, Updates},
};
use crate::{inventory::PlayerState, play::Pose};
use anyhow::Result;
use std::collections::{BTreeMap, BTreeSet};

// Relative odds estimated from reference trials. A fuel's chance of being
// consumed differs from its ability to sustain flames in neighboring air.
fn combustion(id: u16) -> Option<(i32, i32)> {
    Some(match id {
        5 | 53 | 85 => (15, 14),
        17 => (60, 14),
        18 | 35 | 106 => (5, 8),
        31 | 46 => (3, 9),
        47 => (15, 6),
        _ => return None,
    })
}

fn neighbors(p: BlockPos) -> impl Iterator<Item = BlockPos> {
    (0..6).filter_map(move |face| p.adjacent(face))
}

fn supported(p: BlockPos, block: impl Fn(BlockPos) -> u16) -> bool {
    p.adjacent(0)
        .is_some_and(|q| super::interaction::supports_door(block(q)))
        || neighbors(p).any(|q| combustion(block(q)).is_some())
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
        supported(p, |q| self.block(q).0)
    }
    pub(crate) fn ignite(
        &mut self,
        action: &Interaction,
        pose: &Pose,
        name: &str,
        inv: &mut PlayerState,
        slot: usize,
    ) -> Result<Option<Updates>> {
        let charge = match inv.slots[slot].as_ref().map(|item| item.id) {
            Some(385) => true,
            Some(259) => false,
            _ => return Ok(None),
        };
        if !action.in_reach {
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
        if !charge && self.block(action.target).0 == 46 {
            let mut changes = vec![Change::new(action.target, 0, 0)];
            let mut effects = Effects::default();
            effects.primed.push((action.target, 80));
            self.update_attachments(&mut changes);
            self.update_power(&mut changes, &mut effects)?;
            return Ok(Some(self.commit_blocks(&changes, effects)?));
        }
        let lights = self.block(p).0 == 0 && self.supported_flame(p);
        // Java spends a charge even against an occupied face. Flint
        // and steel only takes wear when this action lights a flame.
        let mut effects = Effects::default();
        if !self.creative && (charge || lights) {
            let item = inv.slots[slot].as_mut().unwrap();
            if charge {
                item.count -= 1;
                if item.count == 0 {
                    inv.slots[slot] = None;
                }
            } else {
                item.damage = item.damage.saturating_add(1);
                if item.damage > 64 {
                    inv.slots[slot] = None;
                }
            }
            if !lights {
                self.save_player(name, pose, inv)?;
            } else {
                effects.player = Some((name, Self::player_bytes(pose, inv)?));
            }
        }
        if !lights {
            return Ok(Some(Updates::default()));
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

    /// A random tick on settled lava can start a fire in air one or two
    /// blocks above the pool. Sample a short rising path, stopping at a lid
    /// or an unloaded boundary. Let the flame consume the fuel on later ticks.
    pub(super) fn lava_ignition(
        &self,
        p: BlockPos,
        rng: &mut super::random::Draw,
        changes: &mut Vec<Change>,
    ) {
        let mut cell = p;
        for step in 0..2 {
            let Some(x) = cell.x.checked_add(rng.next(3) - 1) else {
                return;
            };
            let Some(z) = cell.z.checked_add(rng.next(3) - 1) else {
                return;
            };
            let Some(y) = cell.y.checked_add(1) else {
                return;
            };
            cell = BlockPos { x, y, z };
            if !self.contains(cell) || self.planned(changes, cell).0 != 0 {
                return;
            }
            // Lava can light the air on a wooden work surface even though
            // ordinary flame never consumes these blocks.
            let wooden_top = cell
                .adjacent(0)
                .is_some_and(|q| matches!(self.planned(changes, q).0, 25 | 58 | 84));
            if wooden_top
                || neighbors(cell).any(|q| combustion(self.planned(changes, q).0).is_some())
            {
                changes.push(Change::new(cell, 51, 0));
                return;
            }
            if step == 0 && rng.next(3) != 0 {
                return;
            }
        }
    }

    fn rain_reaches_fire(&self, p: BlockPos) -> bool {
        self.rained_on(p)
            || (2..6)
                .filter_map(|f| p.adjacent(f))
                .any(|q| self.rained_on(q))
    }

    /// Plan one generation only. Newly lit cells wait for their own scheduled
    /// tick. Never load new terrain to find fuel.
    fn spread_flame(
        &mut self,
        p: BlockPos,
        age: u8,
        burned: &mut BTreeMap<BlockPos, Option<u8>>,
        sparks: &mut BTreeMap<BlockPos, u8>,
    ) {
        for q in neighbors(p) {
            let Some((odds, _)) = combustion(self.block(q).0) else {
                continue;
            };
            if burned.contains_key(&q) || self.fire_rng.next(odds) != 0 {
                continue;
            }
            let replacement = (self.fire_rng.next(10 + i32::from(age)) < 5 && !self.rained_on(q))
                .then(|| (age + self.fire_rng.next(3) as u8 / 2).min(15));
            burned.insert(q, replacement);
        }
        // Air beside fuel can catch without first consuming its supporting
        // block. Favor cells at the flame's height over higher ones.
        for dx in -1..=1 {
            for dz in -1..=1 {
                for dy in -1..=4 {
                    let Some(y) = p.y.checked_add_signed(dy) else {
                        continue;
                    };
                    let Some(x) = p.x.checked_add(dx) else {
                        continue;
                    };
                    let Some(z) = p.z.checked_add(dz) else {
                        continue;
                    };
                    let q = BlockPos { x, y, z };
                    if !self.contains(q) || self.block(q).0 != 0 || sparks.contains_key(&q) {
                        continue;
                    }
                    let Some(odds) = neighbors(q)
                        .filter_map(|n| combustion(self.block(n).0).map(|(_, odds)| odds))
                        .min()
                    else {
                        continue;
                    };
                    let odds = (odds + i32::from(age)) * i32::from(dy.max(1));
                    if !self.rain_reaches_fire(q) && self.fire_rng.next(odds) == 0 {
                        sparks.insert(q, (age + self.fire_rng.next(3) as u8 / 2).min(15));
                    }
                }
            }
        }
    }

    pub(crate) fn fire_ticks(&mut self, elapsed: i32, spread: bool) -> Result<Updates> {
        let mut changes = Vec::new();
        let mut burned = BTreeMap::new();
        let mut sparks = BTreeMap::new();
        let mut effects = Effects::default();
        for (p, _) in self.due_ticks(elapsed, |id| id == 51).into_iter().take(256) {
            let (id, age) = self.block(p);
            let eternal = p.adjacent(0).is_some_and(|q| self.block(q).0 == 87);
            let (cx, cz) = p.column();
            let active = spread
                && self
                    .subscriptions
                    .values()
                    .any(|&((x, z), r)| (x - cx).abs() <= r && (z - cz).abs() <= r);
            let fueled = neighbors(p).any(|q| combustion(self.block(q).0).is_some());
            let expired = if spread {
                age >= 4 && !fueled
            } else {
                age >= 12
            };
            if id == 51
                && !eternal
                && (!self.supported_flame(p) || self.rain_reaches_fire(p) || expired)
            {
                changes.push(Change::new(p, 0, 0));
                continue;
            }
            if id == 51 && active {
                self.spread_flame(p, age, &mut burned, &mut sparks);
            }
            if !spread && id == 51 && !eternal {
                // Keep the original fixed lifetime for existing installations.
                changes.push(Change::new(p, 51, age + 1));
                continue;
            }
            let level = &mut self.columns.get_mut(&p.column()).unwrap().level;
            let mut delay = 35;
            if spread && id == 51 {
                // Fresh column snapshots and saves expose the age. Observers
                // already in range receive no metadata-only block updates.
                if age < 15 && self.fire_rng.next(3) == 0 {
                    level.set(p, 51, age + 1);
                }
                delay = 30 + self.fire_rng.next(10);
            }
            level.set_tick(p, (id == 51).then_some((51, delay)), |i| i == 51);
            self.dirty_timers.insert(p.column());
        }
        if !burned.is_empty() {
            // When a plank under the flame or wool over it burns, both
            // disappear together unless another block supports the fire.
            let remains = |p| {
                if burned.contains_key(&p) {
                    0
                } else {
                    self.block(p).0
                }
            };
            let detached: BTreeSet<_> = burned
                .keys()
                .copied()
                .flat_map(neighbors)
                .filter(|&p| self.block(p).0 == 51 && !supported(p, remains))
                .collect();
            changes.retain(|c| !detached.contains(&c.pos));
            changes.extend(detached.into_iter().map(|p| Change::new(p, 0, 0)));

            // Treat a consumed support as removed even when fire replaces it.
            // Adjacent torches, beds, plates and wire must lose their support.
            let first = changes.len();
            for &q in burned.keys() {
                changes.push(Change::new(q, 0, 0));
                if self.block(q).0 == 46 {
                    effects.primed.push((q, 80));
                }
            }
            self.update_attachments(&mut changes);
            for (c, age) in changes[first..].iter_mut().zip(burned.values()) {
                if let Some(age) = age {
                    *c = Change::new(c.pos, 51, *age);
                }
            }
        }
        for (p, age) in sparks {
            if neighbors(p)
                .any(|q| !burned.contains_key(&q) && combustion(self.block(q).0).is_some())
            {
                changes.push(Change::new(p, 51, age));
            }
        }
        if changes.is_empty() {
            return Ok(Updates::default());
        }
        if !burned.is_empty() {
            self.update_power(&mut changes, &mut effects)?;
        }
        self.commit_blocks(&changes, effects)
    }
}
