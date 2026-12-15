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

// Cache just the next straight segment. The next decision after a turn can
// account for blocks placed by players and changes in the owner's position.
pub(in crate::world) struct PetPath {
    owner: [f64; 3],
    waypoint: Option<[f64; 3]>,
    planned: i64,
}

impl World {
    pub(super) fn pet_waypoint(
        &mut self,
        pet: &Mob,
        owner: [f64; 3],
        clock: i64,
    ) -> Option<[f64; 3]> {
        if distance(pet.pos, owner) <= 3. || owner[1] != pet.pos[1] {
            self.pet_paths.remove(&pet.id);
            return None;
        }
        if let Some(path) = self.pet_paths.get(&pet.id)
            && (0..10).contains(&(clock - path.planned))
            && distance(path.owner, owner) < 1.
            && path
                .waypoint
                .is_none_or(|p| distance(pet.pos, p) > 0.05 && distance(pet.pos, p) < 17.)
        {
            return path.waypoint;
        }
        let waypoint = self
            .walk_waypoint(pet, owner)
            .filter(|point| *point != owner);
        self.pet_paths.insert(
            pet.id,
            PetPath {
                owner,
                waypoint,
                planned: clock,
            },
        );
        waypoint
    }

    /// Return the target if directly reachable, a safe intermediate
    /// waypoint around an obstacle, or None when no route is found.
    pub(super) fn walk_waypoint(&self, walker: &Mob, destination: [f64; 3]) -> Option<[f64; 3]> {
        use std::{
            cmp::Reverse,
            collections::{BinaryHeap, HashMap},
        };
        let [x, y, z] = walker.pos;
        // Sweep the walker's footprint, including the inside of each turn.
        // Actual motion still goes through ground_step on every tick.
        let clear = |[tx, ty, tz]: [f64; 3]| {
            if ty != y {
                return false;
            }
            let n = ((tx - x).hypot(tz - z) * 5.).ceil() as i32;
            (1..=n).all(|i| {
                let f = f64::from(i) / f64::from(n);
                self.can_stand(walker, x + (tx - x) * f, y, z + (tz - z) * f)
            })
        };
        if clear(destination) {
            return Some(destination);
        }
        let cell = |[x, h, z]: [f64; 3]| (x.floor() as i32, z.floor() as i32, (h - y) as i32);
        let center = |(x, z, dy): (i32, i32, i32)| {
            [f64::from(x) + 0.5, y + f64::from(dy), f64::from(z) + 0.5]
        };
        let rises: &[i32] = if walker.kind == 120 {
            &[0, 1, -1]
        } else {
            &[0]
        };
        let start = cell(walker.pos);
        let goal = cell(destination);
        let mut open = BinaryHeap::from([Reverse((0, 0, start))]);
        let mut paths = HashMap::from([(start, (0, start))]);
        // Bound the cost of an inaccessible destination in a populated area.
        for _ in 0..128 {
            let Reverse((_, _, mut at)) = open.pop()?;
            if at == goal {
                while at != start {
                    // Keep elevation changes as individual cardinal steps.
                    if clear(center(at)) || (at.2 != 0 && paths[&at].1 == start) {
                        return Some(center(at));
                    }
                    at = paths[&at].1;
                }
                return None;
            }
            let cost = paths[&at].0 + 1;
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                for &rise in rises {
                    let next = (at.0 + dx, at.1 + dz, at.2 + rise);
                    if !(-1..=1).contains(&next.2)
                        || paths.get(&next).is_some_and(|&(best, _)| best <= cost)
                    {
                        continue;
                    }
                    let [nx, ny, nz] = center(next);
                    if !self.can_stand(walker, nx, ny, nz) {
                        continue;
                    }
                    if rise != 0 {
                        // Crossing a step needs an extra block of headroom
                        // over the lower side in both directions.
                        let lower = if rise > 0 { at } else { next };
                        let Some(head) = super::combat::cell(center(lower))
                            .and_then(|p| p.adjacent(1))
                            .and_then(|p| p.adjacent(1))
                        else {
                            continue;
                        };
                        if self.any_collision_box(head, |_, _| true) {
                            continue;
                        }
                    }
                    let h = (next.0 - goal.0).abs() + (next.1 - goal.1).abs();
                    paths.insert(next, (cost, at));
                    open.push(Reverse((cost + h, h, next)));
                }
            }
        }
        None
    }
}
