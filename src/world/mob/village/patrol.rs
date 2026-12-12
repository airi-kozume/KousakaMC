//! Idle iron golems, including player-built golems, move back toward
//! nearby inhabited villages. This does not grant attack privileges.
use super::{BlockPos, Mob, World, cell};
use crate::world::{Dimension, mob::combat::distance};

fn destination(center: BlockPos) -> [f64; 3] {
    [
        f64::from(center.x) + 0.5,
        f64::from(center.y),
        f64::from(center.z) + 0.5,
    ]
}

impl World {
    pub(in crate::world::mob) fn patrol_goal(
        &mut self,
        guard: &Mob,
        mobs: &[Mob],
        clock: i64,
        ticks: u32,
    ) -> Option<[f64; 3]> {
        if self.dimension != Dimension::Overworld {
            return None;
        }
        // Spread the door census over four seconds. Recheck the route
        // against current doors instead of persisting a home in the save.
        if (clock + i64::from(guard.id)).rem_euclid(80) < i64::from(ticks) {
            let old = self.guard_routes.remove(&guard.id);
            let nearest = mobs
                .iter()
                .filter(|m| m.kind == 120 && m.health > 0)
                .map(|m| (m, distance(guard.pos, m.pos)))
                .filter(|(_, d)| *d < 80.)
                .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.id.cmp(&b.0.id)))?;
            let center = self.census(cell(nearest.0.pos)?, mobs)?.center;
            let range = distance(guard.pos, destination(center));
            if range > 64. || (range < 32. && old.is_none_or(|(p, _)| p != center)) {
                return None;
            }
            self.guard_routes.insert(guard.id, (center, clock + 100));
        }
        let goal = destination(self.guard_routes.get(&guard.id)?.0);
        if distance(guard.pos, goal) <= 24. {
            self.guard_routes.remove(&guard.id);
            return None;
        }
        Some(goal)
    }
}
