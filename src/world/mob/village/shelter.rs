//! Look for a sheltered entrance within one block of the villager's elevation.
use super::{BlockPos, Mob, Passage, World, cell};
use crate::world::Dimension;

fn center(p: BlockPos) -> [f64; 3] {
    [f64::from(p.x) + 0.5, f64::from(p.y), f64::from(p.z) + 0.5]
}

#[derive(Clone, Copy)]
pub(in crate::world) struct Shelter {
    door: BlockPos,
    face: u8,
    waypoint: [f64; 3],
    recheck: i64,
    pub(in crate::world::mob) until: i64,
}

impl World {
    pub(super) fn shelter_night(&self, day: i64) -> bool {
        self.dimension == Dimension::Overworld && (12540..23460).contains(&day.rem_euclid(24000))
    }

    // Idle villagers still wander inside. They avoid opening an exit to the
    // street at night, even if first loaded under the roof.
    pub(in crate::world::mob) fn leaving_shelter(&self, passage: Passage, day: i64) -> bool {
        self.shelter_night(day)
            && self
                .inside_face(passage.base)
                .is_some_and(|face| passage.base.adjacent(face ^ 1) == cell(passage.exit))
    }

    fn nearby_entrance(
        &self,
        mob: &Mob,
        feet: BlockPos,
        clock: i64,
        under_eaves: bool,
    ) -> Option<Shelter> {
        let (cx, cz) = feet.column();
        let mut candidates = Vec::new();
        // Check three floor slices per loaded column. An inaccessible entrance
        // must not hide an accessible one farther down the same street.
        for x in cx - 1..=cx + 1 {
            for z in cz - 1..=cz + 1 {
                for y in feet.y.saturating_sub(1)..=feet.y.saturating_add(1) {
                    let Some(section) = self
                        .columns
                        .get(&(x, z))
                        .and_then(|c| c.level.sections.iter().find(|s| s.y == (y / 16) as i8))
                    else {
                        continue;
                    };
                    let offset = usize::from(y % 16) * 256;
                    for (index, &id) in section.blocks[offset..offset + 256].iter().enumerate() {
                        if id != 64 {
                            continue;
                        }
                        let door = BlockPos {
                            x: x * 16 + (index % 16) as i32,
                            y,
                            z: z * 16 + (index / 16) as i32,
                        };
                        let d = (feet.x - door.x).pow(2) + (feet.z - door.z).pow(2);
                        if d > 16 * 16 {
                            continue;
                        }
                        let Some(face) = self.inside_face(door) else {
                            continue;
                        };
                        if under_eaves {
                            // A short approach across a street, from outside
                            // the entrance. Keep indoor wanderers in their room.
                            let outside = door.adjacent(face ^ 1)?;
                            if d > 36
                                || (feet.x - door.x) * (outside.x - door.x)
                                    + (feet.z - door.z) * (outside.z - door.z)
                                    <= 0
                            {
                                continue;
                            }
                        }
                        candidates.push((d, door, face));
                    }
                }
            }
        }
        candidates.sort_by_key(|c| c.0);
        for (_, door, face) in candidates.into_iter().take(3) {
            let outer = center(door.adjacent(face ^ 1)?);
            let inner = center(door.adjacent(face)?);
            if self.can_stand(mob, outer[0], outer[1], outer[2])
                && self.can_stand(mob, inner[0], inner[1], inner[2])
                && let Some(waypoint) = self.walk_waypoint(mob, outer)
            {
                return Some(Shelter {
                    door,
                    face,
                    waypoint,
                    recheck: clock + 32,
                    until: clock + 240,
                });
            }
        }
        None
    }

