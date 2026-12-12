//! Travel along the line between the two connected edges of a protocol-29 track.
use super::{Vehicle, VehicleBody, World};
use crate::world::{BlockPos, MobPlayer, rail};
use anyhow::Result;

struct Track {
    cell: BlockPos,
    id: u16,
    meta: u8,
    origin: [f64; 3],
    span: [f64; 3],
}

impl Track {
    fn at(world: &World, pos: [f64; 3]) -> Option<Self> {
        let cell = BlockPos {
            x: pos[0].floor() as i32,
            y: u8::try_from(pos[1].floor() as i32).ok()?,
            z: pos[2].floor() as i32,
        };
        let p = cell
            .adjacent(0)
            .filter(|&p| rail::track(world.block(p).0))
            .unwrap_or(cell);
        let (id, meta) = world.block(p);
        if !rail::track(id) {
            return None;
        }
        let end = |f: u8| {
            let mut edge = [
                f64::from(p.x) + 0.5,
                f64::from(p.y) + 0.5,
                f64::from(p.z) + 0.5,
            ];
            match f {
                2 => edge[2] -= 0.5,
                3 => edge[2] += 0.5,
                4 => edge[0] -= 0.5,
                _ => edge[0] += 0.5,
            }
            if rail::uphill(id, meta) == Some(f) {
                edge[1] += 1.;
            }
            edge
        };
        let [a, b] = rail::ends(id, meta).map(end);
        Some(Self {
            cell: p,
            id,
            meta,
            origin: a,
            span: std::array::from_fn(|i| b[i] - a[i]),
        })
    }
    fn distance(&self) -> f64 {
        self.span[0].hypot(self.span[2])
    }
    fn point(&self, t: f64) -> [f64; 3] {
        std::array::from_fn(|i| self.origin[i] + self.span[i] * t)
    }
    fn along(&self, pos: [f64; 3]) -> f64 {
        ((pos[0] - self.origin[0]) * self.span[0] + (pos[2] - self.origin[2]) * self.span[2])
            / self.distance().powi(2)
    }
}

