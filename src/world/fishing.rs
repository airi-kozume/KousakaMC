//! Player-owned fishing floats are ephemeral, even when their column is saved.
use super::{BlockPos, MobEvents, MobPlayer, World, ground::column};
use crate::{
    inventory::{Item, PlayerState},
    play::Pose,
    protocol,
};
use anyhow::{Result, ensure};
use std::collections::HashSet;

pub(super) struct Float {
    id: i32,
    pos: [f64; 3],
    velocity: [f64; 3],
    last_sent: [f64; 3],
    lodged: Option<BlockPos>,
    hooked: Option<i32>,
    age: u32,
    bite: u8,
    viewers: HashSet<i32>,
}

impl Float {
    fn launch(id: i32, pose: Pose) -> Result<Self> {
        let [yaw, pitch] = pose.look.map(|angle| f64::from(angle).to_radians());
        let pos = [
            pose.pos[0] - 0.16 * yaw.cos(),
            pose.pos[1] + 1.52,
            pose.pos[2] - 0.16 * yaw.sin(),
        ];
        let mut velocity = [
            -yaw.sin() * pitch.cos(),
            -pitch.sin(),
            yaw.cos() * pitch.cos(),
        ];
        let scatter = super::random::seed()?.to_le_bytes();
        for (i, v) in velocity.iter_mut().enumerate() {
            let noise = f64::from(scatter[2 * i]) + f64::from(scatter[2 * i + 1]) - 255.;
            *v = 1.5 * (*v + noise * 0.000075);
        }
        Ok(Self {
            id,
            pos,
            velocity,
            last_sent: pos,
            lodged: None,
            hooked: None,
            age: 0,
            bite: 0,
            viewers: HashSet::new(),
        })
    }

    fn packet(&self, spawn: bool) -> Vec<u8> {
        let mut packet = vec![if spawn { 0x17 } else { 0x22 }];
        packet.extend(self.id.to_be_bytes());
        if spawn {
            packet.push(90);
        }
        for coord in self.pos {
            packet.extend(((coord * 32.).floor() as i32).to_be_bytes());
        }
        if spawn {
            // The original always writes zero for object data, even to the caster.
            packet.extend(0i32.to_be_bytes());
        } else {
            packet.extend([0, 0]);
        }
        packet.extend(protocol::velocity(self.id, self.velocity));
        packet
    }

    fn sync(&mut self, world: &World, events: &mut MobEvents, moved: bool, end: bool) {
        let (cx, cz) = column(self.pos);
        let visible = |viewer: &i32| {
            !end && world
                .subscriptions
                .get(viewer)
                .is_some_and(|&((x, z), r)| (cx - x).abs() <= r && (cz - z).abs() <= r)
        };
        self.viewers.retain(|viewer| {
            if visible(viewer) {
                return true;
            }
            let mut gone = vec![0x1d];
            gone.extend(self.id.to_be_bytes());
            events.targeted.push((*viewer, gone));
            false
        });
        for &viewer in world.subscriptions.keys().filter(|id| visible(id)) {
            let spawn = self.viewers.insert(viewer);
            if spawn || moved {
                events.targeted.push((viewer, self.packet(spawn)));
            }
        }
    }

