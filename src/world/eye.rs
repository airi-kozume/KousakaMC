//! Thrown Eyes of Ender, tracked through their native Anvil entity records.
use super::{BlockPos, Column, Coord, MobEvents, Tags, Updates, World};
use crate::{
    inventory::{Item, PlayerState},
    play::Pose,
};
use anyhow::{Context, Result, ensure};
use fastnbt::Value;
use std::collections::HashSet;

#[derive(Clone)]
pub(super) struct Eye {
    key: i64,
    id: i32,
    origin: [f64; 3],
    target: [f64; 3],
    age: u16,
    returns: bool,
    viewers: HashSet<i32>,
}

fn column(pos: [f64; 3]) -> Coord {
    (
        (pos[0].floor() as i32).div_euclid(16),
        (pos[2].floor() as i32).div_euclid(16),
    )
}
fn vector(v: [f64; 3]) -> Value {
    Value::List(v.map(Value::Double).to_vec())
}
pub(super) fn read_vector(tag: &Tags, field: &str) -> Option<[f64; 3]> {
    vector_components(tag, field).filter(|v| v.iter().all(|n| n.abs() <= 30_000_015.))
}
pub(super) fn vector_components(tag: &Tags, field: &str) -> Option<[f64; 3]> {
    let Value::List(values) = tag.get(field)? else {
        return None;
    };
    let [Value::Double(x), Value::Double(y), Value::Double(z)] = values.as_slice() else {
        return None;
    };
    let v = [*x, *y, *z];
    v.iter().all(|n| n.is_finite()).then_some(v)
}
fn effect(kind: i32, pos: [f64; 3]) -> Vec<u8> {
    let mut p = vec![0x3d];
    p.extend(kind.to_be_bytes());
    p.extend((pos[0].floor() as i32).to_be_bytes());
    p.push(pos[1].floor().clamp(0., 255.) as u8);
    p.extend((pos[2].floor() as i32).to_be_bytes());
    p.extend(0i32.to_be_bytes());
    p
}
impl Eye {
    fn from_tag(tag: &Tags) -> Option<Self> {
        if !matches!(tag.get("id"), Some(Value::String(name)) if name == "EyeOfEnderSignal") {
            return None;
        }
        Some(Self {
            key: tag.get("KousakaEyeKey")?.as_i64()?,
            id: 0,
            origin: read_vector(tag, "KousakaOrigin")?,
            target: read_vector(tag, "KousakaTarget")?,
            age: tag.get("KousakaAge")?.as_i64()?.clamp(0, 80) as u16,
            returns: tag.get("KousakaReturn")?.as_i64()? != 0,
            viewers: HashSet::new(),
        })
    }
    fn position(&self, age: u16) -> [f64; 3] {
        // Fraction of the trip at ten-tick intervals, measured from network positions.
        let horizontal = [0., 0.108, 0.430, 0.886, 0.998, 1.];
        let vertical = [0., 0.082, 0.328, 0.715, 0.958, 1.];
        let age = usize::from(age.min(50));
        let progress = |points: &[f64; 6]| {
            let a = age / 10;
            points[a] + (points[(a + 1).min(5)] - points[a]) * (age % 10) as f64 / 10.
        };
        std::array::from_fn(|i| {
            self.origin[i]
                + (self.target[i] - self.origin[i])
                    * progress(if i == 1 { &vertical } else { &horizontal })
        })
    }
    fn velocity(&self) -> [f64; 3] {
        let pos = self.position(self.age);
        let next = self.position(self.age + 1);
        std::array::from_fn(|i| next[i] - pos[i])
    }
    fn tag(&self) -> Tags {
        Tags::from([
            ("id".into(), Value::String("EyeOfEnderSignal".into())),
            ("Pos".into(), vector(self.position(self.age))),
            ("Motion".into(), vector(self.velocity())),
            ("Rotation".into(), Value::List(vec![Value::Float(0.); 2])),
            ("FallDistance".into(), Value::Float(0.)),
            ("Fire".into(), Value::Short(0)),
            ("Air".into(), Value::Short(300)),
            ("OnGround".into(), Value::Byte(0)),
            ("KousakaEyeKey".into(), Value::Long(self.key)),
            ("KousakaOrigin".into(), vector(self.origin)),
            ("KousakaTarget".into(), vector(self.target)),
            ("KousakaAge".into(), Value::Short(self.age as i16)),
            ("KousakaReturn".into(), Value::Byte(i8::from(self.returns))),
        ])
    }
    fn packet(&self, spawn: bool) -> Vec<u8> {
        let mut p = vec![if spawn { 0x17 } else { 0x22 }];
        p.extend(self.id.to_be_bytes());
        if spawn {
            p.push(72);
        }
        for n in self.position(self.age) {
            p.extend(((n * 32.).floor() as i32).to_be_bytes());
        }
        if spawn {
            p.extend(0i32.to_be_bytes());
        } else {
            p.extend([0, 0]);
        }
        p
    }
    fn update_viewers(&mut self, world: &World, out: &mut MobEvents, movement: bool, end: bool) {
        let (cx, cz) = column(self.position(self.age));
        let visible = |id: &i32| {
            !end && world
                .subscriptions
                .get(id)
                .is_some_and(|&((x, z), r)| (cx - x).abs() <= r && (cz - z).abs() <= r)
        };
        self.viewers.retain(|id| {
            if visible(id) {
                true
            } else {
                let mut p = vec![0x1d];
                p.extend(self.id.to_be_bytes());
                out.targeted.push((*id, p));
                false
            }
        });
        for id in world.subscriptions.keys().filter(|id| visible(id)) {
            let spawn = self.viewers.insert(*id);
            if spawn || movement {
                let mut p = self.packet(spawn);
                p.extend(crate::protocol::velocity(self.id, self.velocity()));
                out.targeted.push((*id, p));
            }
        }
    }
}

