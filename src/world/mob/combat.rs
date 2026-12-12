//! Protocol 29 projectile flight, collision and explosion effects.
mod arrow;
mod dispenser;
mod splash;
use super::{BlockPos, Coord, Mob, MobPlayer, World, mob_list};
use crate::play::Hit;
use anyhow::Result;
use std::collections::{BTreeSet, HashMap, HashSet};

#[derive(Default)]
pub(crate) struct MobEvents {
    pub records: Vec<(BlockPos, i16)>,
    pub hits: Vec<(i32, Hit)>,
    pub pearls: Vec<(i32, [f64; 3])>,
    pub doses: Vec<(i32, crate::play::SplashHit)>,
    pub targeted: Vec<(i32, Vec<u8>)>,
    pub packets: Vec<(Coord, Vec<u8>)>,
}
pub(super) fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2])
}
pub(super) fn column(p: [f64; 3]) -> Coord {
    (
        (p[0].floor() as i32).div_euclid(16),
        (p[2].floor() as i32).div_euclid(16),
    )
}
pub(super) fn cell([x, y, z]: [f64; 3]) -> Option<BlockPos> {
    (0.0..256.).contains(&y).then(|| BlockPos {
        x: x.floor() as i32,
        y: y.floor() as u8,
        z: z.floor() as i32,
    })
}
pub(crate) struct Projectile {
    id: i32,
    kind: u8,
    owner: i32,
    pos: [f64; 3],
    velocity: [f64; 3],
    age: u16,
    lodged: Option<BlockPos>,
    arrow: Option<arrow::Arrow>,
    skeleton_arrow: bool,
    hand_thrower: Option<String>,
    splash: Option<i16>,
    acceleration: [f64; 3],
    viewers: HashSet<i32>,
}
impl Projectile {
    fn publish_velocity(&self, out: &mut MobEvents) {
        let packet = crate::protocol::velocity(self.id, self.velocity);
        out.targeted
            .extend(self.viewers.iter().map(|id| (*id, packet.clone())));
    }
    fn destroy(&self) -> Vec<u8> {
        let mut p = vec![0x1d];
        p.extend(self.id.to_be_bytes());
        p
    }
    fn update_viewers(&mut self, subscriptions: &HashMap<i32, (Coord, i32)>, out: &mut MobEvents) {
        let (cx, cz) = column(self.pos);
        let visible = |id: &i32| {
            subscriptions
                .get(id)
                .is_some_and(|&((x, z), r)| (cx - x).abs() <= r && (cz - z).abs() <= r)
        };
        let destroy = self.destroy();
        self.viewers.retain(|id| {
            if visible(id) {
                true
            } else {
                out.targeted.push((*id, destroy.clone()));
                false
            }
        });
        for id in subscriptions.keys().filter(|id| visible(id)) {
            if self.viewers.insert(*id) {
                out.targeted.push((*id, self.spawn()));
            }
        }
    }
    fn spawn(&self) -> Vec<u8> {
        let mut p = vec![0x17];
        p.extend(self.id.to_be_bytes());
        p.push(self.kind);
        for x in self.pos {
            p.extend(((x * 32.).floor() as i32).to_be_bytes());
        }
        // Hand-thrown projectiles without object data send velocity separately.
        let data = if matches!(self.kind, 61 | 62 | 65 | 75) {
            0
        } else {
            self.splash.map_or(self.owner, i32::from)
        };
        p.extend(data.to_be_bytes());
        if data == 0 {
            if self.kind != 64 {
                p.extend(crate::protocol::velocity(self.id, self.velocity));
            }
        } else {
            for v in if matches!(self.kind, 63 | 64) {
                self.acceleration
            } else {
                self.velocity
            } {
                p.extend(((v.clamp(-3.9, 3.9) * 8000.) as i16).to_be_bytes());
            }
        }
        if self.lodged.is_none() && self.arrow.as_ref().is_some_and(|a| a.fire > 0) {
            p.extend(crate::protocol::flags_packet(self.id, 1));
        }
        p
    }
}
impl World {
    pub(super) fn projectile_blocked(&self, pos: [f64; 3]) -> bool {
        let Some(p) = cell(pos) else { return true };
        !self.contains(p)
            || self.any_collision_box(p, |lo, hi| {
                (0..3).all(|axis| (lo[axis]..hi[axis]).contains(&pos[axis]))
            })
    }
    pub(super) fn clear_ray(&self, from: [f64; 3], to: [f64; 3]) -> bool {
        let n = (distance(from, to) * 8.).ceil() as usize;
        (1..n).all(|i| {
            !self.projectile_blocked(std::array::from_fn(|a| {
                from[a] + (to[a] - from[a]) * i as f64 / n as f64
            }))
        })
    }
    pub(crate) fn deflect_fireball(
        &mut self,
        id: i32,
        actor: i32,
        pose: crate::play::Pose,
    ) -> Option<MobEvents> {
        let shot = self
            .projectiles
            .iter_mut()
            .find(|s| s.id == id && s.kind == 63)?;
        if !shot.viewers.contains(&actor) || distance(shot.pos, pose.pos) >= 6. {
            return None;
        }
        let [yaw, pitch] = pose.look.map(|a| f64::from(a).to_radians());
        shot.velocity = [
            -yaw.sin() * pitch.cos(),
            -pitch.sin(),
            yaw.cos() * pitch.cos(),
        ];
        shot.acceleration = shot.velocity.map(|v| v * 0.1);
        shot.owner = actor;
        let mut events = MobEvents::default();
        shot.publish_velocity(&mut events);
        Some(events)
    }

