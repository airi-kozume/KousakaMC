//! Player-drawn bows and native Arrow records in the owning Anvil column.
use super::{MobEvents, Projectile, column, distance};
use crate::{
    inventory::{Item, PlayerState},
    play::Pose,
    world::{BlockPos, Column, Coord, Tags, World, eye::read_vector},
};
use anyhow::{Context, Result, ensure};
use fastnbt::Value;
use std::collections::{BTreeMap, HashSet};

pub(super) struct Arrow {
    pub shooter: String,
    pub collectible: bool,
    pub damage: f64,
    pub critical: bool,
    pub punch: i16,
    pub fire: i16,
    pub tile: (u16, u8),
}

impl Projectile {
    pub(in crate::world) fn native_record(&self) -> Option<Tags> {
        if !self.persistent() {
            return None;
        }
        let mut t = Tags::from([
            ("Fire".into(), Value::Short(0)),
            ("Air".into(), Value::Short(300)),
            ("OnGround".into(), Value::Byte(0)),
            ("FallDistance".into(), Value::Float(0.)),
        ]);
        self.write_record(&mut t);
        Some(t)
    }
    pub(super) fn persistent(&self) -> bool {
        self.arrow.is_some()
            || self.splash.is_some()
            || (self.kind == 61 && self.hand_thrower.is_some())
            || self.kind == 75
            || (self.owner == 0 && matches!(self.kind, 61 | 64))
    }
    fn write_record(&self, tag: &mut Tags) {
        if self.splash.is_some() {
            self.splash_record(tag);
        } else if self.arrow.is_some() {
            self.arrow_record(tag);
        } else {
            self.dispensed_record(tag);
        }
    }
    pub(super) fn weapon_impact(&self) -> crate::play::WeaponImpact {
        let Some(arrow) = &self.arrow else {
            return crate::play::WeaponImpact {
                skeleton_arrow: self.skeleton_arrow,
                fire: if self.kind == 64 { 100 } else { 0 },
                ..Default::default()
            };
        };
        let mut push = [0.; 3];
        let [x, _, z] = self.velocity;
        let mag = x.hypot(z);
        if arrow.punch > 0 && mag > 0. {
            let scale = 0.6 * f64::from(arrow.punch) / mag;
            push = [scale * x, 0.1, scale * z];
        }
        crate::play::WeaponImpact {
            push,
            fire: if arrow.fire > 0 { 100 } else { 0 },
            physical: true,
            ..Default::default()
        }
    }
    fn arrow_record(&self, tag: &mut Tags) {
        let a = self.arrow.as_ref().unwrap();
        let vector = |p: [f64; 3]| Value::List(p.map(Value::Double).to_vec());
        tag.insert("id".into(), Value::String("Arrow".into()));
        tag.insert("Pos".into(), vector(self.pos));
        tag.insert("Motion".into(), vector(self.velocity));
        let [x, y, z] = self.velocity;
        tag.insert(
            "Rotation".into(),
            Value::List(vec![
                Value::Float(x.atan2(z).to_degrees() as f32),
                Value::Float(y.atan2(x.hypot(z)).to_degrees() as f32),
            ]),
        );
        tag.insert("KousakaRuntimeId".into(), Value::Int(self.id));
        tag.insert("KousakaShooter".into(), Value::String(a.shooter.clone()));
        tag.insert("KousakaCritical".into(), Value::Byte(i8::from(a.critical)));
        tag.insert("KousakaArrowAge".into(), Value::Short(self.age as i16));
        tag.insert("damage".into(), Value::Double(a.damage));
        tag.insert("Fire".into(), Value::Short(a.fire));
        tag.insert("player".into(), Value::Byte(i8::from(a.collectible)));
        tag.insert(
            "inGround".into(),
            Value::Byte(i8::from(self.lodged.is_some())),
        );
        tag.insert(
            "shake".into(),
            Value::Byte(if self.lodged.is_some() {
                7u16.saturating_sub(self.age) as i8
            } else {
                0
            }),
        );
        let p = self.lodged;
        tag.insert("xTile".into(), Value::Short(p.map_or(-1, |v| v.x as i16)));
        tag.insert(
            "yTile".into(),
            Value::Short(p.map_or(-1, |v| i16::from(v.y))),
        );
        tag.insert("zTile".into(), Value::Short(p.map_or(-1, |v| v.z as i16)));
        tag.insert("inTile".into(), Value::Byte(a.tile.0 as i8));
        tag.insert("inData".into(), Value::Byte(a.tile.1 as i8));
    }

