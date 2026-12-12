//! Player-owned fishing floats are ephemeral, even when their column is saved.
use super::{BlockPos, MobEvents, MobPlayer, World};
use crate::{inventory::PlayerState, play::Pose, protocol};
use anyhow::Result;
use std::collections::HashSet;

pub(super) struct Float {
    id: i32,
    pos: [f64; 3],
    velocity: [f64; 3],
    last_sent: [f64; 3],
    lodged: Option<BlockPos>,
    age: u32,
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
            age: 0,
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
        let cx = (self.pos[0].floor() as i32).div_euclid(16);
        let cz = (self.pos[2].floor() as i32).div_euclid(16);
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

    fn advance(&mut self, world: &World) {
        self.age += 1;
        if let Some(p) = self.lodged {
            if world.block(p).0 != 0 {
                return;
            }
            self.lodged = None;
        }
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
                return;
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
            let [x, z] = world.channel_current(bottom, 0.125);
            self.velocity[0] += x;
            self.velocity[2] += z;
        }
        self.velocity[1] += 0.04 * (2. * wet - 1.);
        if wet > 0. {
            self.velocity[1] *= 0.8;
        }
        let drag = if wet > 0. { 0.828 } else { 0.92 };
        self.velocity = self.velocity.map(|v| v * drag);
    }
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
        if self
            .floats
            .get(&owner)
            .is_some_and(|cast| cast.lodged.is_some())
            && !self.creative
            && let Some(rod) = inv.slots[slot].as_mut()
        {
            rod.damage = rod.damage.saturating_add(2);
            if rod.damage > 64 {
                inv.slots[slot] = None;
            }
            self.save_player(name, &pose, inv)?;
        }
        if let Some(mut cast) = self.floats.remove(&owner) {
            cast.sync(self, &mut events, false, true);
        } else {
            let mut cast = Float::launch(self.entity_id(), pose)?;
            cast.sync(self, &mut events, false, false);
            self.floats.insert(owner, cast);
        }
        let (cx, cz) = (
            (pose.pos[0].floor() as i32).div_euclid(16),
            (pose.pos[2].floor() as i32).div_euclid(16),
        );
        for (&viewer, &((x, z), r)) in &self.subscriptions {
            if viewer != owner && (cx - x).abs() <= r && (cz - z).abs() <= r {
                events
                    .targeted
                    .push((viewer, protocol::animation(owner, 1)));
            }
        }
        Ok(events)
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
        for owner in self.floats.keys().copied().collect::<Vec<_>>() {
            let mut cast = self.floats.remove(&owner).unwrap();
            let active = players.iter().any(|p| {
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
            if active {
                for _ in 0..ticks.min(200) {
                    cast.advance(self);
                }
            }
            let end = !active || cast.pos[1] < -64. || cast.lodged.is_some() && cast.age >= 1200;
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
