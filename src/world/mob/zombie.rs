//! Level-ground pursuit and melee for a zombie with a visible Survival target.
use super::{BlockPos, Mob, MobPlayer, World};
use crate::world::ground::motion::extent;

pub(super) struct Pursuit {
    pub pos: [f64; 3],
    pub yaw: f32,
    pub victim: Option<i32>,
}

impl World {
    fn visible_to_zombie(&self, from: [f64; 3], to: [f64; 3], distance: f64) -> bool {
        let steps = (distance * 4.).ceil() as usize;
        (1..steps).all(|i| {
            let t = i as f64 / steps as f64;
            let [x, y, z] = std::array::from_fn(|a| from[a] + (to[a] - from[a]) * t);
            let eye = y + 1.62;
            if !(0.0..256.).contains(&eye) {
                return false;
            }
            let p = BlockPos {
                x: x.floor() as i32,
                y: eye.floor() as u8,
                z: z.floor() as i32,
            };
            let (id, meta) = self.block(p);
            self.contains(p)
                && extent(id, meta).is_none_or(|(lo, hi)| eye.fract() < lo || eye.fract() >= hi)
        })
    }

    pub(super) fn zombie_can_stand(&self, x: f64, y: f64, z: f64) -> bool {
        if !(1.0..254.).contains(&y) {
            return false;
        }
        for cx in (x - 0.3).floor() as i32..=(x + 0.3).floor() as i32 {
            for cz in (z - 0.3).floor() as i32..=(z + 0.3).floor() as i32 {
                let feet = BlockPos {
                    x: cx,
                    y: y.floor() as u8,
                    z: cz,
                };
                if !self.contains(feet) {
                    return false;
                }
                let (floor, m) = self.block(feet.adjacent(0).unwrap());
                if !extent(floor, m).is_some_and(|(_, top)| top == 1.) {
                    return false;
                }
                for cy in feet.y..=(y + 1.8).floor() as u8 {
                    let (id, m) = self.block(BlockPos { y: cy, ..feet });
                    if extent(id, m).is_some_and(|(lo, hi)| {
                        y < f64::from(cy) + hi && y + 1.8 > f64::from(cy) + lo
                    }) {
                        return false;
                    }
                }
            }
        }
        true
    }

    pub(super) fn zombie_pursuit(
        &self,
        mob: &Mob,
        players: &[MobPlayer],
        ticks: u32,
    ) -> Option<Pursuit> {
        let (player, _) = players
            .iter()
            .filter_map(|p| {
                let distance = (p.pos[0] - mob.pos[0])
                    .hypot(p.pos[2] - mob.pos[2])
                    .hypot(p.pos[1] - mob.pos[1]);
                (distance < 16. && self.visible_to_zombie(mob.pos, p.pos, distance))
                    .then_some((p, distance))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))?;
        let [mut x, y, mut z] = mob.pos;
        let dx = player.pos[0] - x;
        let dz = player.pos[2] - z;
        let horizontal = dx.hypot(dz);
        let yaw = if horizontal > 0. {
            (-dx.atan2(dz)).to_degrees() as f32
        } else {
            mob.yaw
        };
        if horizontal > 1. {
            for _ in 0..ticks.min(10) {
                let step = ((player.pos[0] - x).hypot(player.pos[2] - z) - 1.).clamp(0., 0.14);
                let next_x = x + dx / horizontal * step;
                let next_z = z + dz / horizontal * step;
                if step == 0. || !self.zombie_can_stand(next_x, y, next_z) {
                    break;
                }
                x = next_x;
                z = next_z;
            }
        }
        let close =
            (player.pos[0] - x).hypot(player.pos[2] - z) < 1.5 && (player.pos[1] - y).abs() < 1.;
        Some(Pursuit {
            pos: [x, y, z],
            yaw,
            victim: close.then_some(player.id),
        })
    }
}
