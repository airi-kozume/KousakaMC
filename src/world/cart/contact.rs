//! Resolve nearby cart pairs after each vehicle takes its individual step.
use super::{Cart, CartBody, Coord, World, column};
use std::collections::{BTreeSet, HashMap};

const REACH: f64 = 1.18;

pub(super) struct Neighborhood(HashMap<Coord, BTreeSet<usize>>);

impl Neighborhood {
    pub fn new(carts: &[Cart]) -> Self {
        let mut bins = HashMap::<_, BTreeSet<_>>::new();
        for (i, c) in carts.iter().enumerate() {
            bins.entry(column(c.pos)).or_default().insert(i);
        }
        Self(bins)
    }

    pub fn resolve(&mut self, world: &World, carts: &mut [Cart], i: usize, old: Coord) {
        if carts.len() <= 1 {
            return;
        }
        let [x, y, z] = carts[i].pos;
        let here = column(carts[i].pos);
        if old != here {
            if let Some(bin) = self.0.get_mut(&old) {
                bin.remove(&i);
            }
            self.0.entry(here).or_default().insert(i);
        }
        let (left, north) = column([x - REACH, y, z - REACH]);
        let (right, south) = column([x + REACH, y, z + REACH]);
        let heading = carts[i].heading(world);
        for cx in left..=right {
            for cz in north..=south {
                if let Some(bin) = self.0.get(&(cx, cz)) {
                    for &j in bin {
                        if let Ok([actor, other]) = carts.get_disjoint_mut([i, j]) {
                            bump(actor, other, heading);
                        }
                    }
                }
            }
        }
    }
}

fn bump(a: &mut Cart, b: &mut Cart, heading: [f64; 2]) {
    let dx = b.pos[0] - a.pos[0];
    let dz = b.pos[2] - a.pos[2];
    if dx.abs() >= REACH || dz.abs() >= REACH || (a.pos[1] - b.pos[1]).abs() >= 0.7 {
        return;
    }
    let distance = dx.hypot(dz);
    // A passing engine leaves a cart on the adjacent parallel track at rest.
    if distance < 0.01 || (dx * heading[0] + dz * heading[1]).abs() < 0.8 * distance {
        return;
    }
    let engine_a = matches!(a.body, CartBody::Furnace(_));
    let engine_b = matches!(b.body, CartBody::Furnace(_));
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
