//! A villager can alert nearby natural defenders to the actual assailant.
use super::{Mob, World, cell, census::close};

impl World {
    pub(in crate::world::mob) fn defend_villager(&mut self, victim: &Mob, name: &str) {
        let Some(anchor) = cell(victim.pos) else {
            return;
        };
        let guards: Vec<_> = self
            .loaded_mobs()
            .filter(|m| m.kind == 99 && m.variant == 0 && m.health > 0)
            .filter_map(|m| Some((m.id, cell(m.pos)?)))
            .filter(|(_, p)| close(*p, anchor, 32))
            .collect();
        if guards.is_empty() {
            return;
        }
        // Only a home known to this resident qualifies. Use its pre-hit
        // position and health, even when the saved blow proved fatal.
        let Some(village) = self.census(anchor, std::slice::from_ref(victim)) else {
            return;
        };
        for (id, pos) in guards {
            if close(pos, village.center, 32) {
                self.iron_opponents.insert(id, name.to_owned());
            }
        }
    }
}
