//! Boats use an aimed item action on land or water and carry one seated player.
use super::{MobPlayer, Tags, Vehicle, VehicleBody, World};
use crate::{inventory::PlayerState, play::Pose, world::BlockPos};
use anyhow::Result;
use fastnbt::Value;

pub(super) const HALF: [f64; 3] = [0.75, 0.3, 0.75];

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Hull {
    pub yaw: f32,
    pub broken: bool,
    pub fire: i16,
    input: [f64; 2],
}

impl Hull {
    pub fn read(tag: &Tags) -> Self {
        let yaw = match tag.get("Rotation") {
            Some(Value::List(v)) => v
                .first()
                .and_then(Value::as_f64)
                .filter(|n| n.is_finite())
                .unwrap_or(0.),
            _ => 0.,
        };
        Self {
            yaw: (yaw % 360.) as f32,
            fire: tag
                .get("Fire")
                .and_then(Value::as_i64)
                .unwrap_or(-1)
                .clamp(-1, i64::from(i16::MAX)) as i16,
            ..Self::default()
        }
    }
    pub fn angle(self) -> u8 {
        (self.yaw * 256. / 360.).floor() as i32 as u8
    }
}

impl World {
    pub(crate) fn launch_boat(
        &mut self,
        pose: &Pose,
        name: &str,
        state: &mut PlayerState,
        slot: usize,
    ) -> Result<()> {
        let Some((p, _)) = self.item_ray(pose, true)? else {
            return Ok(());
        };
        let y = i32::from(p.y) - i32::from(self.block(p).0 == 78) + 1;
        let pos = [
            f64::from(p.x) + 0.5,
            f64::from(y) + HALF[1],
            f64::from(p.z) + 0.5,
        ];
        let boat = Vehicle::new(
            self.entity_id(),
            pos,
            VehicleBody::Boat(Hull {
                fire: -1,
                ..Hull::default()
            }),
        );
        self.launch_vehicle(boat, pose, name, state, slot)
    }

    pub(crate) fn steer_boat(&mut self, id: i32, passenger: i32, dx: f64, dz: f64) {
        if dx.abs() <= 1.
            && dz.abs() <= 1.
            && let Some(boat) = self.vehicles.get_mut(&id)
            && boat.rider == Some(passenger)
            && let VehicleBody::Boat(hull) = &mut boat.body
        {
            hull.input = [dx, dz];
        }
    }

    pub(in crate::world) fn overlaps_boat(&self, [x, y, z]: [f64; 3], inset: f64) -> bool {
        let reach = HALF[0] + 0.3 - inset;
        self.vehicles.values().any(|v| {
            v.body.is_boat()
                && (v.pos[0] - x).abs() < reach
                && (v.pos[2] - z).abs() < reach
                && (v.pos[1] - y - 0.9).abs() < HALF[1] + 0.9 - inset
        })
    }

    fn water_surface(&mut self, pos: [f64; 3]) -> Result<Option<f64>> {
        let mut surface: Option<f64> = None;
        for x in (pos[0] - HALF[0]).floor() as i32..=(pos[0] + HALF[0]).floor() as i32 {
            for z in (pos[2] - HALF[2]).floor() as i32..=(pos[2] + HALF[2]).floor() as i32 {
                let key = (x.div_euclid(16), z.div_euclid(16));
                if !self.columns.contains_key(&key) && !self.load(key)? {
                    continue;
                }
                for y in ((pos[1] - 0.5).floor() as i32).max(0)
                    ..=((pos[1] + HALF[1]).floor() as i32).min(255)
                {
                    let (id, meta) = self.block(BlockPos { x, y: y as u8, z });
                    if matches!(id, 8 | 9) {
                        let top =
                            f64::from(y + 1) - f64::from(if meta >= 8 { 0 } else { meta }) / 8.;
                        surface = Some(surface.map_or(top, |old| old.max(top)));
                    }
                }
            }
        }
        Ok(surface)
    }
}

// The original pushes at 1.700000002 blocks and stops by 1.700000003.
pub(super) const REACH: f64 = 2. * HALF[0] + 0.2_f32 as f64;

pub(super) fn separate(a: &mut Vehicle, b: &mut Vehicle) {
    if (a.pos[1] - b.pos[1]).abs() < HALF[1] * 2. {
        let impulse = shove(a.pos, b.pos, REACH);
        for axis in [0, 2] {
            a.motion[axis] -= impulse[axis];
            b.motion[axis] += impulse[axis];
        }
    }
}

// The larger horizontal offset determines the strength of an oblique push.
// For overlapping hulls the original response falls with sqrt(gap).
fn shove(from: [f64; 3], to: [f64; 3], reach: f64) -> [f64; 3] {
    let dx = to[0] - from[0];
    let dz = to[2] - from[2];
    let gap = dx.abs().max(dz.abs());
    if !(f64::from(0.01_f32)..reach).contains(&gap) {
        return [0.; 3];
    }
    let push = 0.05 / gap.max(gap.sqrt());
    [push * dx, 0., push * dz]
}

impl World {
    pub(in crate::world) fn clip_boats(
        &self,
        pos: [f64; 3],
        half: f64,
        axis: usize,
        travel: f64,
    ) -> f64 {
        if travel == 0. {
            return travel;
        }
        let hulls = self
            .vehicles
            .values()
            .filter(|v| v.body.is_boat())
            .map(|v| v.pos);
        clip_hulls(pos, [half; 3], hulls, axis, travel)
    }
}

