//! Following an adult of the same species or a tame animal’s owner.
use super::{Mob, World, combat::distance};

#[derive(Clone, Copy)]
pub(in crate::world) struct YoungPath {
    parent: i32,
    destination: [f64; 3],
    planned: i64,
}

impl World {
    pub(super) fn follow_adult(
        &mut self,
        child: &Mob,
        herd: &[Mob],
        clock: i64,
    ) -> Option<(i32, [f64; 3])> {
        if child.age >= 0 || self.reacting_mobs.contains_key(&child.id) {
            self.young_paths.remove(&child.id);
            return None;
        }
        let parent = herd
            .iter()
            .filter(|adult| {
                if adult.kind != child.kind || adult.health <= 0 || adult.age < 0 {
                    return false;
                }
                let a = adult.half_size();
                let c = child.half_size();
                // The original calf starts at a gap of 8.89, but not 8.91:
                // its search footprint uses the full species width, even young.
                (adult.pos[0] - child.pos[0]).abs() < 8. + 2. * a[0]
                    && (adult.pos[2] - child.pos[2]).abs() < 8. + 2. * a[2]
                    && adult.pos[1] < child.pos[1] + 2. * c[1] + 4.
                    && adult.pos[1] + 2. * a[1] > child.pos[1] - 4.
            })
            .min_by(|a, b| {
                distance(child.pos, a.pos)
                    .total_cmp(&distance(child.pos, b.pos))
                    .then(a.id.cmp(&b.id))
            });
        let Some(parent) = parent else {
            self.young_paths.remove(&child.id);
            return None;
        };
        if distance(child.pos, parent.pos) >= 3. {
            let route = self.young_paths.entry(child.id).or_insert(YoungPath {
                parent: parent.id,
                destination: parent.pos,
                planned: clock,
            });
            if route.parent != parent.id || clock - route.planned >= 10 {
                *route = YoungPath {
                    parent: parent.id,
                    destination: parent.pos,
                    planned: clock,
                };
            }
        }
        // The observed approach continues along the last route after the gap
        // becomes smaller than three blocks; it does not stop dead at that line.
        let route = self.young_paths.get(&child.id).copied()?;
        if route.parent != parent.id || distance(child.pos, route.destination) <= 1.05 {
            self.young_paths.remove(&child.id);
            return None;
        }
        Some((parent.id, route.destination))
    }
}

impl World {
    /// Return a fallback position only when the pet cannot walk to its owner.
    pub(super) fn pet_fallback(&self, pet: &Mob, owner: [f64; 3]) -> Option<[f64; 3]> {
        let gap = distance(pet.pos, owner);
        if gap <= 3. || !(1.0..254.).contains(&owner[1]) {
            return None;
        }
        // On level ground the original walks at sixteen blocks, but a
        // two-high enclosure forces a teleport already at twelve.
        if gap <= 16. {
            let [x, y, z] = pet.pos.map(f64::floor);
            if [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)]
                .into_iter()
                .any(|(dx, dz)| {
                    [0., 1., -1.]
                        .into_iter()
                        .any(|dy| self.can_stand(pet, x + dx + 0.5, y + dy, z + dz + 0.5))
                })
            {
                return None;
            }
        }
        if gap < 12. {
            return Some(pet.pos);
        }
        let [x, y, z] = owner.map(f64::floor);
        for dx in -2i32..=2 {
            for dz in -2i32..=2 {
                if dx.abs().max(dz.abs()) != 2 {
                    continue;
                }
                let feet = super::BlockPos {
                    x: x as i32 + dx,
                    y: y as u8,
                    z: z as i32 + dz,
                };
                let pos = [feet.x as f64 + 0.5, y, feet.z as f64 + 0.5];
                if self.contains(feet)
                    && super::opacity(self.block(feet.adjacent(0)?).0) == 15
                    && self.block(feet).0 == 0
                    && self.block(feet.adjacent(1)?).0 == 0
                    && self.can_stand(pet, pos[0], y, pos[2])
                {
                    return Some(pos);
                }
            }
        }
        Some(pet.pos)
    }
}
