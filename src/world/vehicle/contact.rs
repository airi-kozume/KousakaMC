//! Resolve nearby vehicle pairs after each vehicle takes its individual step.
use super::{Coord, Vehicle, VehicleBody, World, boat, column};
use std::collections::{BTreeSet, HashMap};

const REACH: f64 = 1.18;

pub(super) struct Neighborhood {
    bins: HashMap<Coord, BTreeSet<usize>>,
    seated: BTreeSet<i32>,
    mobs: HashMap<Coord, Vec<Body>>,
}
struct Body {
    id: i32,
    center: [f64; 3],
    half: [f64; 3],
}

impl Neighborhood {
    pub fn new(world: &World, vehicles: &[Vehicle]) -> Self {
        let mut bins = HashMap::<_, BTreeSet<_>>::new();
        for (i, v) in vehicles.iter().enumerate() {
            bins.entry(column(v.pos)).or_default().insert(i);
        }
        let mut mobs = HashMap::new();
        if !vehicles.is_empty() {
            for (id, center, half) in world.traffic_bodies() {
                mobs.entry(column(center))
                    .or_insert_with(Vec::new)
                    .push(Body { id, center, half });
            }
        }
        let seated = vehicles
            .iter()
            .filter_map(|v| v.passenger.map(|s| s.id))
            .collect();
        Self { bins, mobs, seated }
    }

    fn columns([x, y, z]: [f64; 3], reach: f64) -> impl Iterator<Item = Coord> {
        let (left, north) = column([x - reach, y, z - reach]);
        let (right, south) = column([x + reach, y, z + reach]);
        (left..=right).flat_map(move |cx| (north..=south).map(move |cz| (cx, cz)))
    }

    fn within(&self, pos: [f64; 3], reach: f64) -> impl Iterator<Item = usize> + '_ {
        Self::columns(pos, reach).flat_map(|key| self.bins.get(&key).into_iter().flatten().copied())
    }

    pub fn obstacles(&self, world: &World, vehicles: &[Vehicle], i: usize) -> Vec<Obstacle> {
        // Two hull half-widths plus the largest horizontal step this tick.
        let half = half_size(vehicles[i].body);
        let pos = vehicles[i].pos;
        // Both original loose stacks and experience orbs stop a vehicle
        // at their quarter-block box. Limit this query to the nearby cells.
        let items = Self::columns(pos, 1.9)
            .filter_map(|key| world.ground.get(&key))
            .flatten()
            .filter(|d| (d.pos[0] - pos[0]).abs() <= 1.9 && (d.pos[2] - pos[2]).abs() <= 1.9)
            .map(|d| Obstacle::new(d.pos, half, [0.125; 3]));
        // Include the widest ordinary mob (ghast) plus a hull and one step.
        let creatures = Self::columns(pos, 3.2)
            .filter_map(|key| self.mobs.get(&key))
            .flatten()
            .filter_map(|b| {
                // The second step still meets the animal at its original
                // position. Above 0.13 this can stop the occupied cart.
                if self.seated.contains(&b.id)
                    && !vehicles[i]
                        .passenger
                        .is_some_and(|p| p.id == b.id && p.boarding)
                {
                    return None;
                }
                let mut shape = Obstacle::new(b.center, half, b.half);
                if [0, 2]
                    .iter()
                    .any(|&k| (b.center[k] - pos[k]).abs() > shape.size[k] + 0.65)
                {
                    return None;
                }
                shape.mob = Some(b.id);
                Some(shape)
            });
        self.within(pos, 1.9)
            .filter_map(|j| {
                let v = &vehicles[j];
                if j == i || v.damage > 40 || matches!(v.body, VehicleBody::Boat(h) if h.broken) {
                    return None;
                }
                Some(Obstacle::new(v.pos, half, half_size(v.body)))
            })
            .chain(items)
            .chain(creatures)
            .collect()
    }

    pub fn resolve(&mut self, world: &World, vehicles: &mut [Vehicle], i: usize, old: Coord) {
        if vehicles.len() <= 1 {
            return;
        }
        let pos = vehicles[i].pos;
        let here = column(pos);
        if old != here {
            if let Some(bin) = self.bins.get_mut(&old) {
                bin.remove(&i);
            }
            self.bins.entry(here).or_default().insert(i);
        }
        let is_boat = vehicles[i].body.is_boat();
        let reach = if is_boat { boat::REACH } else { REACH };
        for j in self.within(pos, reach) {
            if let Ok([actor, other]) = vehicles.get_disjoint_mut([i, j]) {
                if other.damage > 40 {
                    continue;
                }
                match (is_boat, other.body) {
                    (true, VehicleBody::Boat(hull)) if !hull.broken => boat::separate(actor, other),
                    (false, kind) if !kind.is_boat() => {
                        // At a bend the alignment of the cart being contacted
                        // decides whether to share velocity.
                        let heading = other.heading(world);
                        bump(actor, other, heading);
                    }
                    _ => {}
                }
            }
        }
    }
}

