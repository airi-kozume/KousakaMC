//! Look for a sheltered entrance at the villager's current level.
use super::{BlockPos, Mob, World, cell};
use crate::world::Dimension;

fn center(p: BlockPos) -> [f64; 3] {
    [f64::from(p.x) + 0.5, f64::from(p.y), f64::from(p.z) + 0.5]
}

impl World {
    fn nearby_entrance(&self, mob: &Mob, feet: BlockPos) -> Option<(BlockPos, u8)> {
        let (cx, cz) = feet.column();
        let mut nearest = None;
        let mut best = 16 * 16 + 1;
        // Search only the nine loaded floor slices. An inaccessible entrance
        // must not hide an accessible one farther down the same street.
        for x in cx - 1..=cx + 1 {
            for z in cz - 1..=cz + 1 {
                let Some(section) = self
                    .columns
                    .get(&(x, z))
                    .and_then(|c| c.level.sections.iter().find(|s| s.y == feet.section()))
                else {
                    continue;
                };
                let offset = usize::from(feet.y % 16) * 256;
                for (index, &id) in section.blocks[offset..offset + 256].iter().enumerate() {
                    if id != 64 {
                        continue;
                    }
                    let door = BlockPos {
                        x: x * 16 + (index % 16) as i32,
                        y: feet.y,
                        z: z * 16 + (index / 16) as i32,
                    };
                    let d = (feet.x - door.x).pow(2) + (feet.z - door.z).pow(2);
                    if d >= best {
                        continue;
                    }
                    let Some(face) = self.inside_face(door) else {
                        continue;
                    };
                    let outer = center(door.adjacent(face ^ 1)?);
                    let inner = center(door.adjacent(face)?);
                    if !self.sees(mob, outer)
                        || !self.can_stand(mob, outer[0], outer[1], outer[2])
                        || !self.can_stand(mob, inner[0], inner[1], inner[2])
                    {
                        continue;
                    }
                    nearest = Some((door, face));
                    best = d;
                }
            }
        }
        nearest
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
        if self.dimension != Dimension::Overworld
            || (!self.weather.raining() && !(12540..23460).contains(&day.rem_euclid(24000)))
        {
            self.village_shelter.remove(&mob.id);
            return None;
        }
        let feet = cell(mob.pos)?;
        let shaded = self.columns.get(&feet.column())?.level.height_map[feet.index() % 256]
            > i32::from(feet.y);
        let (door, face) = if let Some(&(p, dir, _)) = self.village_shelter.get(&mob.id) {
            if self.inside_face(p) != Some(dir) {
                self.village_shelter.remove(&mob.id);
                return None;
            }
            (p, dir)
        } else {
            // Stagger searches so dusk doesn't scan every villager on one tick.
            if shaded || (clock + i64::from(mob.id)).rem_euclid(32) >= i64::from(ticks) {
                return None;
            }
            let (p, dir) = self.nearby_entrance(mob, feet)?;
            self.village_shelter.insert(mob.id, (p, dir, clock + 200));
            (p, dir)
        };
        let inside = door.adjacent(face)?;
        if feet == inside && shaded {
            return Some(mob.pos);
        }
        // First line up just outside. The normal passage action takes over
        // on the final step, including opening and closing the wooden door.
        let outer = door.adjacent(face ^ 1)?;
        if feet == outer || feet == door || feet == inside {
            Some(center(inside))
        } else {
            Some(center(outer))
        }
    }
}

#[cfg(test)]
mod profile {
    use super::*;
    use crate::world::mob::{MobPlayer, SPECIES, tag};
    use anyhow::Result;
    use fastnbt::Value;
    use std::time::Instant;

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
