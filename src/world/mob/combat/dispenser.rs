//! Projectiles fired horizontally from a protocol-29 dispenser.
use super::{MobEvents, Projectile, arrow::Arrow, distance};
use crate::{
    inventory::Item,
    world::{Tags, World, eye::read_vector, random::Draw},
};
use fastnbt::Value;
use std::collections::HashSet;

impl World {
    pub(in crate::world) fn dispenser_projectile(
        &mut self,
        item: &Item,
        center: [f64; 3],
        dir: [f64; 3],
        draw: &mut Draw,
    ) -> Option<Projectile> {
        if self.projectiles.len() >= 1024 {
            return None;
        }
        let kind = match item.id {
            262 => 60,
            332 => 61,
            344 => 62,
            373 => 73,
            384 => 75,
            385 => 64,
            _ => return None,
        };
        let pos = std::array::from_fn(|i| center[i] + dir[i] * if kind == 64 { 0.9 } else { 0.6 });
        let speed = if matches!(kind, 73 | 75) { 1.375 } else { 1.1 };
        let jitter = |rng: &mut Draw| f64::from(rng.next(1001) + rng.next(1001) - 1000) / 12500.;
        let aim: [f64; 3] = std::array::from_fn(|i| {
            dir[i] + if i == 1 && kind != 64 { 0.1 } else { 0. } + jitter(draw)
        });
        let id = if kind == 60 {
            self.mob_id(0)
        } else {
            self.entity_id()
        };
        Some(Projectile {
            id,
            kind,
            owner: if kind == 60 { id } else { 0 },
            pos,
            velocity: if kind == 64 {
                [0.; 3]
            } else {
                aim.map(|v| v * speed)
            },
            acceleration: if kind == 64 {
                aim.map(|v| v * 0.1 / distance(aim, [0.; 3]))
            } else {
                [0.; 3]
            },
            age: 0,
            lodged: None,
            hand_thrower: None,
            skeleton_arrow: false,
            arrow: (kind == 60).then(|| Arrow {
                shooter: String::new(),
                collectible: true,
                damage: 2.,
                critical: false,
                punch: 0,
                fire: 0,
                tile: (0, 0),
            }),
            splash: (kind == 73).then_some(item.damage),
            viewers: HashSet::new(),
        })
    }
    pub(in crate::world) fn publish_dispenser_projectile(
        &mut self,
        mut shot: Projectile,
        events: &mut MobEvents,
    ) {
        shot.update_viewers(&self.subscriptions, events);
        self.projectiles.push(shot);
    }
}
impl Projectile {
    pub(super) fn native_dispensed(t: &Tags, id: i32, name: &str) -> Option<Self> {
        let mut s = Self::native_splash(t, id)?;
        s.kind = match name {
            "Snowball" => 61,
            "SmallFireball" => 64,
            "ThrownExpBottle" => 75,
            _ => return None,
        };
        s.splash = None;
        if s.kind == 64 {
            s.acceleration = read_vector(t, "KousakaAcceleration").unwrap_or([0.; 3]);
        }
        Some(s)
    }
    pub(super) fn dispensed_record(&self, t: &mut Tags) {
        self.splash_record(t);
        let name = match self.kind {
            61 => "Snowball",
            64 => "SmallFireball",
            75 => "ThrownExpBottle",
            _ => unreachable!(),
        };
        t.insert("id".into(), Value::String(name.into()));
        if self.kind == 64 {
            t.remove("shake");
            t.insert("Fire".into(), Value::Short(20));
            t.insert(
                "KousakaAcceleration".into(),
                Value::List(self.acceleration.map(Value::Double).to_vec()),
            );
        }
    }
}

impl World {
    pub(super) fn dispenser_impact(
        &mut self,
        shot: &Projectile,
        original: crate::world::Coord,
        pos: [f64; 3],
        face: Option<crate::world::BlockPos>,
        out: &mut MobEvents,
    ) -> anyhow::Result<bool> {
        use crate::world::{
            BlockPos,
            ground::experience,
            interaction::{Change, Effects},
        };
        let key = super::column(pos);
        if shot.kind == 62 {
            let mut draw = Draw(crate::world::random::seed()?);
            if draw.next(8) == 0 {
                let count = if draw.next(32) == 0 { 4 } else { 1 };
                let mut chunk = self.columns[&key].clone();
                let mut chicks = Vec::new();
                for _ in 0..count {
                    let mut tag = self.egg_record(93, pos).unwrap();
                    tag.insert("Age".into(), Value::Int(-24000));
                    chicks.push(super::Mob::from_tag(&tag).unwrap());
                    chunk.level.entities()?.push(Value::Compound(tag));
                }
                self.save_transaction([&chunk], None)?;
                self.columns.insert(key, chunk);
                for mob in chicks {
                    self.record_birth(key, mob);
                }
            }
            return Ok(false);
        }
        let mut edits = vec![];
        let mut effects = Effects::default();
        effects.remove_entity = Some((original, self.projectile_index(original, shot.id)?));
        if shot.kind == 64 {
            if let Some(p) = face
                && self.contains(p)
                && self.block(p).0 == 0
            {
                edits.push(Change::new(p, 51, 0));
            }
        } else {
            let mut draw = Draw(crate::world::random::seed()?);
            let total = 3 + draw.next(5) + draw.next(5);
            effects.orbs = experience::split(total)
                .into_iter()
                .map(|n| (pos, n))
                .collect();
        }
        let applied = self.commit_blocks(&edits, effects)?;
        out.packets.extend(applied.changes);
        if shot.kind == 75 {
            let [x, y, z] = pos.map(|n| (n + 0.5).floor() as i32);
            out.packets.push((
                key,
                crate::protocol::world_effect(
                    BlockPos {
                        x,
                        y: y.clamp(0, 255) as u8,
                        z,
                    },
                    2002,
                    0,
                ),
            ));
        }
        Ok(true)
    }
}
