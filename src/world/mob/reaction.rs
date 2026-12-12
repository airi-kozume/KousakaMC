//! Tick-rate flight and collision for knockback, livestock panic and mob jumps.
use super::{Coord, Mob, MobEvents, MobPlayer, Tags, World, mob_list};
use crate::play::Pose;
use anyhow::Result;
use fastnbt::Value;

pub(super) fn motion(tag: &Tags) -> [f64; 3] {
    match tag.get("Motion") {
        Some(Value::List(v)) => match v.as_slice() {
            [Value::Double(x), Value::Double(y), Value::Double(z)]
                if [x, y, z].iter().all(|n| n.is_finite()) =>
            {
                [*x, *y, *z].map(|n| n.clamp(-3.9, 3.9))
            }
            _ => [0.; 3],
        },
        _ => [0.; 3],
    }
}

pub(super) fn launch(tag: &mut Tags, velocity: [f64; 3]) {
    tag.insert(
        "Motion".into(),
        Value::List(velocity.map(Value::Double).to_vec()),
    );
    tag.insert("OnGround".into(), Value::Byte(0));
    tag.insert("KousakaRecoil".into(), Value::Byte(1));
}

pub(super) fn hit(tag: &mut Tags, mob: &Mob, attacker: Pose, push: [f64; 3]) -> [f64; 3] {
    let dx = mob.pos[0] - attacker.pos[0];
    let dz = mob.pos[2] - attacker.pos[2];
    let angle = if dx.hypot(dz) < 0.0001 {
        f64::from(attacker.look[0]).to_radians() + std::f64::consts::FRAC_PI_2
    } else {
        dz.atan2(dx)
    };
    let mut v = motion(tag);
    if v[1] == 0. && tag.get("OnGround").and_then(Value::as_i64) == Some(1) {
        v[1] = -0.0784;
    }
    v = [
        0.5 * v[0] + 0.4 * angle.cos(),
        (0.5 * v[1] + 0.4).min(0.4),
        0.5 * v[2] + 0.4 * angle.sin(),
    ];
    for (component, extra) in v.iter_mut().zip(push) {
        *component += extra;
    }
    launch(tag, v);
    tag.remove("KousakaSpiderLeap");
    if matches!(mob.kind, 90..=93 | 96) {
        tag.insert("KousakaPanic".into(), Value::Short(60));
        tag.insert("KousakaFleeAngle".into(), Value::Double(angle));
    }
    v
}

impl Mob {
    pub(super) fn half_size(&self) -> [f64; 3] {
        let (width, height) = match self.kind {
            50 => (0.6, 1.7),
            52 => (1.4, 0.9),
            59 => (0.7, 0.5),
            55 | 62 => {
                let n = 0.6 * f64::from(self.variant.max(1));
                (n, n)
            }
            56 => (4., 4.),
            58 => (0.6, 2.9),
            63 => (16., 8.),
            97 => (0.4, 1.8),
            99 => (1.4, 2.9),
            60 => (0.3, 0.7),
            90 => (0.9, 0.9),
            91 => (0.9, 1.3),
            92 | 96 => (0.9, 1.3),
            93 => (0.3, 0.7),
            94 => (0.95, 0.95),
            95 | 98 => (0.6, 0.8),
            _ => (0.6, 1.8),
        };
        let scale = if self.age < 0 { 0.25 } else { 0.5 };
        [width * scale, height * scale, width * scale]
    }
}