    fn native_arrow(t: &Tags, id: i32) -> Option<Self> {
        let pos = read_vector(t, "Pos")?;
        let velocity = read_vector(t, "Motion")?.map(|v| v.clamp(-3.9, 3.9));
        let n = |key: &str| t.get(key).and_then(Value::as_i64).unwrap_or(0);
        let lodged = if n("inGround") != 0 {
            // The period format stores low coordinate shorts, even in distant regions.
            let absolute = |axis: usize, key: &str| {
                let origin = pos[axis].floor() as i32;
                origin + ((n(key) as i16).wrapping_sub(origin as i16) as i32)
            };
            Some(BlockPos {
                x: absolute(0, "xTile"),
                y: u8::try_from(n("yTile")).ok()?,
                z: absolute(2, "zTile"),
            })
        } else {
            None
        };
        let damage = match t.get("damage") {
            Some(Value::Double(d)) if d.is_finite() => d.clamp(0., 100.),
            _ => 2.,
        };
        Some(Self {
            id,
            kind: 60,
            owner: 0,
            pos,
            velocity,
            age: t
                .get("KousakaArrowAge")
                .and_then(Value::as_i64)
                .unwrap_or_else(|| {
                    if lodged.is_some() {
                        7 - n("shake").clamp(0, 7)
                    } else {
                        0
                    }
                })
                .clamp(0, 1200) as u16,
            lodged,
            acceleration: [0.; 3],
            viewers: HashSet::new(),
            splash: None,
            hand_thrower: None,
            skeleton_arrow: false,
            arrow: Some(Arrow {
                shooter: match t.get("KousakaShooter") {
                    Some(Value::String(s)) => s.clone(),
                    _ => String::new(),
                },
                collectible: n("player") != 0,
                punch: 0,
                fire: n("Fire").clamp(0, 32767) as i16,
                critical: n("KousakaCritical") != 0,
                damage,
                tile: (u16::from(n("inTile") as u8), n("inData") as u8),
            }),
        })
    }

    pub(super) fn impact_damage(&self) -> Result<i16> {
        let a = self.arrow.as_ref().unwrap();
        let base = (distance(self.velocity, [0.; 3]) * a.damage).ceil() as i16;
        let bonus = if a.critical {
            (crate::world::random::seed()? % (base as u64 / 2 + 2)) as i16
        } else {
            0
        };
        Ok(base + bonus)
    }
    fn can_collect(&self, pose: &Pose) -> bool {
        self.arrow.as_ref().is_some_and(|v| v.collectible)
            && self.lodged.is_some()
            && self.age >= 7
            && (self.pos[0] - pose.pos[0]).abs() < 1.25
            && (self.pos[2] - pose.pos[2]).abs() < 1.25
            && (pose.pos[1] - 0.4..pose.pos[1] + 2.25).contains(&self.pos[1])
    }
}

impl World {
    pub(in crate::world) fn index_projectiles(&mut self, key: Coord, col: &mut Column) {
        let Some(Value::List(entities)) = col.extra.get_mut("Entities") else {
            return;
        };
        for v in entities {
            if let Value::Compound(t) = v
                && let Some(Value::String(kind)) = t.get("id")
                && let Some(shot) = (match kind.as_str() {
                    "Arrow" => Projectile::native_arrow(t, self.next_drop_id),
                    "ThrownPotion" => Projectile::native_splash(t, self.next_drop_id),
                    "Snowball" | "SmallFireball" | "ThrownExpBottle" => {
                        Projectile::native_dispensed(t, self.next_drop_id, kind)
                    }
                    _ => None,
                })
                && column(shot.pos) == key
            {
                t.insert("KousakaRuntimeId".into(), Value::Int(self.entity_id()));
                self.projectiles.push(shot);
            }
        }
    }
    pub(in crate::world) fn forget_projectiles(&mut self, key: Coord) {
        self.projectiles
            .retain(|s| !s.persistent() || column(s.pos) != key);
    }
    pub(super) fn projectile_index(&self, key: Coord, id: i32) -> Result<usize> {
        let Some(Value::List(entities)) = self
            .columns
            .get(&key)
            .and_then(|c| c.level.extra.get("Entities"))
        else {
            anyhow::bail!("missing projectile column {key:?}")
        };
        entities.iter().position(|v| matches!(v,Value::Compound(t) if t.get("KousakaRuntimeId")==Some(&Value::Int(id)))).context("missing native projectile")
    }
    pub(super) fn save_projectile_motion(
        &mut self,
        shot: &Projectile,
        old: Coord,
        ended: bool,
    ) -> Result<()> {
        let i = self.projectile_index(old, shot.id)?;
        let new = column(shot.pos);
        if !ended && old == new {
            let Value::Compound(tag) =
                &mut self.columns.get_mut(&old).unwrap().level.entities()?[i]
            else {
                unreachable!()
            };
            shot.write_record(tag);
            self.dirty_timers.insert(old);
            return Ok(());
        }
        let mut chunks = BTreeMap::from([(old, self.columns[&old].clone())]);
        let Value::Compound(mut tag) = chunks.get_mut(&old).unwrap().level.entities()?.remove(i)
        else {
            unreachable!()
        };
        if !ended {
            ensure!(
                self.columns.contains_key(&new),
                "unloaded projectile destination"
            );
            shot.write_record(&mut tag);
            chunks.insert(new, self.columns[&new].clone());
            chunks
                .get_mut(&new)
                .unwrap()
                .level
                .entities()?
                .push(Value::Compound(tag));
        }
        self.save_batch(chunks.values())?;
        self.columns.extend(chunks);
        self.entity_removed(old, i);
        Ok(())
    }

