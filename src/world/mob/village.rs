//! Follow a villager's current route through a wooden door and shut it behind them.
mod census;
mod clearance;
mod defense;
mod family;
mod guardian;
mod patrol;
mod roses;
mod shelter;
mod waves;
use super::{BlockPos, Mob, MobEvents, World, combat::cell};
use crate::{
    protocol::world_effect,
    world::interaction::{Change, Effects},
};
use anyhow::Result;
use fastnbt::Value;
pub(in crate::world) use roses::Rose;
pub(in crate::world) use shelter::Shelter;
pub(in crate::world) use waves::Sieges;

/// Place an adult villager. World::index_mobs assigns the runtime ID.
pub(in crate::world) fn resident(p: BlockPos, profession: i32) -> Value {
    let species = super::SPECIES
        .iter()
        .find(|s| s.0 == 120)
        .expect("villager species");
    let mut fields = super::tag(
        [f64::from(p.x) + 0.5, f64::from(p.y), f64::from(p.z) + 0.5],
        0,
        species,
    );
    fields.remove("KousakaRuntimeId");
    fields.insert("Profession".into(), Value::Int(profession));
    Value::Compound(fields)
}

#[derive(Clone, Copy)]
pub(in crate::world) struct Passage {
    base: BlockPos,
    open: u8,
    hinge: u8,
    until: i64,
    exit: [f64; 3],
}

impl Passage {
    pub(super) fn waypoint(&self, pos: [f64; 3]) -> [f64; 3] {
        // A villager fills most of the clear width. Walking diagonally at
        // the far cell can pin its flank against the open door panel.
        let axis = if self.open & 1 == 0 { 0 } else { 2 };
        let lateral = 2 - axis;
        let mut goal = self.exit;
        if (pos[lateral] - goal[lateral]).abs() > 0.01 {
            goal[axis] = pos[axis];
        }
        goal
    }
}

impl World {
    pub(super) fn passage_ahead(
        &self,
        mob: &Mob,
        [dx, dz]: [f64; 2],
        clock: i64,
    ) -> Option<Passage> {
        // A seated villager can face a nearby entrance without using it.
        if self.carries_mob(mob.id) {
            return None;
        }
        let axis = if dx.abs() > dz.abs() { 0 } else { 2 };
        let direction = if axis == 0 { dx.signum() } else { dz.signum() };
        let mut ahead = mob.pos;
        ahead[axis] += direction;
        let base = cell(ahead)?;
        let (64, lower @ 0..=7) = self.block(base) else {
            return None;
        };
        if usize::from(lower & 1) * 2 != axis {
            return None;
        }
        let (64, hinge @ 8..=9) = self.block(base.adjacent(1)?) else {
            return None;
        };
        let mut exit = [
            f64::from(base.x) + 0.5,
            f64::from(base.y),
            f64::from(base.z) + 0.5,
        ];
        if (mob.pos[axis] - exit[axis]).abs() > 1.1 {
            return None;
        }
        exit[axis] += direction;
        if !self.can_stand(mob, exit[0], exit[1], exit[2]) {
            return None;
        }
        Some(Passage {
            base,
            open: lower | 4,
            hinge,
            until: clock + 20,
            exit,
        })
    }

    fn swing_door(&mut self, base: BlockPos, meta: u8, out: &mut MobEvents) -> Result<()> {
        let updates = self.commit_blocks(&[Change::new(base, 64, meta)], Effects::default())?;
        // Both reference peers received the sound at the upper block.
        if let Some(top) = base.adjacent(1) {
            out.packets.push((top.column(), world_effect(top, 1003, 0)));
        }
        out.packets.extend(updates.changes);
        out.records.extend(updates.records);
        Ok(())
    }

    pub(super) fn begin_passage(
        &mut self,
        id: i32,
        door: Passage,
        out: &mut MobEvents,
    ) -> Result<()> {
        // Crossing an already-open door schedules only the closing sound.
        if self.block(door.base).1 != door.open {
            self.swing_door(door.base, door.open, out)?;
        }
        self.village_passages.insert(id, door);
        Ok(())
    }

    pub(super) fn close_passages(&mut self, clock: i64, out: &mut MobEvents) -> Result<()> {
        if self.village_passages.is_empty() {
            return Ok(());
        }
        let mut due = Vec::new();
        for (&id, &door) in &self.village_passages {
            let intact = self.block(door.base) == (64, door.open)
                && door
                    .base
                    .adjacent(1)
                    .is_some_and(|top| self.block(top) == (64, door.hinge));
            if !intact || clock >= door.until {
                due.push((id, door, intact));
            }
        }
        for (id, door, intact) in due {
            self.village_passages.remove(&id);
            if intact && !self.village_passages.values().any(|p| p.base == door.base) {
                self.swing_door(door.base, door.open & !4, out)?;
            }
        }
        Ok(())
    }
}
