//! Courtship in villages with spare shelter. No food, beds or trading.
use super::{Mob, World, cell};
use crate::world::{
    mob::{MobPlayer, SPECIES, combat::distance, tag},
    random::Draw,
};
use anyhow::Result;
use fastnbt::Value;

impl World {
    #[cfg(test)]
    pub(crate) fn has_village_pair(&self) -> bool {
        !self.villager_pairs.is_empty()
    }
    fn room_for_child(&self, parent: &Mob, mobs: &[Mob]) -> bool {
        cell(parent.pos)
            .and_then(|p| self.census(p, mobs))
            .is_some_and(|c| c.villagers < c.homes * 35 / 100)
    }

    pub(crate) fn village_families(
        &mut self,
        mobs: &[Mob],
        players: &[MobPlayer],
        ticks: u32,
        clock: i64,
        seed: u64,
    ) -> Result<()> {
        let mut rng = Draw(seed);
        let adults: Vec<_> = mobs
            .iter()
            .filter(|m| {
                m.kind == 120
                    && m.age == 0
                    && m.health > 0
                    && !m.fire
                    && players.iter().any(|p| distance(m.pos, p.pos) < 56.)
            })
            .collect();
        let active = |id: i32| adults.iter().copied().find(|m| m.id == id);
        let threatened = |w: &World, m: &Mob| {
            mobs.iter().any(|z| {
                z.kind == 54 && z.health > 0 && distance(z.pos, m.pos) < 12. && w.sees(m, z.pos)
            })
        };
        if !self.villager_pairs.is_empty() {
            let pairs: Vec<_> = self
                .villager_pairs
                .iter()
                .filter(|(id, (other, _))| *id < other)
                .map(|(&id, &(other, until))| (id, other, until))
                .collect();
            for (id, other, until) in pairs {
                let pair = active(id)
                    .zip(active(other))
                    .filter(|(a, b)| !threatened(self, a) && !threatened(self, b));
                if pair.is_some() && clock < until {
                    continue;
                }
                self.villager_pairs.remove(&id);
                self.villager_pairs.remove(&other);
                let Some((a, b)) = pair else {
                    continue;
                };
                // Recheck the doors after a player has had time to alter the village.
                if distance(a.pos, b.pos) > 1.5
                    || !self.sees(a, b.pos)
                    || !self.room_for_child(a, mobs)
                {
                    continue;
                }
                let (Some((key, index, _)), Some((mate_key, mate_index, _))) =
                    (self.locate_mob(id), self.locate_mob(other))
                else {
                    continue;
                };
                let species = SPECIES.iter().find(|s| s.0 == 120).unwrap();
                let mut child = tag(a.pos, self.mob_id(120), species);
                child.insert("Age".into(), Value::Int(-24000));
                child.insert("Profession".into(), Value::Int(rng.next(5)));
                // Recount after each birth, so simultaneous pairs cannot exceed capacity.
                return self.commit_birth([(key, index), (mate_key, mate_index)], child);
            }
        }
        // The search interval is an estimate. Only the selected pair needs a census.
        let n = adults.len() as i32;
        if n < 2 || rng.next(1200) >= n.saturating_mul(ticks.min(1200) as i32) {
            return Ok(());
        }
        let a = adults[rng.next(n) as usize];
        if self.villager_pairs.contains_key(&a.id) || threatened(self, a) {
            return Ok(());
        }
        let b = adults
            .iter()
            .copied()
            .filter(|b| {
                b.id != a.id
                    && !self.villager_pairs.contains_key(&b.id)
                    && distance(a.pos, b.pos) < 8.
                    && self.sees(a, b.pos)
                    && !threatened(self, b)
            })
            .min_by(|u, v| distance(a.pos, u.pos).total_cmp(&distance(a.pos, v.pos)));
        if let Some(b) = b
            && self.room_for_child(a, mobs)
        {
            self.villager_pairs.insert(a.id, (b.id, clock + 300));
            self.villager_pairs.insert(b.id, (a.id, clock + 300));
        }
        Ok(())
    }
}