    pub(super) fn aim_ghast(
        &mut self,
        mob: &Mob,
        tag: &mut super::Tags,
        target: [f64; 3],
        ticks: i64,
        out: &mut MobEvents,
    ) -> i64 {
        use fastnbt::Value;
        let old = tag
            .get("KousakaGhastAim")
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .clamp(0, 19);
        let progress = old + ticks.max(0);
        let [x, y, z] = mob.pos;
        // The original sound coordinates truncate toward zero even at negative X.
        let pos = BlockPos {
            x: x as i32,
            y: y as u8,
            z: z as i32,
        };
        let mut sound = |kind| {
            out.packets
                .push((pos.column(), crate::protocol::world_effect(pos, kind, 0)))
        };
        if old < 11 && progress >= 11 {
            sound(1007);
        }
        if progress >= 20 {
            sound(1008);
            tag.remove("KousakaGhastAim");
            self.shoot(mob, target, 63, out);
            (60 - progress).max(0)
        } else {
            tag.insert("KousakaGhastAim".into(), Value::Byte(progress as i8));
            0
        }
    }

    pub(super) fn shoot(&mut self, mob: &Mob, target: [f64; 3], kind: u8, out: &mut MobEvents) {
        if self.projectiles.len() >= 1024 {
            return;
        }
        let mut pos = mob.pos;
        pos[1] += if mob.kind == 56 { 2. } else { 1.4 };
        let mut aim = [
            target[0] - pos[0],
            target[1] + 0.9 - pos[1],
            target[2] - pos[2],
        ];
        let range = aim[0].hypot(aim[2]);
        if kind == 63 {
            // Aim from the center, launch four blocks ahead of it.
            let (dx, dz) = if range > 0. {
                (aim[0] / range, aim[2] / range)
            } else {
                let yaw = f64::from(mob.yaw).to_radians();
                (-yaw.sin(), yaw.cos())
            };
            pos[0] += 4. * dx;
            pos[2] += 4. * dz;
            pos[1] += 0.5;
        }
        if kind == 61 {
            let yaw = f64::from(mob.yaw).to_radians();
            pos[0] -= 0.16 * yaw.cos();
            pos[1] = mob.pos[1] + 1.43;
            pos[2] -= 0.16 * yaw.sin();
            aim[1] = target[1] - mob.pos[1] + 0.2 * range - 1.;
        }
        if kind == 60 {
            aim[1] += range * 0.045;
        }
        let len = distance(aim, [0.; 3]).max(0.001);
        let speed = if kind == 60 {
            1.65
        } else if kind == 61 {
            1.6
        } else {
            0.1
        };
        let id = self.entity_id();
        let mut velocity = aim.map(|x| x * speed / len);
        if kind == 61 {
            super::snow::scatter(self.dimension_seed, id, &mut velocity);
        }
        let mut shot = Projectile {
            id,
            kind,
            owner: mob.id,
            pos,
            velocity: if kind == 63 { [0.; 3] } else { velocity },
            age: 0,
            acceleration: if matches!(kind, 63 | 64) {
                velocity
            } else {
                [0.; 3]
            },
            lodged: None,
            arrow: None,
            hand_thrower: None,
            skeleton_arrow: mob.kind == 51 && kind == 60,
            splash: None,
            viewers: HashSet::new(),
        };
        shot.update_viewers(&self.subscriptions, out);
        self.projectiles.push(shot);
    }
    pub(crate) fn step_projectiles(
        &mut self,
        ticks: u32,
        players: &[MobPlayer],
    ) -> Result<MobEvents> {
        let mut out = MobEvents::default();
        if self.projectiles.is_empty() {
            return Ok(out);
        }
        let colliders: Vec<_> = self.loaded_mobs().filter(|m| m.health > 0).collect();
        for mut shot in std::mem::take(&mut self.projectiles) {
            shot.update_viewers(&self.subscriptions, &mut out);
            let reflector = if shot.kind == 63 {
                players.iter().find(|p| p.id == shot.owner)
            } else {
                None
            };
            let original = column(shot.pos);
            let was_lodged = shot.lodged;
            let old_age = shot.age;
            let mut ended = false;
            let mut removed_at_impact = false;
            for _ in 0..ticks.min(40) {
                if let Some(arrow) = shot.arrow.as_mut()
                    && arrow.fire > 0
                {
                    let wet = cell(shot.pos).is_some_and(|p| matches!(self.block(p).0, 8 | 9));
                    arrow.fire = if wet { 0 } else { arrow.fire - 1 };
                    if arrow.fire == 0 {
                        let packet = crate::protocol::flags_packet(shot.id, 0);
                        out.targeted
                            .extend(shot.viewers.iter().map(|id| (*id, packet.clone())));
                    }
                }
                if let Some(p) = shot.lodged {
                    shot.age += 1;
                    if shot.age >= 1200 || !self.contains(p) {
                        ended = true;
                        break;
                    }
                    let dislodged = shot.arrow.as_ref().map_or_else(
                        || !self.projectile_blocked(shot.pos),
                        |a| self.block(p) != a.tile,
                    );
                    if dislodged {
                        shot.velocity = shot.velocity.map(|v| v * 0.18);
                        shot.age = 0;
                        shot.lodged = None;
                    } else {
                        continue;
                    }
                }
                let tick_origin = shot.pos;
                let mut struck = None;
                let mut direct_hit = None;
                let mut block_face = None;
                let steps = (distance(shot.velocity, [0.; 3]) * 12.).ceil().max(1.) as usize;
                for _ in 0..steps {
                    for a in 0..3 {
                        shot.pos[a] += shot.velocity[a] / steps as f64;
                    }
                    if self.projectile_blocked(shot.pos) {
                        block_face = cell(std::array::from_fn(|i| {
                            shot.pos[i] - shot.velocity[i] / steps as f64
                        }));
                        if shot.kind == 60
                            && let Some(p) = cell(shot.pos)
                            && self.contains(p)
                        {
                            shot.lodged = Some(p);
                            if let Some(a) = &mut shot.arrow {
                                // The reference saves the shaft just in front of the struck face.
                                // Find contact inside the last short segment, including slabs.
                                let mut outside = std::array::from_fn(|axis| {
                                    shot.pos[axis] - shot.velocity[axis] / steps as f64
                                });
                                let mut inside = shot.pos;
                                for _ in 0..12 {
                                    let middle = std::array::from_fn(|axis| {
                                        (outside[axis] + inside[axis]) * 0.5
                                    });
                                    if self.projectile_blocked(middle) {
                                        inside = middle;
                                    } else {
                                        outside = middle;
                                    }
                                }
                                let len = distance(inside, tick_origin).max(0.000001);
                                shot.velocity =
                                    std::array::from_fn(|axis| inside[axis] - tick_origin[axis]);
                                shot.pos = std::array::from_fn(|axis| {
                                    inside[axis] - 0.05 * shot.velocity[axis] / len
                                });
                                a.tile = self.block(p);
                                a.critical = false;
                            } else {
                                shot.velocity = [0.; 3];
                            }
                            shot.age = 0;
                            break;
                        }
                        ended = true;
                    } else if shot.kind == 60
                        && let Some(id) = self
                            .crystals
                            .values()
                            .find(|c| {
                                (c.pos[0] - shot.pos[0]).abs() <= 1.
                                    && (c.pos[2] - shot.pos[2]).abs() <= 1.
                                    && (c.pos[1] - 0.15..=c.pos[1] + 2.).contains(&shot.pos[1])
                            })
                            .map(|c| c.id)
                    {
                        self.detonate_crystal(id, players, &mut out)?;
                        ended = true;
                    } else if let Some(p) = players.iter().find(|p| {
                        ((shot.age >= 5 && shot.kind != 63)
                            || (p.id != shot.owner
                                && !shot
                                    .arrow
                                    .as_ref()
                                    .is_some_and(|a| a.shooter.eq_ignore_ascii_case(&p.name))))
                            && {
                                let pad = if shot.splash.is_some()
                                    || shot.kind == 63
                                    || shot.hand_thrower.is_some()
                                {
                                    0.3
                                } else {
                                    0.1
                                };
                                (p.pos[0] - shot.pos[0]).abs() <= 0.3 + pad
                                    && (p.pos[2] - shot.pos[2]).abs() <= 0.3 + pad
                                    && (p.pos[1] - pad..p.pos[1] + 1.8 + pad).contains(&shot.pos[1])
                            }
                    }) {
                        struck = Some(p.id);
                        if !self.creative
                            && !matches!(shot.kind, 61 | 62 | 65 | 75)
                            && shot.splash.is_none()
                        {
                            if shot.kind == 63 {
                                direct_hit = Some(out.hits.len());
                            }
                            let cause = if matches!(shot.kind, 63 | 64) {
                                crate::play::Cause::Fireball { blast: 0 }
                            } else {
                                crate::play::Cause::Projectile
                            };
                            out.hits.push((
                                p.id,
                                Hit {
                                    receipt: None,
                                    damage: cause
                                        .hit(if let Some(arrow) = &shot.arrow {
                                            let amount = shot.impact_damage()?;
                                            if arrow.shooter.is_empty() {
                                                amount / 2 + 1
                                            } else {
                                                amount
                                            }
                                        } else if shot.skeleton_arrow {
                                            // As with unenchanted shafts, use speed at impact.
                                            let normal = (2. * distance(shot.velocity, [0.; 3]))
                                                .ceil()
                                                as i16;
                                            self.hostile_damage(normal)
                                        } else if shot.kind == 60 {
                                            2
                                        } else if shot.kind == 64 {
                                            if shot.owner == 0 {
                                                5
                                            } else {
                                                self.hostile_damage(5)
                                            }
                                        } else {
                                            4
                                        })
                                        .with_attacker(shot.owner),
                                    source: std::array::from_fn(|a| shot.pos[a] - shot.velocity[a]),
                                    impulse: None,
                                    weapon: shot.weapon_impact(),
                                },
                            ));
                        }
                        ended = true;
                    } else if let Some((m, part)) = colliders.iter().find_map(|m| {
                        if m.id == shot.owner {
                            return None;
                        }
                        if m.kind == 63 {
                            return (1..=7)
                                .find(|&part| m.dragon_part_distance(part, shot.pos) < 0.1)
                                .map(|part| (m, part));
                        }
                        let [w, h, _] = m.half_size();
                        let pad = if shot.splash.is_some()
                            || matches!(shot.kind, 61 | 62 | 65 | 75) && shot.owner != 0
                        {
                            0.3
                        } else {
                            0.1
                        };
                        ((m.pos[0] - shot.pos[0]).abs() <= w + pad
                            && (m.pos[2] - shot.pos[2]).abs() <= w + pad
                            && (m.pos[1] - pad..m.pos[1] + 2. * h + pad).contains(&shot.pos[1]))
                        .then_some((m, 0))
                    }) {
                        struck = Some(m.id);
                        let mut amount = match shot.kind {
                            62 | 65 | 73 | 75 => 0,
                            61 if m.kind == 61 => 3,
                            61 => 0,
                            60 if shot.arrow.is_some() => shot.impact_damage()?,
                            60 if shot.skeleton_arrow && matches!(m.kind, 97 | 99) => {
                                (2. * distance(shot.velocity, [0.; 3])).ceil() as i16
                            }
                            60 => 3,
                            63 if m.kind == 56 && reflector.is_some() => {
                                i16::try_from(m.health).unwrap_or(i16::MAX)
                            }
                            64 if matches!(m.kind, 56 | 57 | 61 | 62) || m.potency(12) > 0 => 0,
                            _ => 5,
                        };
                        if part > 1 {
                            amount = 1 + amount / 4;
                        }
                        let shooter = shot
                            .arrow
                            .as_ref()
                            .map(|a| a.shooter.as_str())
                            .filter(|s| !s.is_empty())
                            .or(shot.hand_thrower.as_deref())
                            .or_else(|| reflector.map(|p| p.name.as_str()));
                        let thrown =
                            matches!(shot.kind, 61 | 62 | 65) && shot.owner != 0 && m.kind != 63;
                        let origin = crate::play::Pose {
                            pos: std::array::from_fn(|n| shot.pos[n] - shot.velocity[n]),
                            look: [0.; 2],
                        };
                        let returned = matches!(m.kind, 97 | 99)
                            && (shot.skeleton_arrow || shot.kind == 64 && shot.owner != 0);
                        let attacker = if (thrown || returned) && shooter.is_none() {
                            Some(super::MobAttacker::Entity(shot.owner, origin))
                        } else {
                            shooter.map(|name| super::MobAttacker::Player(origin, name))
                        };
                        if thrown && m.kind == 58 && self.dodge_throw(m.id)? {
                            ended = true;
                            break;
                        }
                        if (amount > 0 || thrown)
                            && let Some((k, i, current)) = self.locate_mob(m.id)
                            && let Some(packet) = self.damage_mob(
                                k,
                                i,
                                &current,
                                amount,
                                attacker,
                                shot.weapon_impact(),
                            )?
                        {
                            if shot.kind == 61
                                && thrown
                                && shooter.is_none()
                                && matches!(current.kind, 51 | 52 | 57 | 59..=61)
                            {
                                self.golem_targets.insert(current.id, shot.owner);
                            }
                            if (current.kind == 56 && reflector.is_some())
                                || ((thrown || returned) && current.health <= i32::from(amount))
                            {
                                let mut hurt = vec![0x26];
                                hurt.extend(current.id.to_be_bytes());
                                hurt.push(2);
                                out.packets.push((k, hurt));
                            }
                            out.packets.push(packet);
                        }
                        ended = true;
                    }
                    if ended {
                        break;
                    }
                }
                shot.age += 1;
                if ended {
                    // Java peers land at the start of the impact tick, before substeps.
                    if shot.kind == 65 && cell(shot.pos).is_some_and(|p| self.contains(p)) {
                        out.pearls.push((shot.owner, tick_origin));
                    }
                    if (matches!(shot.kind, 62 | 75) || shot.owner == 0 && shot.kind == 64)
                        && cell(tick_origin).is_some_and(|p| self.contains(p))
                    {
                        removed_at_impact = self.dispenser_impact(
                            &shot,
                            original,
                            tick_origin,
                            block_face,
                            &mut out,
                        )?;
                    }
                    if let Some(damage) = shot.splash
                        && cell(shot.pos).is_some_and(|p| self.contains(p))
                    {
                        self.splash_impact(
                            tick_origin,
                            damage,
                            struck,
                            shot.owner,
                            players,
                            &mut out,
                        )?;
                    }
                    if shot.kind == 63 && cell(shot.pos).is_some_and(|p| self.contains(p)) {
                        // Player contact uses the position at the start of the hit tick.
                        let center = if direct_hit.is_some() {
                            tick_origin
                        } else {
                            shot.pos
                        };
                        self.explode(center, 1., None, players, &mut out)?;
                        // One player can receive both sources from this same shot.
                        if let Some(i) = direct_hit
                            && let Some(j) =
                                (i + 1..out.hits.len()).find(|&j| out.hits[j].0 == out.hits[i].0)
                        {
                            let (_, blast) = out.hits.remove(j);
                            out.hits[i].1.include_fireball_blast(blast);
                        }
                    }
                    break;
                }
                if shot.lodged.is_some() {
                    continue;
                }
                if matches!(shot.kind, 60..=62 | 65 | 73 | 75) {
                    shot.velocity = shot.velocity.map(|v| v * 0.99);
                    shot.velocity[1] -= match shot.kind {
                        61 | 62 | 65 => 0.03,
                        75 => 0.07,
                        _ => 0.05,
                    };
                } else {
                    shot.velocity =
                        std::array::from_fn(|a| (shot.velocity[a] + shot.acceleration[a]) * 0.95);
                }
                if shot.age >= 200 {
                    ended = true;
                    break;
                }
            }
            if reflector.is_some() && !ended && shot.age != old_age {
                shot.publish_velocity(&mut out);
            }
            if shot.persistent() {
                if !removed_at_impact {
                    self.save_projectile_motion(&shot, original, ended)?;
                }
                if !ended
                    && (was_lodged != shot.lodged
                        || (shot.lodged.is_none() && old_age / 5 != shot.age / 5))
                {
                    let mut p = vec![0x22];
                    p.extend(shot.id.to_be_bytes());
                    for v in shot.pos {
                        p.extend(((v * 32.).floor() as i32).to_be_bytes());
                    }
                    let [x, y, z] = shot.velocity;
                    p.push((x.atan2(z).to_degrees() * 256. / 360.) as i32 as u8);
                    p.push((y.atan2(x.hypot(z)).to_degrees() * 256. / 360.) as i32 as u8);
                    if shot.lodged.is_none() {
                        p.extend(crate::protocol::velocity(shot.id, shot.velocity));
                    }
                    for id in &shot.viewers {
                        out.targeted.push((*id, p.clone()));
                    }
                }
            }
            if ended {
                let p = shot.destroy();
                for id in shot.viewers {
                    out.targeted.push((id, p.clone()));
                }
            } else {
                self.projectiles.push(shot);
            }
        }
        Ok(out)
    }
    pub(in crate::world) fn blast_impact(
        &self,
        center: [f64; 3],
        pos: [f64; 3],
        radius: f32,
    ) -> f64 {
        let d = distance(center, pos) / (2. * f64::from(radius));
        if d >= 1. {
            return 0.;
        }
        let mut exposed = 0;
        for x in [-0.28, 0., 0.28] {
            for z in [-0.28, 0., 0.28] {
                for y in [0.1, 0.85, 1.6] {
                    if self.clear_ray(
                        [pos[0] + x, pos[1] + y, pos[2] + z],
                        [center[0], center[1] + 0.1, center[2]],
                    ) {
                        exposed += 1;
                    }
                }
            }
        }
        (1. - d) * f64::from(exposed) / 27.
    }
    pub(crate) fn explode(
        &mut self,
        center: [f64; 3],
        radius: f32,
        source: Option<(Coord, usize, i32)>,
        players: &[MobPlayer],
        out: &mut MobEvents,
    ) -> Result<()> {
        let mut records = BTreeSet::new();
        let mut rng = getrandom::u32().map_err(|_| anyhow::anyhow!("random source unavailable"))?;
        for x in -7..=8 {
            for y in -7..=8 {
                for z in -7..=8 {
                    if [x, y, z].iter().all(|n| (-6..=7).contains(n)) {
                        continue;
                    }
                    let dir = [x, y, z].map(|n| f64::from(n) - 0.5);
                    let len = distance(dir, [0.; 3]);
                    let mut pos = center;
                    rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
                    let mut power =
                        f64::from(radius) * (0.7 + 0.6 * f64::from(rng) / f64::from(u32::MAX));
                    while power > 0. {
                        let Some(p) = cell(pos) else { break };
                        if !self.contains(p) {
                            break;
                        }
                        let id = self.block(p).0;
                        if id != 0 {
                            power -= (resistance(id) + 0.3) * 0.3;
                        }
                        if power > 0. {
                            records.insert(p);
                        }
                        for a in 0..3 {
                            pos[a] += dir[a] / len * 0.3;
                        }
                        power -= 0.225;
                    }
                }
            }
        }
        let amount = |impact: f64| {
            ((impact * impact + impact) * 0.5 * 8. * 2. * f64::from(radius) + 1.) as i16
        };
        let mut hits = Vec::new();
        if !self.creative {
            for p in players {
                let impact = self.blast_impact(center, p.pos, radius);
                if impact > 0. {
                    let diff = [
                        p.pos[0] - center[0],
                        p.pos[1] + 1.62 - center[1],
                        p.pos[2] - center[2],
                    ];
                    let len = distance(diff, [0.; 3]).max(0.001);
                    hits.push((
                        p.id,
                        Hit {
                            receipt: None,
                            damage: crate::play::Cause::Blast.hit(amount(impact)),
                            source: center,
                            impulse: Some(diff.map(|v| v * impact / len)),
                            weapon: Default::default(),
                        },
                    ));
                }
            }
        }
        let victims: Vec<_> = self
            .loaded_mobs()
            .filter(|m| source.is_none_or(|(_, _, id)| id != m.id) && m.health > 0)
            .filter_map(|m| {
                if m.kind == 63
                    && let Some((_, _, id)) = source
                    && self.crystals.contains_key(&id)
                    && self.nearest_crystal(m.pos) == Some(id)
                {
                    return Some((m.id, 10));
                }
                let impact = self.blast_impact(center, m.pos, radius);
                (impact > 0.).then(|| (m.id, amount(impact)))
            })
            .collect();
        let remove = source.map(|(key, index, _)| (key, index));
        let impulses = self.tnt_impulses(center, radius);
        let changes = self.blast_blocks(&records, remove)?;
        self.push_tnt(impulses, out)?;
        if let Some((_, _, id)) = source {
            self.reacting_mobs.remove(&id);
            self.crystals.remove(&id);
        }
        if let Some((key, _)) = remove
            && mob_list(&self.columns[&key].level).next().is_none()
        {
            self.mob_columns.remove(&key);
        }
        let mut packet = vec![0x3c];
        for v in center {
            packet.extend(v.to_be_bytes());
        }
        packet.extend(radius.to_be_bytes());
        packet.extend((records.len() as i32).to_be_bytes());
        let base = center.map(|v| v as i32);
        for p in records {
            for (n, b) in [p.x, i32::from(p.y), p.z].into_iter().zip(base) {
                packet.push((n - b) as i8 as u8);
            }
        }
        out.packets.push((column(center), packet));
        out.packets.extend(changes.changes);
        out.records.extend(changes.records);
        out.hits.extend(hits);
        for (id, damage) in victims {
            if let Some((k, i, m)) = self.locate_mob(id)
                && let Some(packet) = self.damage_mob(k, i, &m, damage, None, Default::default())?
            {
                out.packets.push(packet);
            }
        }
        Ok(())
    }
}
fn resistance(id: u16) -> f64 {
    match id {
        7 | 49 | 90 | 119 | 120 => 6000.,
        8..=11 => 100.,
        1
        | 4
        | 14..=16
        | 21..=24
        | 41..=45
        | 48
        | 52
        | 56
        | 57
        | 61
        | 62
        | 67
        | 71
        | 73
        | 74
        | 98
        | 101
        | 108
        | 109
        | 112..=114
        | 116
        | 121 => 6.,
        5 | 17 | 47 | 53 | 54 | 58 | 64 | 85 | 107 => 3.,
        2 | 13 | 60 | 82 | 110 => 0.6,
        3 | 12 | 88 => 0.5,
        20 | 89 | 102 | 123 | 124 => 0.3,
        18 | 26 | 35 | 79 => 0.2,
        _ => 0.,
    }
}
