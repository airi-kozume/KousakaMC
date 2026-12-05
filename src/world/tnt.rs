//! Player-primed TNT, its native fuse and the motion visible to protocol-29 clients.
use super::{BlockPos, Column, Coord, MobEvents, MobPlayer, Tags, World, eye::read_vector};
use anyhow::{Context, Result};
use fastnbt::Value;
use std::collections::HashMap;

use super::object::{self, MovingObject, column};

#[derive(Clone)]
pub(super) struct Primed {
    pub id: i32,
    pos: [f64; 3],
    motion: [f64; 3],
    fuse: i16,
    grounded: bool,
    update_age: u32,
    viewers: object::ObjectViewers,
}

impl Primed {
    pub(super) fn ignite(id: i32, p: BlockPos, fuse: i16) -> Result<Self> {
        let random = getrandom::u32().map_err(|_| anyhow::anyhow!("random source unavailable"))?;
        let heading = std::f64::consts::TAU * f64::from(random) / f64::from(u32::MAX);
        Ok(Self {
            id,
            pos: [
                f64::from(p.x) + 0.5,
                f64::from(p.y) + 0.5,
                f64::from(p.z) + 0.5,
            ],
            motion: [0.02 * heading.sin(), 0.2, 0.02 * heading.cos()],
            fuse,
            grounded: false,
            update_age: 0,
            viewers: HashMap::new(),
        })
    }
    fn update_tag(&self, t: &mut Tags) {
        for (key, vec) in [("Pos", self.pos), ("Motion", self.motion)] {
            t.insert(key.into(), Value::List(vec.map(Value::Double).to_vec()));
        }
        t.insert("KousakaRuntimeId".into(), Value::Int(self.id));
        t.insert("OnGround".into(), Value::Byte(i8::from(self.grounded)));
        t.insert("Fuse".into(), Value::Byte(self.fuse.clamp(0, 127) as i8));
    }
    pub(super) fn native(&self) -> Value {
        let mut tag = Tags::from([
            ("id".into(), Value::String("PrimedTnt".into())),
            ("Air".into(), Value::Short(300)),
            ("Fire".into(), Value::Short(-1)),
            ("FallDistance".into(), Value::Float(0.)),
            ("Rotation".into(), Value::List(vec![Value::Float(0.); 2])),
        ]);
        self.update_tag(&mut tag);
        Value::Compound(tag)
    }
    fn sync(&mut self, world: &World, out: &mut MobEvents, end: bool) {
        MovingObject {
            id: self.id,
            kind: 50,
            yaw: 0,
            pos: self.pos,
            motion: self.motion,
        }
        .track(
            world,
            &mut self.viewers,
            out,
            (self.update_age >= 10).then_some(4),
            end,
            &[],
        );
        if self.update_age >= 10 {
            self.update_age = 0;
        }
    }
    fn move_tick(&mut self, world: &mut World) -> Result<()> {
        let half = f64::from(0.98_f32) * 0.5;
        self.motion[1] -= 0.04;
        for axis in [1, 0, 2] {
            let move_by = world.clip_entity(self.pos, [half; 3], axis, self.motion[axis])?;
            let hit = (move_by - self.motion[axis]).abs() > 1e-8;
            if axis == 1 {
                self.grounded = hit && self.motion[axis] < 0.;
            }
            self.pos[axis] += move_by;
            if hit {
                self.motion[axis] = 0.;
            }
        }
        for v in &mut self.motion {
            *v *= 0.98;
        }
        if self.grounded {
            self.motion[0] *= 0.7;
            self.motion[2] *= 0.7;
        }
        self.fuse -= 1;
        self.update_age += 1;
        Ok(())
    }
}