    pub(crate) fn discharge_bow(
        &mut self,
        actor: i32,
        name: &str,
        pose: Pose,
        inv: &mut PlayerState,
        slot: usize,
        ticks: u32,
    ) -> Result<MobEvents> {
        let mut events = MobEvents::default();
        let charge = f64::from(ticks.min(20)) / 20.;
        let speed = charge * (2. + charge);
        let ammo = (36..45).chain(9..36).find(|&s| {
            inv.slots[s]
                .as_ref()
                .is_some_and(|i| i.id == 262 && i.count > 0)
        });
        if speed < 0.3
            || (!self.creative && ammo.is_none())
            || self.projectiles.len() >= 1024
            || inv.slots[slot].as_ref().is_none_or(|i| i.id != 261)
        {
            return Ok(events);
        }
        let equipped = inv.slots[slot].as_ref().unwrap();
        let [power, punch, flame, infinity] = equipped.enchantment_levels([48, 49, 50, 51]);
        let power = power.min(5);
        let punch = punch.min(2);
        let flame = flame > 0;
        let free = self.creative || infinity > 0;
        let mut edited = inv.clone();
        if !free && let Some(s) = ammo {
            let stack = edited.slots[s].as_mut().unwrap();
            stack.count -= 1;
            if stack.count == 0 {
                edited.slots[s] = None;
            }
        }
        let bow = edited.slots[slot].as_mut().unwrap();
        bow.damage = bow.damage.saturating_add(1);
        if bow.damage > 384 {
            edited.slots[slot] = None;
        }
        let [yaw, pitch] = pose.look.map(|r| f64::from(r).to_radians());
        let pos = [
            pose.pos[0] - yaw.cos() * 0.16,
            pose.pos[1] + 1.52,
            pose.pos[2] - yaw.sin() * 0.16,
        ];
        let mut direction = [
            -yaw.sin() * pitch.cos(),
            -pitch.sin(),
            yaw.cos() * pitch.cos(),
        ];
        let random = crate::world::random::seed()?.to_le_bytes();
        for (n, d) in direction.iter_mut().enumerate() {
            *d += (f64::from(random[n * 2]) + f64::from(random[n * 2 + 1]) - 255.) * 0.000075;
        }
        let mut shot = Projectile {
            id: self.entity_id(),
            kind: 60,
            owner: actor,
            pos,
            velocity: direction.map(|v| v * speed),
            age: 0,
            lodged: None,
            acceleration: [0.; 3],
            viewers: HashSet::new(),
            splash: None,
            hand_thrower: None,
            skeleton_arrow: false,
            arrow: Some(Arrow {
                shooter: name.to_owned(),
                collectible: !free,
                damage: if power > 0 {
                    2. + 0.5 * f64::from(power + 1)
                } else {
                    2.
                },
                punch,
                fire: if flame { 2000 } else { 0 },
                critical: ticks >= 20,
                tile: (0, 0),
            }),
        };
        let key = column(pos);
        ensure!(self.load(key)?, "missing bow launch column");
        self.save_launch(&shot, key, &pose, name, &edited)?;
        *inv = edited;
        shot.update_viewers(&self.subscriptions, &mut events);
        self.projectiles.push(shot);
        Ok(events)
    }

    pub(super) fn save_launch(
        &mut self,
        shot: &Projectile,
        key: Coord,
        pose: &Pose,
        name: &str,
        inv: &PlayerState,
    ) -> Result<()> {
        let mut c = self.columns[&key].clone();
        c.level.entities()?.push(Value::Compound(
            shot.native_record().context("missing projectile record")?,
        ));
        self.save_transaction([&c], Some((name, Self::player_bytes(pose, inv)?)))?;
        self.columns.insert(key, c);
        Ok(())
    }

    pub(crate) fn has_lodged_arrow(&self, pose: &Pose) -> bool {
        self.projectiles.iter().any(|s| s.can_collect(pose))
    }
    pub(crate) fn collect_arrows(
        &mut self,
        actor: i32,
        name: &str,
        pose: &Pose,
        inv: &mut PlayerState,
    ) -> Result<Vec<(Coord, Vec<u8>)>> {
        let mut packets = Vec::new();
        let mut i = 0;
        while i < self.projectiles.len() {
            let s = &self.projectiles[i];
            if !s.can_collect(pose) {
                i += 1;
                continue;
            }
            let mut edited = inv.clone();
            if edited.collect(&Item::new(262, 1, 0)) == 0 {
                break;
            }
            let key = column(s.pos);
            let index = self.projectile_index(key, s.id)?;
            let mut c = self.columns[&key].clone();
            c.level.entities()?.remove(index);
            self.save_transaction([&c], Some((name, Self::player_bytes(pose, &edited)?)))?;
            let s = self.projectiles.swap_remove(i);
            self.columns.insert(key, c);
            self.entity_removed(key, index);
            *inv = edited;
            let mut p = vec![0x16];
            p.extend(s.id.to_be_bytes());
            p.extend(actor.to_be_bytes());
            p.extend(s.destroy());
            packets.push((key, p));
        }
        Ok(packets)
    }
}