impl World {
    pub(super) fn index_eyes(&mut self, key: Coord, col: &Column) {
        if let Some(Value::List(entities)) = col.extra.get("Entities") {
            for value in entities {
                if let Value::Compound(tag) = value
                    && let Some(mut eye) = Eye::from_tag(tag)
                    && column(eye.position(eye.age)) == key
                {
                    eye.id = self.entity_id();
                    self.eyes.insert(eye.id, eye);
                }
            }
        }
    }
    pub(super) fn forget_eyes(&mut self, key: Coord) {
        self.eyes
            .retain(|_, eye| column(eye.position(eye.age)) != key);
    }
    fn closest_stronghold(&mut self, pos: [f64; 3]) -> Result<Option<BlockPos>> {
        let Some(terrain) = self.terrain else {
            return Ok(None);
        };
        let mut sites = terrain.strongholds().map(|site| site.center);
        let range =
            |p: &BlockPos| (f64::from(p.x) + 0.5 - pos[0]).hypot(f64::from(p.z) + 0.5 - pos[2]);
        sites.sort_by(|a, b| range(a).total_cmp(&range(b)));
        for site in sites {
            if self.terrain_features(site.column())?.strongholds != 0 {
                return Ok(Some(site));
            }
        }
        Ok(None)
    }
    pub(crate) fn cast_eye(
        &mut self,
        pose: &Pose,
        name: &str,
        inv: &mut PlayerState,
        slot: usize,
    ) -> Result<Updates> {
        let mut out = Updates::default();
        if self.eyes.len() >= 1024 || inv.slots[slot].as_ref().is_none_or(|s| s.id != 381) {
            return Ok(out);
        }
        if let Some((p, _)) = self.item_ray(pose, false)?
            && self.block(p).0 == 120
        {
            return Ok(out);
        }
        let mut origin = pose.pos;
        origin[1] += f64::from(1.62_f32);
        let Some(site) = self.closest_stronghold(origin)? else {
            return Ok(out);
        };
        let target = [
            f64::from(site.x) + 0.5,
            f64::from(site.y),
            f64::from(site.z) + 0.5,
        ];
        let dx = target[0] - origin[0];
        let dz = target[2] - origin[2];
        let dist = dx.hypot(dz);
        let target = if dist > 12. {
            [
                origin[0] + 12. * dx / dist,
                origin[1] + 8.,
                origin[2] + 12. * dz / dist,
            ]
        } else {
            // Nearby original-server throws dipped farther as horizontal travel increased.
            let samples = [(0., 5.3), (2., 8.25), (5., 9.97), (9., 10.63), (12., 10.63)];
            let mut reach = 10.63;
            for segment in samples.windows(2) {
                let [(lo, start), (hi, end)] = [segment[0], segment[1]];
                if dist <= hi {
                    reach = start + (end - start) * (dist - lo) / (hi - lo);
                    break;
                }
            }
            [
                target[0],
                origin[1] + (target[1] - origin[1]).clamp(-reach, reach),
                target[2],
            ]
        };
        let eye = Eye {
            key: super::random::seed()? as i64,
            id: self.entity_id(),
            origin,
            target,
            age: 0,
            returns: !super::random::seed()?.is_multiple_of(5),
            viewers: HashSet::new(),
        };
        let key = column(origin);
        ensure!(self.load(key)?, "missing launch column");
        let mut chunk = self.columns[&key].clone();
        chunk.level.entities()?.push(Value::Compound(eye.tag()));
        let record = if self.creative {
            None
        } else {
            let stack = inv.slots[slot].as_mut().unwrap();
            stack.count -= 1;
            if stack.count == 0 {
                inv.slots[slot] = None;
            }
            Some((name, Self::player_bytes(pose, inv)?))
        };
        self.save_transaction([&chunk], record)?;
        self.columns.insert(key, chunk);
        self.eyes.insert(eye.id, eye);
        self.revision += 1;
        out.changes.push((key, effect(1002, pose.pos)));
        Ok(out)
    }

