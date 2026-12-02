//! Protocol-29 creatures backed by the Anvil Entities list.
mod reaction;
mod zombie;
use super::{BlockPos, Column, Coord, Interaction, Tags, View, World, light::opacity};
use crate::{
    inventory::{Item, PlayerState},
    play::Pose,
};
use anyhow::{Context, Result};
use fastnbt::Value;
use std::collections::BTreeMap;

pub(crate) struct MobPlayer {
    pub id: i32,
    pub pos: [f64; 3],
    pub held: i16,
}

// Numeric spawn-egg damage, native entity name and initial health.
const SPECIES: &[(u8, &str, i16)] = &[
    (50, "Creeper", 20),
    (51, "Skeleton", 20),
    (52, "Spider", 16),
    (54, "Zombie", 20),
    (55, "Slime", 1),
    (56, "Ghast", 10),
    (57, "PigZombie", 20),
    (58, "Enderman", 40),
    (59, "CaveSpider", 12),
    (60, "Silverfish", 8),
    (61, "Blaze", 20),
    (62, "LavaSlime", 1),
    (90, "Pig", 10),
    (91, "Sheep", 8),
    (92, "Cow", 10),
    (93, "Chicken", 4),
    (94, "Squid", 10),
    (95, "Wolf", 8),
    (96, "MushroomCow", 10),
    (98, "Ozelot", 10),
    (120, "Villager", 20),
];
#[derive(Clone)]
pub struct Mob {
    pub id: i32,
    pub kind: u8,
    variant: u8,
    flags: u8,
    owner: String,
    health: i32,
    pub pos: [f64; 3],
    yaw: f32,
    age: i32,
    saddle: bool,
}
impl Mob {
    fn from_tag(tag: &Tags) -> Option<Self> {
        let Value::String(name) = tag.get("id")? else {
            return None;
        };
        let &(kind, _, hp) = SPECIES.iter().find(|s| s.1 == name)?;
        let num = |k: &str| tag.get(k).and_then(Value::as_i64).unwrap_or(0);
        let owner = match tag.get("Owner") {
            Some(Value::String(s)) => s.clone(),
            _ => String::new(),
        };
        let variant = match kind {
            55 | 62 => (num("Size") + 1).clamp(1, 127) as u8,
            91 => num("Color") as u8 & 15 | if num("Sheared") != 0 { 16 } else { 0 },
            98 => num("CatType") as u8,
            120 => num("Profession") as u8,
            _ => 0,
        };
        let id = tag.get("KousakaRuntimeId")?.as_i64()? as i32;
        let Some(Value::List(coords)) = tag.get("Pos") else {
            return None;
        };
        let [Value::Double(x), Value::Double(y), Value::Double(z)] = coords.as_slice() else {
            return None;
        };
        if ![x, y, z].iter().all(|c| c.is_finite())
            || x.abs() > 30_000_000.
            || z.abs() > 30_000_000.
        {
            return None;
        }
        let yaw = match tag.get("Rotation") {
            Some(Value::List(rot)) => match rot.first() {
                Some(Value::Float(yaw)) => *yaw,
                _ => 0.,
            },
            _ => 0.,
        };
        Some(Self {
            id,
            kind,
            variant,
            flags: u8::from(num("Sitting") != 0)
                | (u8::from(num("Angry") != 0) * 2)
                | (u8::from(!owner.is_empty()) * 4),
            owner,
            health: tag
                .get("Health")
                .and_then(Value::as_i64)
                .unwrap_or(i64::from(hp)) as i32,
            pos: [*x, *y, *z],
            yaw,
            age: tag.get("Age").and_then(Value::as_i64).unwrap_or(0) as i32,
            saddle: tag.get("Saddle").and_then(Value::as_i64) == Some(1),
        })
    }
    pub fn fixed(&self) -> ([i32; 3], u8) {
        (
            self.pos.map(|n| (n * 32.).floor() as i32),
            (self.yaw.rem_euclid(360.) * 256. / 360.) as u8,
        )
    }
    pub fn spawn(&self) -> Vec<u8> {
        let mut out = vec![0x18];
        out.extend(self.id.to_be_bytes());
        out.push(self.kind);
        let (pos, yaw) = self.fixed();
        for n in pos {
            out.extend(n.to_be_bytes());
        }
        out.extend([yaw, 0, yaw]);
        out.extend([0, 0, 33]);
        out.extend(300i16.to_be_bytes());
        out.push(72);
        out.extend(0i32.to_be_bytes());
        if matches!(self.kind, 90..=93 | 95 | 96 | 98 | 120) {
            out.push(76);
            out.extend(self.age.to_be_bytes());
        }
        match self.kind {
            50 => out.extend([16, 255, 17, 0]),
            52 | 56 | 59 | 61 => out.extend([16, 0]),
            55 | 62 | 91 => out.extend([16, self.variant]),
            58 => out.extend([16, 0, 17, 0]),
            90 => out.extend([16, u8::from(self.saddle)]),
            95 | 98 => {
                out.extend([16, self.flags, 145]);
                crate::protocol::put_string(&mut out, &self.owner);
                if self.kind == 95 {
                    out.push(82);
                    out.extend(
                        (if self.owner.is_empty() {
                            0
                        } else {
                            self.health
                        })
                        .to_be_bytes(),
                    );
                } else {
                    out.extend([18, self.variant]);
                }
            }
            120 => {
                out.push(80);
                out.extend(i32::from(self.variant).to_be_bytes());
            }
            _ => {}
        }
        out.push(127);
        out
    }
    pub fn movement(&self) -> Vec<u8> {
        let (pos, yaw) = self.fixed();
        let mut out = vec![0x22];
        out.extend(self.id.to_be_bytes());
        for n in pos {
            out.extend(n.to_be_bytes());
        }
        out.extend([yaw, 0]);
        out
    }
}
fn mob_list(col: &Column) -> impl Iterator<Item = (usize, &Tags, Mob)> {
    let values = match col.extra.get("Entities") {
        Some(Value::List(items)) => items.as_slice(),
        _ => &[],
    };
    values.iter().enumerate().filter_map(|(i, v)| {
        let Value::Compound(t) = v else { return None };
        Some((i, t, Mob::from_tag(t)?))
    })
}
fn tag(pos: [f64; 3], id: i32, species: &(u8, &str, i16)) -> Tags {
    let mut t = Tags::from([
        ("id".into(), Value::String(species.1.into())),
        ("KousakaRuntimeId".into(), Value::Int(id)),
        ("Pos".into(), Value::List(pos.map(Value::Double).to_vec())),
        ("Rotation".into(), Value::List(vec![Value::Float(0.); 2])),
        ("Motion".into(), Value::List(vec![Value::Double(0.); 3])),
        ("Health".into(), Value::Short(species.2)),
        ("Age".into(), Value::Int(0)),
        ("Saddle".into(), Value::Byte(0)),
        ("HurtTime".into(), Value::Short(0)),
        ("DeathTime".into(), Value::Short(0)),
        ("AttackTime".into(), Value::Short(0)),
        ("OnGround".into(), Value::Byte(1)),
        ("FallDistance".into(), Value::Float(0.)),
        ("Fire".into(), Value::Short(-1)),
        ("Air".into(), Value::Short(300)),
    ]);
    if matches!(species.0, 55 | 62) {
        let size = 1i8 << (getrandom::u32().unwrap_or(0) % 3);
        t.insert("Size".into(), Value::Int(i32::from(size) - 1));
        t.insert("Health".into(), Value::Short(i16::from(size).pow(2)));
    }
    t
}
impl World {
    pub(super) fn index_mobs(&mut self, key: Coord, col: &mut Column) -> Result<()> {
        if let Some(Value::List(entities)) = col.extra.get_mut("Entities") {
            for value in entities {
                if let Value::Compound(t) = value
                    && matches!(t.get("id"),Some(Value::String(id)) if SPECIES.iter().any(|s|s.1==id))
                {
                    let id = self.entity_id();
                    t.insert("KousakaRuntimeId".into(), Value::Int(id));
                    if t.contains_key("KousakaRecoil") {
                        self.reacting_mobs.insert(id, key);
                    }
                    self.mob_columns.insert(key);
                }
            }
        }
        Ok(())
    }
    pub fn spawn_egg(
        &mut self,
        action: &Interaction,
        pose: &Pose,
        name: &str,
        state: &mut PlayerState,
        slot: usize,
    ) -> Result<bool> {
        let Some(item) = state.slots[slot].as_ref() else {
            return Ok(false);
        };
        let Some(species) = SPECIES.iter().find(|s| i16::from(s.0) == item.damage) else {
            return Ok(false);
        };
        if item.id != 383 || !action.in_reach {
            return Ok(false);
        }
        let Some(p) = action.face.and_then(|f| action.target.adjacent(f)) else {
            return Ok(false);
        };
        if !self.load(action.target.column())?
            || matches!(
                self.block(action.target).0,
                0 | 54 | 58 | 61 | 62 | 64 | 69 | 71 | 77
            )
            || !self.load(p.column())?
            || self.block(p).0 != 0
        {
            return Ok(false);
        }
        let key = p.column();
        let mut chunk = self.columns[&key].clone();
        let id = self.entity_id();
        let pos = [p.x as f64 + 0.5, p.y as f64, p.z as f64 + 0.5];
        chunk
            .level
            .entities()?
            .push(Value::Compound(tag(pos, id, species)));
        let mut edited = state.clone();
        if !self.creative {
            let egg = edited.slots[slot].as_mut().unwrap();
            egg.count -= 1;
            if egg.count == 0 {
                edited.slots[slot] = None;
            }
        }
        self.save_transaction(
            [&chunk],
            if self.creative {
                None
            } else {
                Some((name, Self::player_bytes(pose, &edited)?))
            },
        )?;
        self.columns.insert(key, chunk);
        self.mob_columns.insert(key);
        *state = edited;
        Ok(true)
    }
    pub(crate) fn loaded_mobs(&self) -> impl Iterator<Item = Mob> + '_ {
        self.mob_columns
            .iter()
            .flat_map(|k| mob_list(&self.columns[k].level).map(|(_, _, p)| p))
    }
    pub fn has_mobs(&self, view: &View) -> bool {
        self.mob_columns.iter().any(|k| view.contains_key(k))
    }
    pub fn mobs(&self, view: &View) -> Vec<Mob> {
        self.mob_columns
            .iter()
            .filter(|k| view.contains_key(k))
            .flat_map(|key| mob_list(&self.columns[key].level).map(|(_, _, p)| p))
            .collect()
    }
    fn locate_mob(&self, id: i32) -> Option<(Coord, usize, Mob)> {
        self.mob_columns.iter().find_map(|key| {
            mob_list(&self.columns[key].level)
                .find(|(_, _, p)| p.id == id)
                .map(|(index, _, mob)| (*key, index, mob))
        })
    }
    pub fn hurt_mob(
        &mut self,
        id: i32,
        pose: Pose,
        damage: i16,
    ) -> Result<Option<(Coord, Vec<u8>)>> {
        let Some((key, index, mob)) = self.locate_mob(id) else {
            return Ok(None);
        };
        if mob
            .pos
            .iter()
            .zip(pose.pos)
            .map(|(a, b)| (a - b).powi(2))
            .sum::<f64>()
            >= 36.
        {
            return Ok(None);
        }
        let mut chunk = self.columns[&key].clone();
        let entities = chunk.level.entities()?;
        let Value::Compound(tag) = &mut entities[index] else {
            unreachable!()
        };
        if tag.get("HurtTime").and_then(Value::as_i64).unwrap_or(0) > 0 {
            return Ok(None);
        }
        let hp = tag.get("Health").and_then(Value::as_i64).unwrap_or(10) - i64::from(damage);
        let mut drops = Vec::new();
        let mut packet = vec![0x26];
        packet.extend(id.to_be_bytes());
        let status = if hp > 0 {
            packet.push(2);
            let impulse = reaction::hit(tag, &mob, pose);
            packet.extend(crate::protocol::velocity(id, impulse));
            tag.insert("Health".into(), Value::Short(hp as i16));
            tag.insert("HurtTime".into(), Value::Short(10));
            2
        } else {
            packet.push(3);
            entities.remove(index);
            if mob.kind == 90 && mob.age >= 0 {
                let count =
                    getrandom::u32().map_err(|_| anyhow::anyhow!("random source unavailable"))? % 3;
                let mut pos = mob.pos;
                pos[1] += 0.25;
                for _ in 0..count {
                    let item = Item::new(319, 1, 0);
                    let i = chunk.level.append_drop(pos, &item, 10, [0.; 3])?;
                    drops.push((i, pos, item));
                }
            }
            3
        };
        self.save_batch([&chunk])?;
        if status == 2 {
            self.reacting_mobs.insert(id, key);
        } else {
            self.reacting_mobs.remove(&id);
            self.entity_removed(key, index);
            for (i, pos, item) in drops {
                self.register_drop(key, i, pos, item, 10, [0.; 3]);
            }
            if mob_list(&chunk.level).next().is_none() {
                self.mob_columns.remove(&key);
            }
        }
        self.columns.insert(key, chunk);
        self.revision += 1;
        Ok(Some((key, packet)))
    }
    pub fn step_mobs(
        &mut self,
        ticks: u32,
        players: &[MobPlayer],
        clock: i64,
    ) -> Result<Vec<(i32, [f64; 3])>> {
        let mut bites = Vec::new();
        if players.is_empty() {
            return Ok(bites);
        }
        let mobs: Vec<_> = self.loaded_mobs().collect();
        for mob in mobs {
            if self.reacting_mobs.contains_key(&mob.id) {
                continue;
            }
            let Some((key, index, _)) = self.locate_mob(mob.id) else {
                continue;
            };
            if !players
                .iter()
                .any(|p| (mob.pos[0] - p.pos[0]).abs() < 40. && (mob.pos[2] - p.pos[2]).abs() < 40.)
            {
                continue;
            }
            self.load(key)?;
            let mut next = mob.pos;
            let nearest = players
                .iter()
                .filter(|p| p.held == 296 && matches!(mob.kind, 90..=93 | 96))
                .map(|p| (&p.pos, (p.pos[0] - next[0]).hypot(p.pos[2] - next[2])))
                .filter(|(p, d)| *d < 10. && (p[1] - next[1]).abs() < 3.)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            let phase = clock / 100 + i64::from(mob.id);
            let direction = match nearest {
                Some((p, d)) if d > 1.75 => Some(((p[0] - next[0]) / d, (p[2] - next[2]) / d)),
                None if phase.rem_euclid(4) == 0 && !matches!(mob.kind, 55 | 56 | 62 | 94) => {
                    let a = (phase as f64 * 2.4).rem_euclid(std::f64::consts::TAU);
                    Some((a.cos(), a.sin()))
                }
                _ => None,
            };
            let mut yaw = mob.yaw;
            let pursuit = if mob.kind == 54 && !self.creative {
                self.zombie_pursuit(&mob, players, ticks)
            } else {
                None
            };
            if let Some(p) = &pursuit {
                next = p.pos;
                yaw = p.yaw;
            } else if let Some((dx, dz)) = direction {
                let distance = 0.06 * f64::from(ticks.min(10));
                let x = next[0] + dx * distance;
                let z = next[2] + dz * distance;
                let feet = BlockPos {
                    x: x.floor() as i32,
                    y: next[1].floor() as u8,
                    z: z.floor() as i32,
                };
                if self.load(feet.column())?
                    && (mob.kind != 54 || self.zombie_can_stand(x, next[1], z))
                    && matches!(self.block(feet).0, 0 | 70 | 72)
                    && feet
                        .adjacent(0)
                        .is_some_and(|p| opacity(self.block(p).0) == 15)
                {
                    next[0] = x;
                    next[2] = z;
                    yaw = (-dx.atan2(dz)).to_degrees() as f32;
                }
            }
            let dest = (
                (next[0].floor() as i32).div_euclid(16),
                (next[2].floor() as i32).div_euclid(16),
            );
            let mut t = match &self.columns[&key].level.extra["Entities"] {
                Value::List(e) => match &e[index] {
                    Value::Compound(t) => t.clone(),
                    _ => unreachable!(),
                },
                _ => unreachable!(),
            };
            let hurt = t
                .get("HurtTime")
                .and_then(Value::as_i64)
                .unwrap_or(0)
                .max(0);
            let previous_attack = t.get("AttackTime").and_then(Value::as_i64).unwrap_or(0);
            let mut cooldown = (previous_attack - i64::from(ticks)).max(0);
            if cooldown == 0
                && let Some(victim) = pursuit.and_then(|p| p.victim)
            {
                bites.push((victim, next));
                cooldown = 20;
            }
            if next == mob.pos && yaw == mob.yaw && hurt == 0 && cooldown == previous_attack {
                continue;
            }
            t.insert("AttackTime".into(), Value::Short(cooldown as i16));
            t.insert(
                "HurtTime".into(),
                Value::Short((hurt - i64::from(ticks)).max(0) as i16),
            );
            t.insert("Pos".into(), Value::List(next.map(Value::Double).to_vec()));
            t.insert(
                "Rotation".into(),
                Value::List(vec![Value::Float(yaw), Value::Float(0.)]),
            );
            self.store_moved_mob(key, index, dest, t)?;
        }
        Ok(bites)
    }
    fn store_moved_mob(&mut self, key: Coord, index: usize, dest: Coord, t: Tags) -> Result<()> {
        if dest == key {
            self.columns.get_mut(&key).unwrap().level.entities()?[index] = Value::Compound(t);
            self.dirty_timers.insert(key);
        } else {
            let mut staged = BTreeMap::from([
                (key, self.columns[&key].clone()),
                (dest, self.columns[&dest].clone()),
            ]);
            let src = &mut staged.get_mut(&key).unwrap().level;
            src.entities()?.remove(index);
            let empty = mob_list(src).next().is_none();
            staged
                .get_mut(&dest)
                .context("destination column")?
                .level
                .entities()?
                .push(Value::Compound(t));
            self.save_batch(staged.values())?;
            self.columns.extend(staged);
            self.entity_removed(key, index);
            if empty {
                self.mob_columns.remove(&key);
            }
            self.mob_columns.insert(dest);
        }
        Ok(())
    }
}

