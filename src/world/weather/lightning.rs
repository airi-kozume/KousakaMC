//! Thunderstorms select surface cells around active Overworld players.
use super::{Weather, World};
use crate::world::{Dimension, MobEvents, MobPlayer};
use anyhow::Result;
use std::collections::BTreeSet;

impl Weather {
    fn strike_cells(&mut self, ticks: i32, players: &[MobPlayer]) -> Vec<(i32, i32, i32)> {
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
        for tick in 0..ticks {
            for &(cx, cz) in &active {
                if self.draw.next(100000) == 0 {
                    cells.push((
                        tick,
                        cx * 16 + self.draw.next(16),
                        cz * 16 + self.draw.next(16),
                    ));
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
        if self.dimension != Dimension::Overworld || players.is_empty() {
            self.weather.flashes.clear();
            return Ok(events);
        }
        if !self.weather.storm() && self.weather.flashes.is_empty() {
            return Ok(events);
        }
        let cells = if self.weather.storm() {
            self.weather.strike_cells(ticks, players)
        } else {
            Vec::new()
        };
        let mut cells = cells.into_iter().peekable();
        for tick in 0..ticks {
            let mut due = Vec::new();
            self.weather.flashes.retain_mut(|(delay, pos)| {
                *delay -= 1;
                if *delay == 0 {
                    due.push(*pos);
                }
                *delay > 0
            });
            for pos in due {
                self.ignite_storm_cell(pos, &mut events)?;
                self.lightning_contact(pos, players, &mut events)?;
            }
            while let Some((_, x, z)) = cells.next_if(|c| c.0 == tick) {
                self.start_bolt(x, z, players, &mut events)?;
            }
        }
        Ok(events)
    }

    fn start_bolt(
        &mut self,
        x: i32,
        z: i32,
        players: &[MobPlayer],
        events: &mut MobEvents,
    ) -> Result<()> {
        if x.unsigned_abs() >= 30_000_000 || z.unsigned_abs() >= 30_000_000 {
            return Ok(());
        }
        let key = (x.div_euclid(16), z.div_euclid(16));
        if !self.load(key)? {
            return Ok(());
        }
        let col = &self.columns[&key].level;
        let index = (x.rem_euclid(16) + 16 * z.rem_euclid(16)) as usize;
        if !col.rain_biome(index) {
            return Ok(());
        }
        let y = col.rain_surface(index);
        let pos = [x, y, z];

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
        self.lightning_contact(pos, players, events)?;
        // Successive flashes belong to one visible bolt. Entities can enter or leave between hits.
        let mut delay = 0;
        for _ in 0..1 + self.weather.draw.next(3) {
            delay += 2 + self.weather.draw.next(9);
            self.weather.flashes.push((delay, pos));
        }
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn seed_storm(&mut self, seed: u64) {
        self.weather.draw.0 = seed;
    }
}
