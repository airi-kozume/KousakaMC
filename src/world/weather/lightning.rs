//! Thunderstorms select surface cells around active Overworld players.
use super::{Weather, World};
use crate::world::{Dimension, MobEvents, MobPlayer};
use anyhow::Result;
use std::collections::BTreeSet;

impl Weather {
    fn strike_cells(&mut self, ticks: i32, players: &[MobPlayer]) -> Vec<(i32, i32)> {
        let mut active = BTreeSet::new();
        for player in players {
            let cx = (player.pos[0].floor() as i32).div_euclid(16);
            let cz = (player.pos[2].floor() as i32).div_euclid(16);
            for x in cx - 7..=cx + 7 {
                for z in cz - 7..=cz + 7 {
                    active.insert((x, z));
                }
            }
        }
        let mut cells = Vec::new();
        for _ in 0..ticks {
            for &(cx, cz) in &active {
                if self.draw.next(100000) == 0 {
                    cells.push((cx * 16 + self.draw.next(16), cz * 16 + self.draw.next(16)));
                }
            }
        }
        cells
    }
}

impl World {
    pub(crate) fn lightning_ticks(
        &mut self,
        ticks: i32,
        players: &[MobPlayer],
    ) -> Result<MobEvents> {
        let mut events = MobEvents::default();
        if self.dimension != Dimension::Overworld || !self.weather.storm() || players.is_empty() {
            return Ok(events);
        }
        for (x, z) in self.weather.strike_cells(ticks, players) {
            if x.unsigned_abs() >= 30_000_000 || z.unsigned_abs() >= 30_000_000 {
                continue;
            }
            let key = (x.div_euclid(16), z.div_euclid(16));
            if !self.load(key)? {
                continue;
            }
            let col = &self.columns[&key].level;
            let index = (x.rem_euclid(16) + 16 * z.rem_euclid(16)) as usize;
            if !col.rain_biome(index) {
                continue;
            }
            let y = col.rain_surface(index);
            let pos = [x, y, z];
            self.strike_livestock_and_creepers(pos)?;
            let mut bolt = vec![0x47];
            bolt.extend(self.entity_id().to_be_bytes());
            bolt.push(1);
            for v in pos {
                bolt.extend((v * 32).to_be_bytes());
            }
            for player in players {
                let squared = (0..3)
                    .map(|i| (player.pos[i] - f64::from(pos[i])).powi(2))
                    .sum::<f64>();
                if squared < 512. * 512. {
                    events.targeted.push((player.id, bolt.clone()));
                }
            }
        }
        Ok(events)
    }

    #[cfg(test)]
    pub(crate) fn seed_storm(&mut self, seed: u64) {
        self.weather.draw.0 = seed;
    }
}
