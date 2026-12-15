//! Optional village sieges. One midnight opportunity, local to occupied,
//! already loaded villages. Do not change ordinary hostile spawning.
use super::{BlockPos, Mob, World, cell};
use crate::world::{
    interaction::supports_door,
    mob::{MobPlayer, SPECIES, combat::distance, tag},
    random::Draw,
};
use anyhow::{Context, Result};
use fastnbt::Value;

pub(in crate::world) struct Sieges {
    pub(in crate::world::mob) enabled: bool,
    armed: bool,
    pending: Option<Wave>,
    rng: Draw,
}

struct Wave {
    center: BlockPos,
    origin: BlockPos,
    next: i64,
    left: u8,
}

// The small test village admitted observers 32 blocks south and on
// a balcony 31 south and 10 up. A square door-search box misses both
// elevation and the diagonal cutoff. Keep this separate from the census.
fn within_village(p: BlockPos, center: BlockPos) -> bool {
    let dx = f64::from(p.x) - f64::from(center.x);
    let dy = f64::from(p.y) - f64::from(center.y);
    let dz = f64::from(p.z) - f64::from(center.z);
    dx * dx + dy * dy + dz * dz < 33. * 33.
}

impl Sieges {
    pub(in crate::world) fn new(seed: u64) -> Self {
        Self {
            enabled: false,
            armed: false,
            pending: None,
            rng: Draw(seed),
        }
    }
    pub(in crate::world::mob) fn cancel(&mut self) {
        self.pending = None;
    }
}

impl World {
    pub(crate) fn enable_sieges(&mut self, enabled: bool) {
        self.sieges.enabled = enabled && self.difficulty != 0;
    }
    #[cfg(test)]
    pub(crate) fn seed_sieges(&mut self, seed: u64) {
        self.sieges.rng = Draw(seed);
    }

    pub(in crate::world::mob) fn midnight_siege(
        &mut self,
        mobs: &[Mob],
        players: &[MobPlayer],
        clock: i64,
        day: i64,
    ) -> Result<()> {
        let time = day.rem_euclid(24000);
        if !(12540..23460).contains(&time) {
            self.sieges.armed = true;
            self.sieges.cancel();
            return Ok(());
        }
        if self.sieges.armed && time >= 18000 {
            self.sieges.armed = false;
            if time < 18020 && self.sieges.rng.next(10) == 0 {
                self.sieges.pending = self.begin_wave(mobs, players, clock);
            }
        }
        let Some(mut wave) = self.sieges.pending.take() else {
            return Ok(());
        };
        if !players
            .iter()
            .any(|p| cell(p.pos).is_some_and(|pos| within_village(pos, wave.center)))
        {
            return Ok(());
        }
        if clock >= wave.next {
            self.wave_birth(wave.origin, mobs, players)?;
            wave.next = clock + 3;
            wave.left -= 1;
        }
        if wave.left > 0 {
            self.sieges.pending = Some(wave);
        }
        Ok(())
    }

    fn begin_wave(&mut self, mobs: &[Mob], players: &[MobPlayer], clock: i64) -> Option<Wave> {
        if mobs
            .iter()
            .filter(|m| m.kind == 120 && m.health > 0)
            .count()
            < 20
        {
            return None;
        }
        // Bound the census work even when many players share a settlement.
        let start = self.sieges.rng.next(players.len() as i32) as usize;
        for player in players
            .iter()
            .cycle()
            .skip(start)
            .take(players.len().min(8))
        {
            let Some(pos) = cell(player.pos) else {
                continue;
            };
            // Discover doors from a resident, so a player approaching from
            // the outskirts does not shift the center or truncate the count.
            let anchor = mobs
                .iter()
                .filter(|m| m.kind == 120 && m.health > 0)
                .map(|m| (m, distance(player.pos, m.pos)))
                .filter(|(_, d)| *d < 80.)
                .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.id.cmp(&b.0.id)))
                .and_then(|(m, _)| cell(m.pos));
            let Some(site) = anchor.and_then(|p| self.census(p, mobs)) else {
                continue;
            };
            let center = site.center;
            if site.homes < 10 || site.villagers < 20 || !within_village(pos, center) {
                continue;
            }
            let theta = f64::from(self.sieges.rng.next(65536)) * std::f64::consts::TAU / 65536.;
            let origin = BlockPos {
                x: center.x + (theta.cos() * 25.6) as i32,
                z: center.z + (theta.sin() * 25.6) as i32,
                ..center
            };
            return Some(Wave {
                center,
                origin,
                next: clock,
                left: 20,
            });
        }
        None
    }

    fn wave_birth(&mut self, origin: BlockPos, mobs: &[Mob], players: &[MobPlayer]) -> Result<()> {
        let species = SPECIES.iter().find(|s| s.0 == 54).unwrap();
        let zombie = Mob::from_tag(&tag([0.; 3], 0, species)).context("siege zombie")?;
        for _ in 0..10 {
            let rng = &mut self.sieges.rng;
            let y = i32::from(origin.y) + rng.next(6) - 3;
            if !(1..=252).contains(&y) {
                continue;
            }
            let feet = BlockPos {
                x: origin.x + rng.next(16) - 8,
                y: y as u8,
                z: origin.z + rng.next(16) - 8,
            };
            let key = feet.column();
            let pos = [f64::from(feet.x), f64::from(y), f64::from(feet.z)];
            let [x, y, z] = pos;
            // The original allowed births intersecting glass and slabs.
            // Keep the light exception but require clear air and a solid floor.
            if !self
                .subscriptions
                .values()
                .any(|&((cx, cz), r)| (key.0 - cx).abs() <= r && (key.1 - cz).abs() <= r)
                || !self.contains(feet)
                || !supports_door(self.block(feet.adjacent(0).unwrap()).0)
                || self.block(feet).0 != 0
                || self.block(feet.adjacent(1).unwrap()).0 != 0
                || !self.can_stand(&zombie, x, y, z)
                || players.iter().any(|p| {
                    (p.pos[0] - x).abs() < 0.6
                        && (p.pos[1] - y).abs() < 1.8
                        && (p.pos[2] - z).abs() < 0.6
                })
                || mobs.iter().any(|m| {
                    let [w, h, d] = m.half_size();
                    m.health > 0
                        && (m.pos[0] - x).abs() < w + 0.3
                        && (m.pos[2] - z).abs() < d + 0.3
                        && m.pos[1] < y + 1.8
                        && m.pos[1] + 2. * h > y
                })
            {
                continue;
            }
            let birth = tag(pos, self.mob_id(54), species);
            let mob = Mob::from_tag(&birth).context("new siege zombie")?;
            let mut next = self.columns[&key].clone();
            next.level.entities()?.push(Value::Compound(birth));
            self.save_batch([&next])?;
            self.columns.insert(key, next);
            self.record_birth(key, mob);
            break;
        }
        Ok(())
    }
}
