//! Native Pig entities, their protocol-29 metadata, grazing and wheat attraction.
use super::{BlockPos, Column, Coord, Interaction, Tags, View, World, light::opacity};
use crate::{
    inventory::{Item, PlayerState},
    play::Pose,
};
use anyhow::{Context, Result};
use fastnbt::Value;
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
pub struct Pig {
    pub id: i32,
    pub pos: [f64; 3],
    yaw: f32,
    age: i32,
    saddle: bool,
}
impl Pig {
    fn from_tag(tag: &Tags) -> Option<Self> {
        if !matches!(tag.get("id"),Some(Value::String(i)) if i=="Pig") {
            return None;
        }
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
        out.push(90);
        let (pos, yaw) = self.fixed();
        for n in pos {
            out.extend(n.to_be_bytes());
        }
        out.extend([yaw, 0, yaw]);
        out.extend([0, 0, 33]);
        out.extend(300i16.to_be_bytes());
        out.push(72);
        out.extend(0i32.to_be_bytes());
        out.push(76);
        out.extend(self.age.to_be_bytes());
        out.extend([16, u8::from(self.saddle), 127]);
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
fn pig_list(col: &Column) -> impl Iterator<Item = (usize, &Tags, Pig)> {
    let values = match col.extra.get("Entities") {
        Some(Value::List(items)) => items.as_slice(),
        _ => &[],
    };
    values.iter().enumerate().filter_map(|(i, v)| {
        let Value::Compound(t) = v else { return None };
        Some((i, t, Pig::from_tag(t)?))
    })
}
fn tag(pos: [f64; 3], id: i32) -> Tags {
    Tags::from([
        ("id".into(), Value::String("Pig".into())),
        ("KousakaRuntimeId".into(), Value::Int(id)),
        ("Pos".into(), Value::List(pos.map(Value::Double).to_vec())),
        ("Rotation".into(), Value::List(vec![Value::Float(0.); 2])),
        ("Motion".into(), Value::List(vec![Value::Double(0.); 3])),
        ("Health".into(), Value::Short(10)),
        ("Age".into(), Value::Int(0)),
        ("Saddle".into(), Value::Byte(0)),
        ("HurtTime".into(), Value::Short(0)),
        ("DeathTime".into(), Value::Short(0)),
        ("AttackTime".into(), Value::Short(0)),
        ("OnGround".into(), Value::Byte(1)),
        ("FallDistance".into(), Value::Float(0.)),
        ("Fire".into(), Value::Short(-1)),
        ("Air".into(), Value::Short(300)),
    ])
}
impl World {
    pub(super) fn index_pigs(&mut self, key: Coord, col: &mut Column) -> Result<()> {
        if let Some(Value::List(entities)) = col.extra.get_mut("Entities") {
            for value in entities {
                if let Value::Compound(t) = value
                    && matches!(t.get("id"),Some(Value::String(id)) if id=="Pig")
                {
                    t.insert("KousakaRuntimeId".into(), Value::Int(self.entity_id()));
                    self.pig_columns.insert(key);
                }
            }
        }
        Ok(())
    }
    pub fn pig_egg(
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
        if (item.id, item.damage) != (383, 90) || !action.in_reach {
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
        chunk.level.entities()?.push(Value::Compound(tag(pos, id)));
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
        self.pig_columns.insert(key);
        *state = edited;
        Ok(true)
    }
    pub(super) fn loaded_pigs(&self) -> impl Iterator<Item = Pig> + '_ {
        self.pig_columns
            .iter()
            .flat_map(|k| pig_list(&self.columns[k].level).map(|(_, _, p)| p))
    }
    pub fn has_pigs(&self, view: &View) -> bool {
        self.pig_columns.iter().any(|k| view.contains_key(k))
    }
    pub fn pigs(&self, view: &View) -> Vec<Pig> {
        self.pig_columns
            .iter()
            .filter(|k| view.contains_key(k))
            .flat_map(|key| pig_list(&self.columns[key].level).map(|(_, _, p)| p))
            .collect()
    }
    fn locate_pig(&self, id: i32) -> Option<(Coord, usize, Pig)> {
        self.pig_columns.iter().find_map(|key| {
            pig_list(&self.columns[key].level)
                .find(|(_, _, p)| p.id == id)
                .map(|(index, _, pig)| (*key, index, pig))
        })
    }
    pub fn hurt_pig(&mut self, id: i32, pose: Pose, damage: i16) -> Result<Option<(Coord, u8)>> {
        let Some((key, index, pig)) = self.locate_pig(id) else {
            return Ok(None);
        };
        if pig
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
        let status = if hp > 0 {
            tag.insert("Health".into(), Value::Short(hp as i16));
            tag.insert("HurtTime".into(), Value::Short(10));
            2
        } else {
            entities.remove(index);
            if pig.age >= 0 {
                let count =
                    getrandom::u32().map_err(|_| anyhow::anyhow!("random source unavailable"))? % 3;
                let mut pos = pig.pos;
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
        if status == 3 {
            self.entity_removed(key, index);
            for (i, pos, item) in drops {
                self.register_drop(key, i, pos, item, 10, [0.; 3]);
            }
            if pig_list(&chunk.level).next().is_none() {
                self.pig_columns.remove(&key);
            }
        }
        self.columns.insert(key, chunk);
        self.revision += 1;
        Ok(Some((key, status)))
    }
    pub fn step_pigs(&mut self, ticks: u32, players: &[([f64; 3], i16)], clock: i64) -> Result<()> {
        if players.is_empty() {
            return Ok(());
        }
        let pigs: Vec<_> = self.loaded_pigs().collect();
        for pig in pigs {
            let Some((key, index, _)) = self.locate_pig(pig.id) else {
                continue;
            };
            if !players
                .iter()
                .any(|(p, _)| (pig.pos[0] - p[0]).abs() < 40. && (pig.pos[2] - p[2]).abs() < 40.)
            {
                continue;
            }
            self.load(key)?;
            let mut next = pig.pos;
            let nearest = players
                .iter()
                .filter(|(_, id)| *id == 296)
                .map(|(p, _)| (p, (p[0] - next[0]).hypot(p[2] - next[2])))
                .filter(|(p, d)| *d < 10. && (p[1] - next[1]).abs() < 3.)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            let phase = clock / 100 + i64::from(pig.id);
            let direction = match nearest {
                Some((p, d)) if d > 1.75 => Some(((p[0] - next[0]) / d, (p[2] - next[2]) / d)),
                None if phase.rem_euclid(4) == 0 => {
                    let a = (phase as f64 * 2.4).rem_euclid(std::f64::consts::TAU);
                    Some((a.cos(), a.sin()))
                }
                _ => None,
            };
            let mut yaw = pig.yaw;
            if let Some((dx, dz)) = direction {
                let distance = 0.06 * f64::from(ticks.min(10));
                let x = next[0] + dx * distance;
                let z = next[2] + dz * distance;
                let feet = BlockPos {
                    x: x.floor() as i32,
                    y: next[1].floor() as u8,
                    z: z.floor() as i32,
                };
                if self.load(feet.column())?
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
            if next == pig.pos && hurt == 0 {
                continue;
            }
            t.insert(
                "HurtTime".into(),
                Value::Short((hurt - i64::from(ticks)).max(0) as i16),
            );
            t.insert("Pos".into(), Value::List(next.map(Value::Double).to_vec()));
            t.insert(
                "Rotation".into(),
                Value::List(vec![Value::Float(yaw), Value::Float(0.)]),
            );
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
                let empty = pig_list(src).next().is_none();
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
                    self.pig_columns.remove(&key);
                }
                self.pig_columns.insert(dest);
            }
        }
        Ok(())
    }
}
