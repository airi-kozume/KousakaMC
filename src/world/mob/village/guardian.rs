//! Natural defenders in populated villages. Sample before scanning for houses.
use super::{Mob, World, cell};
use crate::world::{
    mob::{MobPlayer, SPECIES, combat::column, tag},
    random::Draw,
};
use anyhow::{Context, Result};
use fastnbt::Value;

impl World {
    pub(crate) fn village_guardian(
        &mut self,
        mobs: &[Mob],
        players: &[MobPlayer],
        ticks: u32,
        seed: u64,
    ) -> Result<bool> {
        let residents: Vec<_> = mobs
            .iter()
            .filter(|m| {
                m.kind == 120
                    && m.health > 0
                    && players.iter().any(|p| {
                        (p.pos[0] - m.pos[0]).abs() <= 80. && (p.pos[2] - m.pos[2]).abs() <= 80.
                    })
            })
            .collect();
        let n = residents.len() as i32;
        let mut rng = Draw(seed);
        // Approximately one opportunity per 7000 ticks for each compact village.
        // Sample by resident, then cancel the greater weight of larger populations.
        // Even after tick lag, inspect at most one neighborhood per step.
        if n < 16 || rng.next(112_000) >= n.saturating_mul(ticks.min(7000) as i32) {
            return Ok(false);
        }
        let Some(anchor) = cell(residents[rng.next(n) as usize].pos) else {
            return Ok(false);
        };
        let Some(site) = self.census(anchor, mobs) else {
            return Ok(false);
        };
        if site.homes < 21
            || site.golems >= site.villagers / 16
            || rng.next(site.villagers as i32) >= 16
        {
            return Ok(false);
        }
        let species = SPECIES.iter().find(|s| s.0 == 99).unwrap();
        let mut entity = tag([0.; 3], 0, species);
        entity.insert("PlayerCreated".into(), Value::Byte(0));
        let model = Mob::from_tag(&entity).context("village golem")?;
        let [width, half_height, _] = model.half_size();
        for _ in 0..10 {
            let x = f64::from(site.center.x + rng.next(16) - 8);
            let y = f64::from(i32::from(site.center.y) + rng.next(6) - 3);
            let z = f64::from(site.center.z + rng.next(16) - 8);
            let pos = [x, y, z];
            let key = column(pos);
            if !self
                .subscriptions
                .values()
                .any(|&((cx, cz), r)| (key.0 - cx).abs() <= r && (key.1 - cz).abs() <= r)
                || !self.can_stand(&model, x, y, z)
                || mobs.iter().any(|m| {
                    let [w, h, d] = m.half_size();
                    m.health > 0
                        && (m.pos[0] - x).abs() < w + width
                        && (m.pos[2] - z).abs() < d + width
                        && m.pos[1] < y + 2. * half_height
                        && m.pos[1] + 2. * h > y
                })
                || players.iter().any(|p| {
                    (p.pos[0] - x).abs() < width + 0.3
                        && (p.pos[2] - z).abs() < width + 0.3
                        && p.pos[1] < y + 2. * half_height
                        && p.pos[1] + 1.8 > y
                })
            {
                continue;
            }
            let mut birth = tag(pos, self.mob_id(99), species);
            birth.insert("PlayerCreated".into(), Value::Byte(0));
            let mob = Mob::from_tag(&birth).context("village golem birth")?;
            let mut next = self.columns[&key].clone();
            next.level.entities()?.push(Value::Compound(birth));
            self.save_batch([&next])?;
            self.columns.insert(key, next);
            self.record_birth(key, mob);
            return Ok(true);
        }
        Ok(false)
    }
}