fn clip_hulls(
    pos: [f64; 3],
    half: [f64; 3],
    others: impl Iterator<Item = [f64; 3]>,
    axis: usize,
    mut travel: f64,
) -> f64 {
    for other in others {
        if (0..3).any(|i| i != axis && (other[i] - pos[i]).abs() >= half[i] + HALF[i]) {
            continue;
        }
        let distance = (other[axis] - pos[axis]) * travel.signum() - (half[axis] + HALF[axis]);
        if distance >= -1e-9 && distance < travel.abs() {
            travel = distance.max(0.).copysign(travel);
        }
    }
    travel
}

impl Vehicle {
    // In a falling lane, a center at Y 3.8935 takes lava damage before
    // descending again. At 3.9025 the next step reaches the floor first.
    pub(super) fn expose_hull(&mut self, world: &World) {
        let VehicleBody::Boat(hull) = &mut self.body else {
            return;
        };
        let [x, y, z] = self.pos;
        let mut lava = false;
        if (0.1..0.9).contains(&y.fract())
            && let Ok(y) = u8::try_from(y.floor() as i32)
        {
            let span =
                |v: f64| (v - HALF[0] + 0.001).floor() as i32..(v + HALF[0] - 0.001).ceil() as i32;
            for x in span(x) {
                for z in span(z) {
                    match world.block(BlockPos { x, y, z }).0 {
                        8 | 9 => hull.fire = -1,
                        10 | 11 => lava = true,
                        _ => {}
                    }
                }
            }
        }
        let burn = hull.fire > 0 && hull.fire % 20 == 0;
        hull.fire = if hull.fire > 0 { hull.fire - 1 } else { -1 };
        if burn {
            self.impact(1);
        }
        if lava {
            self.impact(4);
        }
    }

    pub(super) fn float_tick(
        &mut self,
        world: &mut World,
        others: &[[f64; 3]],
        players: &[MobPlayer],
    ) -> Result<()> {
        let VehicleBody::Boat(hull) = &mut self.body else {
            return Ok(());
        };
        let old = self.pos;
        // Pond trials with the surface at Y=4 show five changes of lift at
        // 3.945, 4.065, 4.185, 4.305 and 4.425. A fully immersed hull has
        // a gentler upward impulse and loses half its downward momentum.
        let surface = world.water_surface(old)?;
        let wet = surface.map_or(0, |top| {
            (0..5)
                .filter(|&i| old[1] < top + 0.425 - 0.12 * f64::from(i))
                .count()
        });
        // Probes around both cell boundaries found current only between
        // offsets 0.101 and 0.899. The downward pull precedes lift and
        // exactly balances it when a submerged hull starts at rest.
        if surface.is_some() && (old[1] - 0.101).floor() == (old[1] + 0.101).floor() {
            for (v, impulse) in self
                .motion
                .iter_mut()
                .zip(world.channel_current(old, HALF[0]))
            {
                *v += impulse;
            }
        }
        if wet == 5 {
            if self.motion[1] < 0. {
                self.motion[1] *= 0.5;
            }
            self.motion[1] += 0.007;
        } else {
            self.motion[1] += 0.016 * wet as f64 - 0.04;
        }
        let input = std::mem::take(&mut hull.input);
        if self.rider.is_some() {
            self.motion[0] += input[0] * 0.2;
            self.motion[2] += input[1] * 0.2;
        }
        let speed = self.motion[0].hypot(self.motion[2]);
        // A diagonal launch can retain 0.4 on both axes. Breaking on
        // impact still depends on the combined horizontal speed.
        for axis in [0, 2] {
            self.motion[axis] = self.motion[axis].clamp(-0.4, 0.4);
        }
        if self.grounded {
            self.motion = self.motion.map(|n| n * 0.5);
        }
        let displacement =
            crate::world::ground::motion::movement_step(&mut self.motion, self.webbed);
        for axis in [1, 0, 2] {
            let delta = displacement[axis];
            let travel = world.clip_entity(self.pos, HALF, axis, delta)?;
            let travel = clip_hulls(self.pos, HALF, others.iter().copied(), axis, travel);
            self.pos[axis] += travel;
            let hit = (travel - delta).abs() > 1e-9;
            if axis == 1 {
                self.grounded = hit && delta < 0.;
            } else if hit && speed > 0.2 {
                hull.broken = true;
            }
            self.motion[axis] = if hit {
                0.
            } else {
                self.motion[axis] * if axis == 1 { 0.95 } else { 0.99 }
            };
        }
        let dx = self.pos[0] - old[0];
        let dz = self.pos[2] - old[2];
        if dx * dx + dz * dz > 0.001 {
            let target = (-dz).atan2(-dx).to_degrees() as f32;
            let turn = (target - hull.yaw + 180.).rem_euclid(360.) - 180.;
            hull.yaw = (hull.yaw + turn.clamp(-20., 20.) + 180.).rem_euclid(360.) - 180.;
        }
        for player in players {
            if Some(player.id) == self.rider
                || (self.pos[1] - player.pos[1] - 0.9).abs() >= HALF[1] + 0.9
            {
                continue;
            }
            // Hull half-width, player radius, then the same extra reach
            // as on a neighboring boat. No input from the rider is needed.
            let impulse = shove(player.pos, self.pos, HALF[0] + 0.3 + 0.2);
            self.motion[0] += impulse[0];
            self.motion[2] += impulse[2];
        }
        Ok(())
    }
}
