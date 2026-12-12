//! A closed wooden door can interrupt a zombie already in pursuit.
use super::{
    BlockPos, Item, Mob, MobEvents, MobPlayer, World,
    brain::{Action, Decision},
    combat::{cell, distance},
};
use crate::{
    protocol::world_effect,
    world::{interaction::Effects, mining},
};
use anyhow::Result;

pub(in crate::world) struct Chase {
    target: i32,
    upper: Option<BlockPos>,
    elapsed: u32,
}

impl World {
    pub(super) fn interrupted_chase(
        &self,
        zombie: &Mob,
        players: &[MobPlayer],
        mobs: &[Mob],
    ) -> Option<(i32, [f64; 3], BlockPos)> {
        let target = self.zombie_chases.get(&zombie.id)?.target;
        let pos = players
            .iter()
            .find(|p| !self.creative && p.id == target)
            .map(|p| p.pos)
            .or_else(|| {
                mobs.iter()
                    .find(|m| m.id == target && m.kind == 120 && m.health > 0)
                    .map(|m| m.pos)
            })?;
        if distance(zombie.pos, pos) >= 16. {
            return None;
        }
        // Match the ordinary sight ray, accepting only a single intact,
        // shut wooden door along the route. Never see through a second wall.
        let mut from = zombie.pos;
        from[1] += zombie.half_size()[1] * 1.7;
        let to = [pos[0], pos[1] + 1.3, pos[2]];
        let n = (distance(from, to) * 8.).ceil() as usize;
        let mut door = None;
        for i in 1..n {
            let sample = std::array::from_fn(|a| from[a] + (to[a] - from[a]) * i as f64 / n as f64);
            if self.projectile_blocked(sample) {
                let upper = cell(sample)?;
                if !matches!(self.block(upper), (64, 8..=9))
                    || !matches!(self.block(upper.adjacent(0)?), (64, 0..=3))
                    || door.is_some_and(|p| p != upper)
                {
                    return None;
                }
                door = Some(upper);
            }
        }
        Some((target, pos, door?))
    }

    pub(super) fn zombie_chase(
        &mut self,
        zombie: &Mob,
        target: i32,
        decision: &Decision,
        ticks: u32,
        out: &mut MobEvents,
    ) -> Result<()> {
        let chase = self.zombie_chases.entry(zombie.id).or_insert(Chase {
            target,
            upper: None,
            elapsed: 0,
        });
        let upper = match decision.action {
            Some(Action::Besiege(p))
                if !self.reacting_mobs.contains_key(&zombie.id)
                    && distance(
                        decision.pos,
                        [
                            f64::from(p.x) + 0.5,
                            f64::from(p.y) - 1.,
                            f64::from(p.z) + 0.5,
                        ],
                    ) < 1.5 =>
            {
                p
            }
            _ => {
                *chase = Chase {
                    target,
                    upper: None,
                    elapsed: 0,
                };
                return Ok(());
            }
        };
        if chase.upper != Some(upper) || chase.target != target {
            *chase = Chase {
                target,
                upper: Some(upper),
                elapsed: 0,
            };
        }
        let before = chase.elapsed;
        chase.elapsed = (before + ticks.min(20)).min(240);
        // The reference sends irregular knocks, sometimes on adjacent ticks.
        // A batched update emits at most one sound.
        if chase.elapsed > before
            && (before == 0 || (before..chase.elapsed).any(|_| self.pasture_rng.next(20) == 0))
        {
            out.packets
                .push((upper.column(), world_effect(upper, 1010, 0)));
        }
        if self.difficulty != 3 || chase.elapsed < 240 {
            return Ok(());
        }
        let Some(lower) = upper.adjacent(0) else {
            return Ok(());
        };
        let (64, meta @ 0..=3) = self.block(lower) else {
            return Ok(());
        };
        let mut changes = Vec::new();
        self.remove_block_parts(lower, 64, meta, &mut changes);
        if changes.len() != 2 {
            return Ok(());
        }
        let mut effects = Effects::default();
        effects.drops.push((lower, Item::new(324, 1, 0)));
        self.update_attachments(&mut changes);
        for c in &changes[2..] {
            let (id, data) = self.block(c.pos);
            if let Some(drop) = mining::detached(id, data)? {
                effects.drops.push((c.pos, drop));
            }
        }
        self.update_power(&mut changes, &mut effects)?;
        let updates = self.commit_blocks(&changes, effects)?;
        out.packets.extend(updates.changes);
        out.records.extend(updates.records);
        for (kind, data) in [(1012, 0), (2001, 64)] {
            out.packets
                .push((upper.column(), world_effect(upper, kind, data)));
        }
        Ok(())
    }
}