const HEIGHT: f64 = 0.7_f32 as f64;

fn bump(a: &mut Vehicle, b: &mut Vehicle, heading: [f64; 2]) {
    let dx = b.pos[0] - a.pos[0];
    let dz = b.pos[2] - a.pos[2];
    if dx.abs() >= REACH || dz.abs() >= REACH || (a.pos[1] - b.pos[1]).abs() >= HEIGHT - 1e-9 {
        return;
    }
    let distance = dx.hypot(dz);
    // A passing engine leaves a cart on the adjacent parallel track at rest.
    if distance < 0.01 || (dx * heading[0] + dz * heading[1]).abs() < 0.8 * distance {
        return;
    }
    let engine_a = matches!(a.body, VehicleBody::Furnace(_));
    let engine_b = matches!(b.body, VehicleBody::Furnace(_));
    let push = 0.05 / (distance * distance.max(1.));
    for (axis, offset) in [(0, dx), (2, dz)] {
        let separation = offset * push;
        let va = a.motion[axis];
        let vb = b.motion[axis];
        let (next_a, next_b) = match (engine_a, engine_b) {
            (true, false) => (va * 0.95, vb * 0.2 + va + separation),
            (false, true) => (va * 0.2 + vb - separation, vb * 0.95),
            _ => {
                let shared = (va + vb) * 0.5;
                (
                    shared + va * 0.2 - separation,
                    shared + vb * 0.2 + separation,
                )
            }
        };
        // Long-running ordinary boosters can amplify native Motion indefinitely.
        // Travel remains track-limited. Keep the internal vectors finite as well.
        a.motion[axis] = next_a.clamp(-1e150, 1e150);
        b.motion[axis] = next_b.clamp(-1e150, 1e150);
    }
}

fn half_size(body: VehicleBody) -> [f64; 3] {
    let width = f64::from(0.49f32);
    if body.is_boat() {
        boat::HALF
    } else {
        [width, HEIGHT * 0.5, width]
    }
}

pub(super) struct Obstacle {
    mob: Option<i32>,
    pos: [f64; 3],
    size: [f64; 3],
}

impl Obstacle {
    pub(super) fn new(pos: [f64; 3], a: [f64; 3], b: [f64; 3]) -> Self {
        Self {
            pos,
            mob: None,
            size: std::array::from_fn(|k| a[k] + b[k]),
        }
    }

    // Touching faces stop incoming movement. Bodies already overlapping
    // are free to move apart. Allow for rounding at the contact plane.
    pub(super) fn clip(&self, pos: [f64; 3], axis: usize, travel: f64) -> f64 {
        if (0..3).any(|k| k != axis && (pos[k] - self.pos[k]).abs() >= self.size[k] - 1e-9) {
            return travel;
        }
        let gap = (self.pos[axis] - pos[axis]) * travel.signum() - self.size[axis];
        if gap >= -1e-9 && gap < travel.abs() {
            gap.max(0.).copysign(travel)
        } else {
            travel
        }
    }
}

pub(super) fn clip(pos: [f64; 3], others: &[Obstacle], axis: usize, travel: f64) -> f64 {
    others
        .iter()
        .fold(travel, |step, v| v.clip(pos, axis, step))
}

impl Neighborhood {
    pub fn touch_mobs(&mut self, actor: &mut Vehicle, others: &[Obstacle]) {
        if let Some(seat) = &mut actor.passenger {
            seat.boarding = false;
        }
        for obstacle in others {
            let Some(id) = obstacle.mob else { continue };
            let reach = obstacle.size[0] + 0.2;
            if self.seated.contains(&id)
                || (actor.pos[1] - obstacle.pos[1]).abs() >= obstacle.size[1]
                || [0, 2]
                    .iter()
                    .any(|&axis| (actor.pos[axis] - obstacle.pos[axis]).abs() >= reach)
            {
                continue;
            }
            if actor.body.is_boat() {
                let push = boat::shove(obstacle.pos, actor.pos, reach);
                actor.motion[0] += push[0];
                actor.motion[2] += push[2];
            } else {
                // Compare after rail damping but before this contact's push.
                if actor.body == VehicleBody::Passenger
                    && !actor.occupied()
                    && actor.motion[0].hypot(actor.motion[2]) > 0.1
                {
                    self.seated.insert(id);
                    actor.passenger = Some(super::Passenger { id, boarding: true });
                }
                actor.cart_push(obstacle.pos, reach);
            }
        }
    }
}
