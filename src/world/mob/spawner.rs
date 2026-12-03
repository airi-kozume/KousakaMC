//! Native Anvil cages, their protocol-29 descriptions and proximity-driven spawning.
use super::{Mob, MobPlayer, SPECIES, World, tag};
use crate::world::{BlockPos, Column, Tags, random::Draw};
use anyhow::{Context, Result};
use fastnbt::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(in crate::world) fn tile(p: BlockPos, species: &str) -> Tags {
    Tags::from([
        ("id".into(), Value::String("MobSpawner".into())),
        ("EntityId".into(), Value::String(species.into())),
        ("x".into(), Value::Int(p.x)),
        ("y".into(), Value::Int(p.y.into())),
        ("z".into(), Value::Int(p.z)),
        ("Delay".into(), Value::Short(20)),
    ])
}
fn cage(column: &Column, t: &Tags) -> Option<(BlockPos, &'static (u8, &'static str, i16), i16)> {
    if !matches!(t.get("id"),Some(Value::String(id)) if id=="MobSpawner") {
        return None;
    }
    let coord = |k| t.get(k)?.as_i64().and_then(|n| i32::try_from(n).ok());
    let p = BlockPos {
        x: coord("x")?,
        y: u8::try_from(coord("y")?).ok()?,
        z: coord("z")?,
    };
    if p.column() != (column.x, column.z) || column.read(p).0 != 52 {
        return None;
    }
    let Value::String(name) = t.get("EntityId")? else {
        return None;
    };
    let species = SPECIES.iter().find(|s| s.1 == name)?;
    let delay = t
        .get("Delay")
        .and_then(Value::as_i64)
        .unwrap_or(20)
        .clamp(-1, 32767) as i16;
    Some((p, species, delay))
}
pub(in crate::world) fn description(c: &Column, t: &Tags) -> Option<Vec<u8>> {
    let (p, species, _) = cage(c, t)?;
    let mut out = vec![0x84];
    out.extend(p.x.to_be_bytes());
    out.extend(i16::from(p.y).to_be_bytes());
    out.extend(p.z.to_be_bytes());
    out.push(1);
    out.extend(i32::from(species.0).to_be_bytes());
    out.extend([0; 8]);
    Some(out)
}
impl World {
    pub(crate) fn tick_spawners(
        &mut self,
        players: &[MobPlayer],
        elapsed: u32,
        day: i64,
        animals: bool,
        monsters: bool,
        seed: u64,
    ) -> Result<Vec<(super::Coord, Vec<u8>)>> {
        let mut keys = BTreeSet::new();
        for player in players {
            let cx = (player.pos[0].floor() as i32).div_euclid(16);
            let cz = (player.pos[2].floor() as i32).div_euclid(16);
            for x in cx - 1..=cx + 1 {
                for z in cz - 1..=cz + 1 {
                    keys.insert((x, z));
                }
            }
        }
        let mut active = Vec::new();
        for key in keys {
            let Some(c) = self.columns.get(&key).map(|c| &c.level) else {
                continue;
            };
            if let Some(Value::List(tiles)) = c.extra.get("TileEntities") {
                for tile in tiles {
                    if let Value::Compound(t) = tile
                        && let Some((p, s, delay)) = cage(c, t)
                    {
                        let center = [p.x as f64 + 0.5, p.y as f64 + 0.5, p.z as f64 + 0.5];
                        if players
                            .iter()
                            .any(|a| super::combat::distance(a.pos, center) < 16.)
                        {
                            active.push((p, s, delay));
                        }
                    }
                }
            }
        }
        let mut rng = Draw(seed);
        let mut events = vec![];
        for (p, s, delay) in active {
            let key = p.column();
            let mut remaining = delay
                .saturating_sub(elapsed.min(i16::MAX as u32) as i16)
                .max(0);
            let passive = s.0 == 90;
            let supported = if passive {
                animals
            } else {
                monsters && matches!(s.0, 51 | 52 | 54 | 59 | 60 | 61)
            };
            let mut births = Vec::new();
            let mut staged = BTreeMap::new();
            if delay == -1 {
                remaining = (200 + rng.next(600)) as i16;
            } else if remaining == 0 && supported {
                let center = [p.x as f64 + 0.5, p.y as f64 + 0.5, p.z as f64 + 0.5];
                let nearby = self
                    .loaded_mobs()
                    .filter(|m| {
                        m.kind == s.0
                            && (m.pos[0] - center[0]).abs() < 8.5
                            && (m.pos[2] - center[2]).abs() < 8.5
                            && (m.pos[1] - center[1]).abs() < 4.5
                    })
                    .count();
                for _ in 0..4 {
                    if nearby + births.len() >= 6 {
                        remaining = (200 + rng.next(600)) as i16;
                        break;
                    }
                    let x = p.x + rng.next(5) - rng.next(5);
                    let z = p.z + rng.next(5) - rng.next(5);
                    let Ok(y) = u8::try_from(i32::from(p.y) + rng.next(3) - 1) else {
                        continue;
                    };
                    let foot = BlockPos { x, y, z };
                    let Some(c) = self.columns.get(&foot.column()) else {
                        continue;
                    };
                    let light = c.level.brightness(foot, day);
                    if self.block(foot).0 != 0
                        || if passive {
                            light < 9 || foot.adjacent(0).is_none_or(|q| self.block(q).0 != 2)
                        } else {
                            light
                                > match s.0 {
                                    60 => 11,
                                    61 => 11,
                                    _ => 7,
                                }
                        }
                    {
                        continue;
                    }
                    let pos = [x as f64 + 0.5, f64::from(y), z as f64 + 0.5];
                    if players.iter().any(|a| {
                        (pos[0] - a.pos[0]).abs() < 0.8
                            && (pos[2] - a.pos[2]).abs() < 0.8
                            && (pos[1] - a.pos[1]).abs() < 1.9
                    }) || births.iter().any(|(_, m): &(_, Mob)| m.pos == pos)
                    {
                        continue;
                    }
                    let entity = tag(pos, self.mob_id(s.0), s);
                    let mob = Mob::from_tag(&entity).context("new cage mob")?;
                    if !self.can_stand(&mob, pos[0], pos[1], pos[2]) {
                        continue;
                    }
                    let dest = foot.column();
                    let col = staged
                        .entry(dest)
                        .or_insert_with(|| self.columns[&dest].clone());
                    col.level.entities()?.push(Value::Compound(entity));
                    births.push((dest, mob));
                }
                if !births.is_empty() {
                    remaining = (200 + rng.next(600)) as i16;
                }
            }
            if remaining != delay || !births.is_empty() {
                let mut tile = self.columns[&key]
                    .level
                    .tile(p)
                    .context("active cage")?
                    .clone();
                tile.insert("Delay".into(), Value::Short(remaining));
                if births.is_empty() {
                    self.columns.get_mut(&key).unwrap().level.put_tile(p, tile);
                    self.dirty_timers.insert(key);
                } else {
                    staged
                        .entry(key)
                        .or_insert_with(|| self.columns[&key].clone())
                        .level
                        .put_tile(p, tile);
                    self.save_batch(staged.values())?;
                    self.columns.extend(staged);
                    let mut packet = vec![0x3d];
                    packet.extend(2004i32.to_be_bytes());
                    packet.extend(p.x.to_be_bytes());
                    packet.push(p.y);
                    packet.extend(p.z.to_be_bytes());
                    packet.extend(0i32.to_be_bytes());
                    events.push((key, packet));
                    for (dest, mob) in births {
                        self.record_birth(dest, mob);
                    }
                }
            }
        }
        Ok(events)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cage_waits_for_a_nearby_player_and_darkness_and_saves_its_clock() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let p = BlockPos { x: 8, y: 4, z: 8 };
        let mut world = World::open(dir.path())?;
        let mut roof = Vec::new();
        for x in -2..=18 {
            for z in -2..=18 {
                roof.push((BlockPos { x, y: 7, z }, 89, 0));
            }
        }
        roof.push((p, 52, 0));
        world.fixture_blocks(&roof)?;
        world
            .columns
            .get_mut(&p.column())
            .unwrap()
            .level
            .put_tile(p, tile(p, "Zombie"));
        let delay = |w: &World| {
            w.columns[&p.column()].level.tile(p).unwrap()["Delay"]
                .as_i64()
                .unwrap()
        };
        let mut player = MobPlayer {
            id: 1,
            pos: [25., 4., 8.5],
            held: 0,
            look: [0.; 2],
            name: "Delver".into(),
        };
        world.tick_spawners(std::slice::from_ref(&player), 200, 6000, true, true, 12529)?;
        assert_eq!(delay(&world), 20);
        player.pos = [10.5, 4., 8.5];
        world.tick_spawners(std::slice::from_ref(&player), 8, 6000, true, true, 12529)?;
        assert_eq!(delay(&world), 12);
        world.save_time(6000)?;
        drop(world);
        let mut world = World::open(dir.path())?;
        world.view(1, (0, 0), 1, &Default::default())?;
        assert_eq!(delay(&world), 12);
        for seed in 0..32 {
            assert!(
                world
                    .tick_spawners(std::slice::from_ref(&player), 20, 6000, true, true, seed)?
                    .is_empty()
            );
        }
        assert_eq!(world.loaded_mobs().count(), 0);
        let dark: Vec<_> = roof
            .iter()
            .filter(|(_, id, _)| *id == 89)
            .map(|(p, _, _)| (*p, 1, 0))
            .collect();
        world.fixture_blocks(&dark)?;
        for seed in 0..100 {
            world.tick_spawners(std::slice::from_ref(&player), 800, 6000, true, true, seed)?;
        }
        assert_eq!(world.loaded_mobs().count(), 6);
        Ok(())
    }
}