impl World {
    pub(super) fn spider_leap(&self, mob: &Mob, target: [f64; 3]) -> Option<[f64; 3]> {
        let dx = target[0] - mob.pos[0];
        let dz = target[2] - mob.pos[2];
        let range = dx.hypot(dz);
        if !(2.0..6.0).contains(&range)
            || (target[1] - mob.pos[1]).abs() > 2.
            || !self.can_stand(mob, mob.pos[0], mob.pos[1], mob.pos[2])
        {
            return None;
        }
        Some([0.42 * dx / range, 0.4, 0.42 * dz / range])
    }
    pub(crate) fn step_reactions(
        &mut self,
        ticks: u32,
        players: &[MobPlayer],
    ) -> Result<MobEvents> {
        let mut events = MobEvents::default();
        if ticks == 0 || self.reacting_mobs.is_empty() {
            return Ok(events);
        }
        for (id, key) in self.reacting_mobs.clone() {
            let found = self
                .columns
                .get(&key)
                .and_then(|c| mob_list(&c.level).find(|(_, _, m)| m.id == id))
                .map(|(i, t, m)| (i, t.clone(), m));
            let Some((index, mut t, mob)) = found else {
                self.reacting_mobs.remove(&id);
                continue;
            };
            let half = mob.half_size();
            let mut center = mob.pos;
            center[1] += half[1];
            let mut v = motion(&t);
            let mut grounded = t.get("OnGround").and_then(Value::as_i64) == Some(1);
            let mut panic = t
                .get("KousakaPanic")
                .and_then(Value::as_i64)
                .unwrap_or(0)
                .clamp(0, 60);
            let mut angle = t
                .get("KousakaFleeAngle")
                .and_then(Value::as_f64)
                .unwrap_or(0.);
            let mut yaw = mob.yaw;
            let leap = t.get("KousakaSpiderLeap").and_then(Value::as_i64) == Some(1);
            let mut lift = t
                .get("KousakaLiftPeak")
                .and_then(Value::as_f64)
                .filter(|y| y.is_finite());
            let mut fall = 0;
            let countering = !leap && lift.is_none() && self.golem_targets.contains_key(&id);
            let victim = if leap && !self.creative {
                self.mob_targets
                    .get(&id)
                    .and_then(|target| players.iter().find(|p| p.id == *target))
            } else {
                None
            };
            let mut cooldown = t
                .get("AttackTime")
                .and_then(Value::as_i64)
                .unwrap_or(0)
                .max(0);
            let mut active = true;
            let mut simulated = 0i64;
            for _ in 0..ticks.min(20) {
                simulated += 1;
                if panic > 0 && grounded {
                    // Short runs with changing headings keep a frightened animal moving around obstructions.
                    if panic % 16 == 0 {
                        let phase = (f64::from(id) * 1.73 + panic as f64).sin();
                        angle += phase * 1.25;
                    }
                    v[0] = 0.29 * angle.cos();
                    v[2] = 0.29 * angle.sin();
                    yaw = (angle.to_degrees() - 90.) as f32;
                }
                let mut blocked = false;
                for axis in [1, 0, 2] {
                    let d = self.clip_entity(center, half, axis, v[axis])?;
                    center[axis] += d;
                    if axis == 1 {
                        grounded = d != v[axis] && v[axis] < 0.;
                    }
                    if d != v[axis] {
                        v[axis] = 0.;
                        blocked |= axis != 1;
                    }
                }
                cooldown = (cooldown - 1).max(0);
                if cooldown == 0
                    && let Some(p) = victim
                {
                    let feet = center[1] - half[1];
                    if (p.pos[0] - center[0]).hypot(p.pos[2] - center[2]) < 2.
                        && feet < p.pos[1] + 1.8
                        && feet + 2. * half[1] > p.pos[1]
                        && self.clear_ray(center, [p.pos[0], p.pos[1] + 0.9, p.pos[2]])
                    {
                        events.hits.push((
                            p.id,
                            crate::play::Hit {
                                receipt: None,
                                damage: crate::play::Cause::Melee
                                    .hit(self.hostile_damage(2))
                                    .with_attacker(mob.id),
                                source: [center[0], feet, center[2]],
                                impulse: None,
                                weapon: Default::default(),
                            },
                        ));
                        cooldown = 20;
                    }
                }
                if blocked && panic > 0 {
                    angle += std::f64::consts::FRAC_PI_2;
                }
                let first_lift = t.remove("KousakaLiftStart").is_some();
                if let Some(peak) = lift {
                    let feet = center[1] - half[1];
                    let at = super::BlockPos {
                        x: center[0].floor() as i32,
                        y: feet.floor() as u8,
                        z: center[2].floor() as i32,
                    };
                    let water = matches!(self.block(at).0, 8 | 9);
                    if grounded || water {
                        if !water && !matches!(mob.kind, 61 | 62) {
                            fall = (peak - feet - 3.).ceil() as i16;
                        }
                        lift = None;
                        t.remove("KousakaLiftPeak");
                    } else {
                        lift = Some(peak.max(feet));
                        t.insert("KousakaLiftPeak".into(), Value::Double(peak.max(feet)));
                    }
                }
                // A mob pursuing a snow golem slows its backward slide in the
                // air. In the flat-field duel it lands about 1.2 blocks back.
                let drag = if grounded || first_lift || countering && v[1] > 0.32 {
                    0.546
                } else {
                    0.91
                };
                v[0] *= drag;
                v[2] *= drag;
                if countering {
                    let braking = (1. - 0.02 / v[0].hypot(v[2]).max(0.02)).max(0.);
                    v[0] *= braking;
                    v[2] *= braking;
                }
                v[1] = (v[1] - 0.08) * 0.98;
                if first_lift {
                    events.packets.push((key, crate::protocol::velocity(id, v)));
                }
                panic = (panic - 1).max(0);
                active = center[1] > -64. && (panic > 0 || !grounded || v[0].hypot(v[2]) > 0.02);
                if !active {
                    break;
                }
            }
            let mut pos = [center[0], center[1] - half[1], center[2]];
            // Subtracting a silverfish's 0.35 half-height can turn a landing
            // at Y 4 into 3.9999999999999996, leaving it stuck in the floor.
            if grounded && (pos[1] - pos[1].round()).abs() < 1e-9 {
                pos[1] = pos[1].round();
            }
            t.insert("Pos".into(), Value::List(pos.map(Value::Double).to_vec()));
            t.insert("Motion".into(), Value::List(v.map(Value::Double).to_vec()));
            t.insert(
                "Rotation".into(),
                Value::List(vec![Value::Float(yaw), Value::Float(0.)]),
            );
            t.insert("OnGround".into(), Value::Byte(i8::from(grounded)));
            t.insert("AttackTime".into(), Value::Short(cooldown as i16));
            let elapsed = t
                .get("KousakaMotionTicks")
                .and_then(Value::as_i64)
                .unwrap_or(0);
            t.insert(
                "KousakaMotionTicks".into(),
                Value::Int((elapsed + simulated).min(i64::from(i32::MAX)) as i32),
            );
            let hurt = t.get("HurtTime").and_then(Value::as_i64).unwrap_or(0);
            t.insert(
                "HurtTime".into(),
                Value::Short((hurt - simulated).max(0) as i16),
            );
            if panic > 0 {
                t.insert("KousakaPanic".into(), Value::Short(panic as i16));
                t.insert("KousakaFleeAngle".into(), Value::Double(angle));
            } else {
                t.remove("KousakaPanic");
                t.remove("KousakaFleeAngle");
            }
            if !active {
                t.remove("KousakaRecoil");
                t.remove("KousakaSpiderLeap");
            }
            let dest: Coord = (
                (pos[0].floor() as i32).div_euclid(16),
                (pos[2].floor() as i32).div_euclid(16),
            );
            self.store_moved_mob(key, index, dest, t)?;
            if fall > 0
                && let Some((key, index, current)) = self.locate_mob(id)
                && let Some(packet) =
                    self.damage_mob(key, index, &current, fall, None, Default::default())?
            {
                events.packets.push(packet);
                if current.health <= i32::from(fall) {
                    active = false;
                }
            }
            if active {
                self.reacting_mobs.insert(id, dest);
            } else {
                self.reacting_mobs.remove(&id);
            }
        }
        Ok(events)
    }
}