    fn advance(
        &mut self,
        world: &mut World,
        owner: &MobPlayer,
        events: &mut MobEvents,
    ) -> Result<()> {
        self.age += 1;
        if let Some(p) = self.lodged {
            if world.block(p).0 != 0 {
                return Ok(());
            }
            self.lodged = None;
        }
        if let Some(id) = self.hooked {
            if let Some(target) = world.line_targets(self.pos).find(|m| m.id == id) {
                self.pos = target.hook_point();
                return Ok(());
            }
            self.hooked = None;
        }
        let mut targets: Vec<_> = world
            .line_targets(self.pos)
            .filter(|m| (m.pos[0] - self.pos[0]).abs() < 4. && (m.pos[2] - self.pos[2]).abs() < 4.)
            .collect();
        // The tracked float stops at the last free flight step on solid contact.
        for i in 1..=16 {
            let at: [f64; 3] = std::array::from_fn(|axis| {
                self.pos[axis] + self.velocity[axis] * f64::from(i) / 16.
            });
            if let Some(p) = cell(at)
                && world
                    .any_collision_box(p, |lo, hi| (0..3).all(|n| at[n] >= lo[n] && at[n] < hi[n]))
            {
                self.velocity = [0.; 3];
                self.lodged = Some(p);
                return Ok(());
            }
            if let Some(m) = targets.iter().find(|m| m.catches_line(at)) {
                if world.snag_mob(m.id, owner, events)? {
                    self.hooked = Some(m.id);
                    self.velocity = [0.; 3];
                    self.pos = m.hook_point();
                    self.bite = 0;
                    return Ok(());
                }
                // An invulnerable creature may reject impact. Still test the
                // remaining part of this step against walls behind it.
                let id = m.id;
                targets.retain(|other| other.id != id);
            }
        }
        for (n, v) in self.pos.iter_mut().zip(self.velocity) {
            *n += v;
        }
        let mut bottom = self.pos;
        bottom[1] -= 0.125;
        let mut wet = 0.;
        if let Some(p) = cell(bottom)
            && let (8 | 9, level) = world.block(p)
        {
            wet = if p
                .adjacent(1)
                .is_some_and(|q| matches!(world.block(q).0, 8 | 9))
            {
                // A boundary between two water cells is fully submerged.
                1.
            } else {
                let surface = f64::from(p.y) + 1. - f64::from((level & 7) + 1) / 9.;
                ((surface - bottom[1]) * 4.).clamp(0., 1.)
            };
            let [x, _, z] = world.channel_current(bottom, 0.125);
            self.velocity[0] += x;
            self.velocity[2] += z;
        }
        self.velocity[1] += 0.04 * (2. * wet - 1.);
        if wet > 0. {
            self.velocity[1] *= 0.8;
        }
        let drag = if wet > 0. { 0.828 } else { 0.92 };
        self.velocity = self.velocity.map(|v| v * drag);
        if wet == 0. {
            self.bite = 0;
        } else if self.bite > 0 {
            self.bite -= 1;
            self.velocity[1] -= 0.018;
        } else {
            let rain = cell(self.pos)
                .and_then(|p| p.adjacent(1))
                .is_some_and(|p| world.rained_on(p));
            if world.fishing_rng.next(if rain { 300 } else { 500 }) == 0 {
                self.bite = 10 + world.fishing_rng.next(21) as u8;
                self.velocity[1] -= 0.18;
            }
        }
        Ok(())
    }
}

fn reel_velocity(from: [f64; 3], to: [f64; 3]) -> [f64; 3] {
    let delta: [f64; 3] = std::array::from_fn(|n| to[n] - from[n]);
    let distance = delta[0].hypot(delta[1]).hypot(delta[2]);
    let mut velocity = delta.map(|d| d * 0.1);
    velocity[1] += distance.sqrt() * 0.08;
    velocity
}

fn cell(pos: [f64; 3]) -> Option<BlockPos> {
    Some(BlockPos {
        x: pos[0].floor() as i32,
        y: u8::try_from(pos[1].floor() as i32).ok()?,
        z: pos[2].floor() as i32,
    })
}