impl World {
    pub(super) fn index_tnt(&mut self, key: Coord, col: &mut Column) {
        let Some(Value::List(entities)) = col.extra.get_mut("Entities") else {
            return;
        };
        for entity in entities {
            let Value::Compound(tag) = entity else {
                continue;
            };
            if !matches!(tag.get("id"),Some(Value::String(name)) if name=="PrimedTnt") {
                continue;
            }
            let Some(pos) = read_vector(tag, "Pos") else {
                continue;
            };
            let Some(motion) = read_vector(tag, "Motion") else {
                continue;
            };
            if column(pos) != key {
                continue;
            }
            let id = self.entity_id();
            let fuse = tag
                .get("Fuse")
                .and_then(Value::as_i64)
                .unwrap_or(0)
                .clamp(0, 127) as i16;
            let grounded = tag.get("OnGround").and_then(Value::as_i64) == Some(1);
            tag.insert("KousakaRuntimeId".into(), Value::Int(id));
            self.primed.insert(
                id,
                Primed {
                    id,
                    pos,
                    motion: motion.map(|v| v.clamp(-3.9, 3.9)),
                    fuse,
                    grounded,
                    update_age: 0,
                    viewers: HashMap::new(),
                },
            );
        }
    }
    pub(super) fn forget_tnt(&mut self, key: Coord) {
        self.primed.retain(|_, t| column(t.pos) != key);
    }
    fn advance_tnt(
        &mut self,
        active: &mut Primed,
        ticks: u32,
        players: &[MobPlayer],
        out: &mut MobEvents,
    ) -> Result<bool> {
        let old = column(active.pos);
        let mut next = active.clone();
        next.sync(self, out, false);
        for _ in 0..ticks.min(128) {
            next.move_tick(self)?;
            if next.fuse < 0 {
                break;
            }
        }
        let index =
            object::record(&self.columns[&old].level, next.id).context("missing primed TNT")?;
        if next.fuse < 0 {
            self.explode(next.pos, 4., Some((old, index, next.id)), players, out)?;
            next.sync(self, out, true);
            return Ok(true);
        }
        let dest = column(next.pos);
        self.store_object(old, dest, index, |tag| next.update_tag(tag))?;
        next.sync(self, out, false);
        *active = next;
        Ok(false)
    }
    pub(super) fn tnt_impulses(&self, center: [f64; 3], radius: f32) -> Vec<(i32, [f64; 3])> {
        self.primed
            .values()
            .filter_map(|charge| {
                let diff: [f64; 3] = std::array::from_fn(|i| charge.pos[i] - center[i]);
                let length = diff[0].hypot(diff[1]).hypot(diff[2]);
                if length < 0.001 {
                    return None;
                }
                let impact = self.blast_impact(center, charge.pos, radius);
                (impact > 0.).then_some((charge.id, diff.map(|x| x * impact / length)))
            })
            .collect()
    }
    pub(super) fn push_tnt(
        &mut self,
        impulses: Vec<(i32, [f64; 3])>,
        out: &mut MobEvents,
    ) -> Result<()> {
        for (id, impulse) in impulses {
            let Some(t) = self.primed.get_mut(&id) else {
                continue;
            };
            for (v, add) in t.motion.iter_mut().zip(impulse) {
                *v += add;
            }
            let key = column(t.pos);
            let record =
                object::record(&self.columns[&key].level, id).context("missing displaced TNT")?;
            if let Value::Compound(tag) =
                &mut self.columns.get_mut(&key).unwrap().level.entities()?[record]
            {
                t.update_tag(tag);
            }
            self.dirty_timers.insert(key);
            for viewer in t.viewers.keys() {
                out.targeted
                    .push((*viewer, crate::protocol::velocity(id, t.motion)));
            }
        }
        Ok(())
    }
    pub(crate) fn step_tnt(&mut self, ticks: u32, players: &[MobPlayer]) -> Result<MobEvents> {
        let mut out = MobEvents::default();
        if ticks == 0 {
            return Ok(out);
        }
        // Detonation can prime new blocks. They start their own fuse on the next tick.
        let mut ids: Vec<_> = self.primed.keys().copied().collect();
        ids.sort_unstable();
        for id in ids {
            let Some(mut t) = self.primed.remove(&id) else {
                continue;
            };
            let result = self.advance_tnt(&mut t, ticks, players, &mut out);
            if !matches!(result, Ok(true)) {
                self.primed.insert(id, t);
            }
            result?;
        }
        Ok(out)
    }
}
