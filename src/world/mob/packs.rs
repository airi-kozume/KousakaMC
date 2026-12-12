//! Natural Overworld wolf packs. Reuse the ordinary animal budget and save
//! all selected sites together when a pack crosses a column boundary.
use super::{BlockPos, Mob, MobPlayer, SPECIES, World, tag};
use crate::world::{Chunk, random::Draw};
use anyhow::{Context, Result};
use fastnbt::Value;
use std::collections::BTreeMap;

impl World {
    fn wolf_site(&self, x: i32, z: i32, players: &[MobPlayer], day: i64) -> Option<BlockPos> {
        let key = (x.div_euclid(16), z.div_euclid(16));
        let col = &self.columns.get(&key)?.level;
        let i = (x.rem_euclid(16) + z.rem_euclid(16) * 16) as usize;
        if !matches!(col.biomes[i], 4 | 5 | 18 | 19)
            || !self
                .subscriptions
                .values()
                .any(|&((cx, cz), r)| (key.0 - cx).abs() <= r && (key.1 - cz).abs() <= r)
        {
            return None;
        }
        // Wolves can start under trees, standing in tall grass or thin snow.
        let feet = (1..=col.height_map[i].min(254))
            .rev()
            .map(|y| BlockPos { x, y: y as u8, z })
            .find(|p| {
                col.read(p.adjacent(0).unwrap()).0 == 2
                    && matches!(col.read(*p), (0 | 31, _) | (78, 0))
                    && col.read(p.adjacent(1).unwrap()).0 == 0
                    && col.brightness(*p, day) >= 9
            })?;
        let near = |[px, py, pz]: [f64; 3]| {
            (x as f64 + 0.5 - px).powi(2)
                + (feet.y as f64 - py).powi(2)
                + (z as f64 + 0.5 - pz).powi(2)
                < 24. * 24.
        };
        if near(self.spawn.map(f64::from))
            || players.iter().any(|p| near(p.pos))
            || self
                .loaded_mobs()
                .any(|m| m.pos.map(|v| v.floor() as i32) == [x, feet.y as i32, z])
        {
            return None;
        }
        Some(feet)
    }

    pub(super) fn spawn_forest_pack(
        &mut self,
        players: &[MobPlayer],
        day: i64,
        seed: u64,
        budget: usize,
    ) -> Result<bool> {
        let mut rng = Draw(seed);
        // The original surveys found groups of four adults. Attempt rate,
        // offsets and number of site retries are estimates.
        if rng.next(12) != 0 {
            return Ok(false);
        }
        let [x, _, z] = players[rng.next(players.len() as i32) as usize].pos;
        let Some(center) = (0..24).find_map(|_| {
            self.wolf_site(
                x.floor() as i32 + rng.next(113) - 56,
                z.floor() as i32 + rng.next(113) - 56,
                players,
                day,
            )
        }) else {
            return Ok(false);
        };
        let mut sites = vec![center];
        for _ in 0..24 {
            if sites.len() == budget {
                break;
            }
            if let Some(p) = self.wolf_site(
                center.x + rng.next(9) - 4,
                center.z + rng.next(9) - 4,
                players,
                day,
            ) && p.y.abs_diff(center.y) <= 4
                && !sites.contains(&p)
            {
                sites.push(p);
            }
        }
        let species = SPECIES.iter().find(|s| s.0 == 95).unwrap();
        let mut staged: BTreeMap<_, Chunk> = BTreeMap::new();
        let mut births = Vec::new();
        for p in sites {
            let pos = [p.x as f64 + 0.5, p.y as f64, p.z as f64 + 0.5];
            let entity = tag(pos, self.mob_id(95), species);
            let mob = Mob::from_tag(&entity).context("wolf pack")?;
            let key = p.column();
            staged
                .entry(key)
                .or_insert_with(|| self.columns[&key].clone())
                .level
                .entities()?
                .push(Value::Compound(entity));
            births.push((key, mob));
        }
        self.save_batch(staged.values())?;
        self.columns.extend(staged);
        for (key, mob) in births {
            self.record_birth(key, mob);
        }
        Ok(true)
    }
}

// Paired Java grids place the horizontal edges at -16 and +17 for
// block-centered adults. Alerts reach across walls, independent of sight.
fn within_howl(from: &Mob, other: &Mob) -> bool {
    let [dx, dy, dz] = std::array::from_fn(|i| other.pos[i] - from.pos[i]);
    let [x, y, z] = other.half_size();
    dx > -16. - x && dx < 17. + x && dz > -16. - z && dz < 17. + z && dy > -4. - 2. * y && dy < 5.
}

impl World {
    pub(super) fn save_wolf_hit(
        &mut self,
        key: super::Coord,
        hit: Chunk,
        victim: &Mob,
        attacker: &str,
    ) -> Result<()> {
        let mut staged = BTreeMap::from([(key, hit)]);
        for &other in &self.mob_columns {
            if other.0.abs_diff(key.0) > 2 || other.1.abs_diff(key.1) > 2 {
                continue;
            }
            let original = &self.columns[&other];
            for (index, _, member) in super::mob_list(&original.level) {
                if member.kind != 95
                    || member.id == victim.id
                    || member.health <= 0
                    || member.aggro
                    || self.wolf_orders.contains_key(&member.id)
                    || !within_howl(victim, &member)
                {
                    continue;
                }
                let chunk = staged.entry(other).or_insert_with(|| original.clone());
                let Value::Compound(t) = &mut chunk.level.entities()?[index] else {
                    unreachable!()
                };
                // Sitting remains set on an alerted neighbor. Only the wolf
                // that was actually struck stands and receives damage.
                t.insert("Angry".into(), Value::Byte(1));
                t.insert("Anger".into(), Value::Short(600));
                t.insert("KousakaOpponent".into(), Value::String(attacker.to_owned()));
            }
        }
        self.save_batch(staged.values())?;
        self.columns.extend(staged);
        Ok(())
    }
}
