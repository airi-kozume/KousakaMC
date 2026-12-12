//! Resolve nearby vehicle pairs after each vehicle takes its individual step.
use super::{Coord, Vehicle, VehicleBody, World, boat, column};
use std::collections::{BTreeSet, HashMap};

const REACH: f64 = 1.18;

pub(super) struct Neighborhood(HashMap<Coord, BTreeSet<usize>>);

impl Neighborhood {
    pub fn new(vehicles: &[Vehicle]) -> Self {
        let mut bins = HashMap::<_, BTreeSet<_>>::new();
        for (i, v) in vehicles.iter().enumerate() {
            bins.entry(column(v.pos)).or_default().insert(i);
        }
        Self(bins)
    }

    fn within(&self, [x, y, z]: [f64; 3], reach: f64) -> impl Iterator<Item = usize> + '_ {
        let (left, north) = column([x - reach, y, z - reach]);
        let (right, south) = column([x + reach, y, z + reach]);
        (left..=right).flat_map(move |cx| {
            (north..=south).flat_map(move |cz| self.0.get(&(cx, cz)).into_iter().flatten().copied())
        })
    }

    pub fn hulls(&self, vehicles: &[Vehicle], i: usize) -> Vec<[f64; 3]> {
        // Two half-widths plus the maximum horizontal displacement in a tick.
        self.within(vehicles[i].pos, 1.9)
            .filter_map(|j| {
                let v = &vehicles[j];
                (j != i && v.damage <= 40 && matches!(v.body, VehicleBody::Boat(h) if !h.broken))
                    .then_some(v.pos)
            })
            .collect()
    }

    pub fn carts(&self, vehicles: &[Vehicle], i: usize) -> Vec<[f64; 3]> {
        self.within(vehicles[i].pos, 1.4)
            .filter_map(|j| {
                let v = &vehicles[j];
                (j != i && v.damage <= 40 && !v.body.is_boat()).then_some(v.pos)
            })
            .collect()
    }

    pub fn resolve(&mut self, world: &World, vehicles: &mut [Vehicle], i: usize, old: Coord) {
        if vehicles.len() <= 1 {
            return;
        }
        let pos = vehicles[i].pos;
        let here = column(pos);
        if old != here {
            if let Some(bin) = self.0.get_mut(&old) {
                bin.remove(&i);
            }
            self.0.entry(here).or_default().insert(i);
        }
        let is_boat = vehicles[i].body.is_boat();
        let reach = if is_boat { boat::REACH } else { REACH };
        let heading = (!is_boat).then(|| vehicles[i].heading(world));
        for j in self.within(pos, reach) {
            if let Ok([actor, other]) = vehicles.get_disjoint_mut([i, j]) {
                if other.damage > 40 {
                    continue;
                }
                match (heading, other.body) {
                    (None, VehicleBody::Boat(hull)) if !hull.broken => boat::separate(actor, other),
                    (Some(direction), kind) if !kind.is_boat() => bump(actor, other, direction),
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

// Touching faces stop movement before the usual
// separation impulse. Carts that already overlap can still move apart.
pub(super) fn clip_carts(pos: [f64; 3], others: &[[f64; 3]], axis: usize, mut travel: f64) -> f64 {
    let width = f64::from(0.98f32);
    let size = [width, HEIGHT, width];
    for other in others {
        if (0..3).any(|k| k != axis && (pos[k] - other[k]).abs() >= size[k] - 1e-9) {
            continue;
        }
        let gap = (other[axis] - pos[axis]) * travel.signum() - size[axis];
        if gap >= -1e-9 && gap < travel.abs() {
            travel = gap.max(0.).copysign(travel);
        }
    }
    travel
}