impl World {
    pub(crate) fn use_rod(
        &mut self,
        owner: i32,
        name: &str,
        pose: Pose,
        inv: &mut PlayerState,
        slot: usize,
    ) -> Result<MobEvents> {
        let mut events = MobEvents::default();
        if let Some(cast) = self.floats.get(&owner) {
            let target = cast
                .hooked
                .filter(|id| self.line_targets(cast.pos).any(|m| m.id == *id));
            let wear = if target.is_some() {
                3
            } else if cast.lodged.is_some() {
                2
            } else if cast.bite > 0 {
                1
            } else {
                0
            };
            if wear != 0
                && !self.creative
                && let Some(rod) = inv.slots[slot].as_mut()
            {
                rod.damage = rod.damage.saturating_add(wear);
                if rod.damage > 64 {
                    inv.slots[slot] = None;
                }
            }
            if let Some(id) = target {
                let player = if self.creative {
                    None
                } else {
                    Some((name, Self::player_bytes(&pose, inv)?))
                };
                self.reel_mob(id, reel_velocity(cast.pos, pose.pos), player, &mut events)?;
            } else if wear == 1 {
                self.land_fish(cast.pos, pose, name, inv)?;
            } else if wear != 0 && !self.creative {
                self.save_player(name, &pose, inv)?;
            }
        }
        if let Some(mut cast) = self.floats.remove(&owner) {
            cast.sync(self, &mut events, false, true);
        } else {
            let mut cast = Float::launch(self.entity_id(), pose)?;
            cast.sync(self, &mut events, false, false);
            self.floats.insert(owner, cast);
        }
        let (cx, cz) = column(pose.pos);
        for (&viewer, &((x, z), r)) in &self.subscriptions {
            if viewer != owner && (cx - x).abs() <= r && (cz - z).abs() <= r {
                events
                    .targeted
                    .push((viewer, protocol::animation(owner, 1)));
            }
        }
        Ok(events)
    }

    fn land_fish(
        &mut self,
        pos: [f64; 3],
        pose: Pose,
        name: &str,
        inv: &PlayerState,
    ) -> Result<()> {
        let key = column(pos);
        ensure!(self.load(key)?, "missing fishing column");
        let velocity = reel_velocity(pos, pose.pos);
        let fish = Item::new(349, 1, 0);
        let mut chunk = self.columns[&key].clone();
        let index = chunk.level.append_drop(pos, &fish, 0, velocity)?;
        // Persist the launched item and rod wear in one transaction.
        let player = if self.creative {
            None
        } else {
            Some((name, Self::player_bytes(&pose, inv)?))
        };
        self.save_transaction([&chunk], player)?;
        self.columns.insert(key, chunk);
        self.register_drop(key, index, pos, fish, 0, velocity);
        Ok(())
    }

    pub(crate) fn stop_fishing(&mut self, owner: i32) -> MobEvents {
        let mut events = MobEvents::default();
        if let Some(mut cast) = self.floats.remove(&owner) {
            cast.sync(self, &mut events, false, true);
        }
        events
    }

    pub(crate) fn step_fishing(&mut self, ticks: u32, players: &[MobPlayer]) -> MobEvents {
        let mut events = MobEvents::default();
        let mut owners: Vec<_> = self.floats.keys().copied().collect();
        owners.sort_unstable();
        for owner in owners {
            let mut cast = self.floats.remove(&owner).unwrap();
            let active = players.iter().find(|p| {
                p.id == owner
                    && p.held == 346
                    && p.pos
                        .iter()
                        .zip(cast.pos)
                        .map(|(a, b)| (a - b).powi(2))
                        .sum::<f64>()
                        <= 32. * 32.
            });
            let before = cast.age / 5;
            if let Some(angler) = active {
                for _ in 0..ticks.min(200) {
                    if let Err(e) = cast.advance(self, angler, &mut events) {
                        eprintln!("Fishing impact: {e}");
                        break;
                    }
                }
            }
            let end =
                active.is_none() || cast.pos[1] < -64. || cast.lodged.is_some() && cast.age >= 1200;
            let moved = before != cast.age / 5
                && cast
                    .last_sent
                    .iter()
                    .zip(cast.pos)
                    .any(|(a, b)| (a - b).abs() >= 0.125);
            if moved {
                cast.last_sent = cast.pos;
            }
            cast.sync(self, &mut events, moved, end);
            if !end {
                self.floats.insert(owner, cast);
            }
        }
        events
    }
}