impl World {
    /// Surface groups in loaded Overworld plains, outside the player and world spawn exclusions.
    pub fn populate(
        &mut self,
        players: &[MobPlayer],
        day: i64,
        clock: i64,
        animals: bool,
        monsters: bool,
    ) -> Result<()> {
        if players.is_empty() {
            return Ok(());
        }
        let night = (12542..23460).contains(&day.rem_euclid(24000));
        let (limit, pool): (usize, &[u8]) = if night && monsters && clock >= self.next_hostile {
            self.next_hostile = clock + 20;
            (32, &[50, 51, 52, 54])
        } else if !night && animals && clock >= self.next_passive {
            self.next_passive = clock + 400;
            (10, &[90, 91, 92, 93])
        } else {
            return Ok(());
        };
        let count = self
            .loaded_mobs()
            .filter(|m| (m.kind < 90) == night)
            .count();
        let budget = (limit * players.len()).saturating_sub(count).min(4);
        if budget == 0 {
            return Ok(());
        }
        let mut random = [0u8; 64];
        getrandom::fill(&mut random).map_err(|_| anyhow::anyhow!("random source unavailable"))?;
        let anchor = players[usize::from(random[0]) % players.len()].pos;
        let species = SPECIES
            .iter()
            .find(|s| s.0 == pool[usize::from(random[1]) % pool.len()])
            .unwrap();
        let mut staged = BTreeMap::new();
        let mut made = 0;
        for pair in random[2..].as_chunks::<2>().0 {
            let x = anchor[0].floor() as i32 + (i32::from(pair[0]) % 113) - 56;
            let z = anchor[2].floor() as i32 + (i32::from(pair[1]) % 113) - 56;
            let key = (x.div_euclid(16), z.div_euclid(16));
            if !self
                .subscriptions
                .values()
                .any(|&((cx, cz), r)| (key.0 - cx).abs() <= r && (key.1 - cz).abs() <= r)
            {
                continue;
            }
            if !self.load(key)? {
                continue;
            }
            let col = &self.columns[&key].level;
            let horiz = (x.rem_euclid(16) + 16 * z.rem_euclid(16)) as usize;
            if col.biomes[horiz] != 1 {
                continue;
            }
            let y = col.height_map[horiz];
            if !(1..=252).contains(&y) {
                continue;
            }
            let pos = [x as f64 + 0.5, y as f64, z as f64 + 0.5];
            let near = |a: [f64; 3]| {
                pos.iter().zip(a).map(|(v, w)| (v - w).powi(2)).sum::<f64>() < 24. * 24.
            };
            if near(self.spawn.map(f64::from)) || players.iter().any(|p| near(p.pos)) {
                continue;
            }
            let feet = BlockPos { x, y: y as u8, z };
            let floor = self.block(feet.adjacent(0).unwrap()).0;
            if self.block(feet).0 != 0
                || self.block(feet.adjacent(1).unwrap()).0 != 0
                || if night {
                    opacity(floor) != 15
                } else {
                    floor != 2
                }
            {
                continue;
            }
            let light = col
                .sections
                .iter()
                .find(|s| s.y == feet.section())
                .map_or(0, |s| super::nibble(&s.block_light, feet.index()));
            if night && light > 7 {
                continue;
            }
            let id = self.entity_id();
            let chunk = staged
                .entry(key)
                .or_insert_with(|| self.columns[&key].clone());
            chunk
                .level
                .entities()?
                .push(Value::Compound(tag(pos, id, species)));
            made += 1;
            if made >= budget {
                break;
            }
        }
        if !staged.is_empty() {
            self.save_batch(staged.values())?;
            self.mob_columns.extend(staged.keys().copied());
            self.columns.extend(staged);
        }
        Ok(())
    }
}