    pub(in crate::world::mob) fn shelter_goal(
        &mut self,
        mob: &Mob,
        day: i64,
        clock: i64,
        ticks: u32,
    ) -> Option<[f64; 3]> {
        if self.carries_mob(mob.id) {
            self.village_shelter.remove(&mob.id);
            return None;
        }
        // The reference's desert villagers also head inside during rain.
        let night = self.shelter_night(day);
        if !(night || self.dimension == Dimension::Overworld && self.weather.raining()) {
            self.village_shelter.remove(&mob.id);
            return None;
        }
        let feet = cell(mob.pos)?;
        let shaded = self.columns.get(&feet.column())?.level.height_map[feet.index() % 256]
            > i32::from(feet.y);
        let mut route = if let Some(route) = self.village_shelter.get(&mob.id).copied() {
            if self.inside_face(route.door) != Some(route.face) {
                self.village_shelter.remove(&mob.id);
                return None;
            }
            route
        } else {
            if (clock + i64::from(mob.id)).rem_euclid(32) >= i64::from(ticks) {
                return None;
            }
            // A roof can overhang the street opposite the intended door.
            if shaded
                && !(night
                    && (2..=5).any(|side| {
                        feet.adjacent(side).is_some_and(|p| {
                            let [x, y, z] = center(p);
                            self.columns.get(&p.column()).is_some_and(|col| {
                                col.level.height_map[p.index() % 256] <= i32::from(p.y)
                            }) && self.can_stand(mob, x, y, z)
                        })
                    }))
            {
                return None;
            }
            self.nearby_entrance(mob, feet, clock, shaded)?
        };
        let inside = route.door.adjacent(route.face)?;
        if feet == inside && shaded {
            // Daytime rain prompts shelter seeking, but residents can wander
            // outside again once they have completed their crossing.
            if !night {
                self.village_shelter.remove(&mob.id);
            }
            return Some(mob.pos);
        }
        let outer = route.door.adjacent(route.face ^ 1)?;
        let goal = if feet == outer || feet == route.door || feet == inside {
            center(inside)
        } else {
            let reached =
                (mob.pos[0] - route.waypoint[0]).hypot(mob.pos[2] - route.waypoint[2]) <= 0.05;
            if reached || clock >= route.recheck {
                let Some(next) = self.walk_waypoint(mob, center(outer)) else {
                    self.village_shelter.remove(&mob.id);
                    return None;
                };
                route.waypoint = next;
                route.recheck = clock + 32;
            }
            route.waypoint
        };
        self.village_shelter.insert(mob.id, route);
        Some(goal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::mob::{MobPlayer, SPECIES, tag};
    use anyhow::Result;
    use fastnbt::Value;
    use std::time::Instant;

    #[test]
    fn overhang_next_to_an_exposed_street_is_not_an_indoor_destination() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut w = World::open(dir.path())?;
        let at = |x, y, z| BlockPos { x, y, z };
        let mut blocks = vec![(at(6, 4, 6), 64, 1), (at(6, 5, 6), 64, 8)];
        for x in 2..=10 {
            for z in 1..=5 {
                blocks.push((at(x, 7, z), 1, 0));
            }
            blocks.push((at(x, 7, 8), 1, 0));
            for y in [4, 5] {
                blocks.push((at(x, y, 9), 1, 0));
            }
        }
        w.fixture_blocks(&blocks)?;
        let species = SPECIES.iter().find(|s| s.0 == 120).unwrap();
        let m = Mob::from_tag(&tag(center(at(4, 4, 8)), 1, species)).unwrap();
        let clock = 32 - i64::from(m.id);
        assert!(w.shelter_goal(&m, 6000, clock, 1).is_none());
        assert_eq!(
            w.shelter_goal(&m, 15000, clock, 1),
            Some(center(at(6, 4, 7)))
        );
        w.village_shelter.clear();
        // A transparent obstruction leaves the sky sample open but
        // removes the only walkable exposed cell next to this resident.
        w.fixture_blocks(&[(at(4, 4, 7), 20, 0), (at(4, 5, 7), 20, 0)])?;
        assert!(w.shelter_goal(&m, 15000, clock, 1).is_none());
        Ok(())
    }

    #[test]
    fn idle_villager_can_open_exit_again_at_dawn() -> Result<()> {
        use crate::world::mob::brain::Action;
        let dir = tempfile::tempdir()?;
        let mut w = World::open(dir.path())?;
        let at = |y, z| BlockPos { x: 6, y, z };
        w.fixture_blocks(&[(at(4, 6), 64, 1), (at(5, 6), 64, 8), (at(7, 5), 1, 0)])?;
        let species = SPECIES.iter().find(|s| s.0 == 120).unwrap();
        let m = Mob::from_tag(&tag(center(at(4, 5)), 1, species)).unwrap();
        // Fix the same outward wander phase on either side of dawn.
        let clock = (32 - i64::from(m.id)) * 100;
        let before = w.decide(&m, &[], &[], 23459, clock, 1);
        assert!(before.action.is_none());
        assert_eq!(before.pos, m.pos);
        let after = w.decide(&m, &[], &[], 23460, clock + 1, 1);
        assert!(matches!(after.action, Some(Action::Pass(_))));
        Ok(())
    }

    #[test]
    #[ignore = "manual release timing including native door commits"]
    fn profile_dusk_with_eight_views_and_sixty_four_residents() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut w = World::open(dir.path())?;
        let pos = |x, y, z| BlockPos { x, y, z };
        let mut blocks = vec![];
        let mut players = vec![];
        for x in 0..128 {
            for z in 1..=5 {
                blocks.push((pos(x, 6, z), 1, 0));
            }
            if x % 4 == 1 {
                blocks.push((pos(x, 4, 6), 64, 1));
                blocks.push((pos(x, 5, 6), 64, 8));
            } else {
                blocks.push((pos(x, 4, 6), 1, 0));
                blocks.push((pos(x, 5, 6), 1, 0));
            }
        }
        w.fixture_blocks(&blocks)?;
        for x in 0..8 {
            w.view(x + 1, (x, 0), 2, &Default::default())?;
            players.push(MobPlayer {
                id: x + 1,
                name: format!("Visitor{x}"),
                pos: [f64::from(x * 16) + 8.5, 4., 15.5],
                look: [0.; 2],
                held: 0,
            });
        }
        let species = SPECIES.iter().find(|s| s.0 == 120).unwrap();
        for x in (1..128).step_by(2) {
            let p = pos(x, 4, 11);
            let data = tag(center(p), w.mob_id(120), species);
            let mob = Mob::from_tag(&data).unwrap();
            w.columns
                .get_mut(&p.column())
                .unwrap()
                .level
                .entities()?
                .push(Value::Compound(data));
            w.record_birth(p.column(), mob);
        }
        assert_eq!(w.loaded_mobs().count(), 64);
        let mut durations = vec![];
        for clock in 1..=240 {
            let now = Instant::now();
            w.step_mobs(1, &players, clock, 12700 + clock)?;
            durations.push(now.elapsed());
        }
        durations.sort_unstable();
        let sheltered = w.loaded_mobs().filter(|m| m.pos[2] < 6.).count();
        eprintln!(
            "240 mob steps, 64 villagers, 8 players, {sheltered} sheltered. Median {:?}, p95 {:?}, p99 {:?}, max {:?}.",
            durations[119], durations[227], durations[237], durations[239]
        );
        assert!(sheltered >= 32);
        Ok(())
    }
}