impl Vehicle {
    pub(super) fn heading(&self, world: &World) -> [f64; 2] {
        if let Some(last) = self.cart_heading {
            last
        } else if let Some(track) = Track::at(world, self.pos) {
            let length = track.distance();
            [track.span[0] / length, track.span[2] / length]
        } else {
            let norm = self.motion[0].hypot(self.motion[2]);
            if norm > 0. {
                [self.motion[0] / norm, self.motion[2] / norm]
            } else {
                [1., 0.]
            }
        }
    }
    // Contact uses the occupied block, including the space above a
    // cactus top where the narrower collision surface stopped the cart.
    pub(super) fn contacts(&self, world: &World) -> (bool, Option<u16>) {
        let mut webbed = false;
        let mut hazard = None;
        let [width, height, _] = if self.body.is_boat() {
            super::boat::HALF
        } else {
            [0.49, 0.35, 0.49]
        };
        let [x, y, z] = self.pos;
        let cells = |center: f64, half: f64| {
            (center - half + 0.001).floor() as i32..(center + half - 0.001).ceil() as i32
        };
        for x in cells(x, width) {
            for z in cells(z, width) {
                for h in cells(y, height) {
                    if let Ok(y) = u8::try_from(h) {
                        match world.block(BlockPos { x, y, z }).0 {
                            30 => webbed = true,
                            id @ (10 | 11 | 51 | 81) if hazard.is_none() => hazard = Some(id),
                            _ => {}
                        }
                    }
                }
            }
        }
        (webbed, hazard)
    }
    pub(super) fn move_tick(
        &mut self,
        world: &mut World,
        players: &[MobPlayer],
        others: &[super::contact::Obstacle],
    ) -> Result<()> {
        let Some(track) = Track::at(world, self.pos) else {
            self.motion[1] = (self.motion[1] - 0.04).max(-3.9);
            // Wet and dry lanes gave the same stopping distance. Grounded
            // carts brake before moving. A landing retains its full step.
            for axis in [0, 2] {
                self.motion[axis] = self.motion[axis].clamp(-0.4, 0.4);
            }
            if self.grounded {
                self.motion = self.motion.map(|v| v * 0.5);
            }
            let displacement =
                crate::world::ground::motion::movement_step(&mut self.motion, self.webbed);
            for axis in [1, 0, 2] {
                let delta = displacement[axis];
                let step = world.clip_entity(self.pos, [0.49, 0.35, 0.49], axis, delta)?;
                let step = super::contact::clip(self.pos, others, axis, step);
                self.pos[axis] += step;
                if step != delta {
                    self.motion[axis] = 0.;
                }
                if axis == 1 {
                    self.grounded = delta < 0. && step != delta;
                }
            }
            if !self.grounded {
                self.motion = self.motion.map(|v| v * 0.95);
            }
            self.cart_heading = None;
            self.shove(players);
            return Ok(());
        };
        let length = track.distance();
        let mut dx = track.span[0] / length;
        let mut dz = track.span[2] / length;
        let t = track.along(self.pos);
        let speed = self.motion[0].hypot(self.motion[2]);
        let mut speed = if self.motion[0] * dx + self.motion[2] * dz < 0. {
            -speed
        } else {
            speed
        };
        speed -= track.span[1] * 0.0078125;
        if track.id == 27 && track.meta & 8 == 0 {
            speed = if speed.abs() < 0.03 { 0. } else { speed * 0.5 };
        }
        let travel = if self.rider.is_some() {
            speed * 0.75
        } else {
            speed
        };
        // A fast cart can advance 0.4 on both axes through a bend.
        // Limit the largest horizontal component while following the rail.
        let limit = 0.4 / dx.abs().max(dz.abs());
        let mut distance = travel.clamp(-limit, limit);
        // A cart can brush a web on the next cell while still following
        // this rail. Apply the last fraction of a step before losing speed.
        if self.webbed {
            distance *= 0.25;
            speed = 0.;
        }
        let start = track.point(t);
        let turning = dx != 0. && dz != 0.;
        let mut next = track.point(t + distance / length);
        if !others.is_empty() {
            // At a bend each component can stop on a separate face. Keep
            // the component that slid past. Slopes use the high support.
            let mut center = start;
            center[1] = f64::from(track.cell.y) + track.span[1].abs() + 0.35;
            for (axis, component) in [(0, &mut dx), (2, &mut dz)] {
                if *component == 0. {
                    continue;
                }
                let requested = distance * *component;
                let step = super::contact::clip(center, others, axis, requested);
                if step != requested {
                    if turning {
                        next[axis] = start[axis] + step;
                        *component = 0.;
                    } else {
                        distance = step * *component;
                        next = track.point(t + distance / length);
                        speed = 0.;
                    }
                }
                center[axis] = next[axis];
            }
        }
        let destination = Track::at(world, next);
        // A bend projects the center to its line when starting the next
        // step. At a transition only the height snaps immediately.
        if let Some(other) = &destination {
            next[1] = other.point(other.along(next))[1];
        }
        let mut center = start;
        center[1] = start[1].max(next[1]) + 0.01;
        let half = [0.49, 0.35, 0.49];
        for axis in [0, 2] {
            let requested = next[axis] - start[axis];
            let actual = world.clip_entity(center, half, axis, requested)?;
            if (requested - actual).abs() > 1e-8 {
                // The solid block supporting a rising rail is underneath the destination surface.
                let rise = rail::uphill(track.id, track.meta);
                let uphill = if axis == 0 {
                    if requested > 0. { 5 } else { 4 }
                } else if requested > 0. {
                    3
                } else {
                    2
                };
                if rise != Some(uphill) {
                    next[axis] = start[axis] + actual;
                    speed = 0.;
                }
            }
            center[axis] = next[axis];
        }
        let travelled = [next[0] - self.pos[0], next[2] - self.pos[2]];
        let magnitude = travelled[0].hypot(travelled[1]);
        if magnitude > 0.01 {
            self.cart_heading = Some(travelled.map(|v| v / magnitude));
        }
        self.pos = next;
        // At either end of a grade, put the wheels on the support
        // surface. Only a move to another rail exchanges height for speed.
        let left_track = destination.is_none() && Track::at(world, next).is_none();
        if left_track {
            let uphill = track.span[1] * distance > 0.;
            self.pos[1] = f64::from(track.cell.y) + if uphill { 1.35 } else { 0.35 };
        }
        self.grounded = false;
        if let VehicleBody::Furnace(engine) = &self.body {
            let drive = engine.thrust([speed * dx, speed * dz]);
            let magnitude = drive[0].hypot(drive[1]);
            speed = if drive[0] * dx + drive[1] * dz < 0. {
                -magnitude
            } else {
                magnitude
            };
        }
        // Straight-track saves expose single-precision damping. Rounding
        // this to a decimal f64 can change which cart exits a bend first.
        speed *= if self.rider.is_some() {
            0.997
        } else {
            f64::from(0.96_f32)
        };
        if !left_track && speed != 0. {
            speed += speed.signum() * (start[1] - next[1]) * 0.05;
        }
        if track.id == 27 && track.meta & 8 != 0 {
            if speed.abs() > 0.01 {
                speed += speed.signum() * 0.06;
            } else {
                let [from, to] = rail::ends(track.id, track.meta);
                let blocked = |face| {
                    track
                        .cell
                        .adjacent(face)
                        .is_some_and(|p| super::super::interaction::supports_door(world.block(p).0))
                };
                if blocked(from) {
                    speed = 0.02;
                } else if blocked(to) {
                    speed = -0.02;
                }
            }
        }
        self.motion = [speed * dx, 0., speed * dz];
        if turning
            && let Some(ref other) = destination
            && other.cell != track.cell
        {
            let momentum = self.motion[0].hypot(self.motion[2]);
            self.motion[0] = f64::from(other.cell.x - track.cell.x) * momentum;
            self.motion[2] = f64::from(other.cell.z - track.cell.z) * momentum;
        }
        self.shove(players);
        if let VehicleBody::Furnace(ref mut engine) = self.body {
            engine.follow([self.motion[0], self.motion[2]]);
        }
        Ok(())
    }

    fn shove(&mut self, players: &[MobPlayer]) {
        for player in players {
            if self.rider == Some(player.id)
                || (player.pos[1] + 0.9 - self.pos[1]).abs() >= 0.9 + 0.35
            {
                continue;
            }
            let rx = self.pos[0] - player.pos[0];
            let rz = self.pos[2] - player.pos[2];
            // 0.49 cart half-width, 0.3 player radius and 0.2 extra reach.
            // Keep both components until the next rail step. A direct side
            // shove on the original starts a stationary cart rolling too.
            let separation = rx.hypot(rz);
            if separation >= 0.01 && rx.abs().max(rz.abs()) < 0.99 {
                let force = 0.05 / (separation * separation.max(1.));
                self.motion[0] += force * rx;
                self.motion[2] += force * rz;
            }
        }
    }
}