    fn advance_eye(&mut self, eye: &mut Eye, ticks: u32, out: &mut MobEvents) -> Result<bool> {
        let old_age = eye.age;
        if old_age == 0 {
            eye.update_viewers(self, out, false, false);
        }
        let old_key = column(eye.position(old_age));
        let next_age = (u32::from(old_age) + ticks.min(81)).min(81) as u16;
        let pos = eye.position(next_age);
        let dest = column(pos);
        let end = next_age >= 81;
        let movement = old_age / 5 != next_age / 5 && old_age < 50;
        // Keep the Anvil record current for checkpoints and chunk eviction.
        ensure!(self.load(dest)?, "missing flight column");
        let Some(Value::List(entities)) = self.columns[&old_key].level.extra.get("Entities") else {
            anyhow::bail!("missing flight entity list")
        };
        let index = entities
            .iter()
            .position(|entity| match entity {
                Value::Compound(tag) => tag.get("KousakaEyeKey") == Some(&Value::Long(eye.key)),
                _ => false,
            })
            .context("missing flying eye")?;
        let mut next = eye.clone();
        next.age = next_age;
        if end || dest != old_key {
            let mut staged =
                std::collections::BTreeMap::from([(old_key, self.columns[&old_key].clone())]);
            let Value::Compound(mut native) = staged
                .get_mut(&old_key)
                .unwrap()
                .level
                .entities()?
                .remove(index)
            else {
                anyhow::bail!("invalid flying eye")
            };
            let col = &mut staged
                .entry(dest)
                .or_insert_with(|| self.columns[&dest].clone())
                .level;
            let item = Item::new(381, 1, 0);
            let dropped = if !end {
                native.insert("KousakaAge".into(), Value::Short(next_age as i16));
                native.insert("Pos".into(), vector(pos));
                native.insert("Motion".into(), vector(next.velocity()));
                col.entities()?.push(Value::Compound(native));
                None
            } else if next.returns {
                Some(col.append_drop(pos, &item, 10, [0., 0.2, 0.])?)
            } else {
                None
            };
            self.save_batch(staged.values())?;
            self.columns.extend(staged);
            self.entity_removed(old_key, index);
            if let Some(index) = dropped {
                self.register_drop(dest, index, pos, item, 10, [0., 0.2, 0.]);
            }
            if end && !next.returns {
                out.packets.push((dest, effect(2003, pos)));
            }
        } else {
            let Value::Compound(tag) =
                &mut self.columns.get_mut(&dest).unwrap().level.entities()?[index]
            else {
                anyhow::bail!("invalid flying eye")
            };
            tag.insert("KousakaAge".into(), Value::Short(next_age as i16));
            if old_age < 51 {
                tag.insert("Pos".into(), vector(pos));
                tag.insert("Motion".into(), vector(next.velocity()));
            }
            self.dirty_timers.insert(dest);
        }
        next.update_viewers(self, out, movement, end);
        *eye = next;
        Ok(end)
    }
    pub(crate) fn step_eyes(&mut self, ticks: u32) -> Result<MobEvents> {
        let mut out = MobEvents::default();
        if ticks == 0 {
            return Ok(out);
        }
        for id in self.eyes.keys().copied().collect::<Vec<_>>() {
            let Some(mut eye) = self.eyes.remove(&id) else {
                continue;
            };
            let result = self.advance_eye(&mut eye, ticks, &mut out);
            if !matches!(result, Ok(true)) {
                self.eyes.insert(id, eye);
            }
            result?;
        }
        Ok(out)
    }
}
