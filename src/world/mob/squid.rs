//! Water animal attempts use their own population count. A school
//! occupies one level in a pool, independent of the surface light.
use super::{BlockPos, Mob, MobPlayer, SPECIES, World, opacity, tag};
use crate::world::random::Draw;
use anyhow::{Context, Result};
use fastnbt::Value;
use std::collections::{BTreeMap, BTreeSet};

impl World {
    // The original emitted groups near 400 on a new ocean, and 6400 in a
    // tank opened at 6300. Account for batches straddling the boundary.
    pub(super) fn aquatic_due(&mut self, day: i64, animals: bool) -> bool {
        let now = day.div_euclid(400);
        let previous = std::mem::replace(&mut self.aquatic_period, now);
        animals && self.dimension == crate::world::Dimension::Overworld && previous + 1 == now
    }

    pub(crate) fn spawn_squid(&mut self, players: &[MobPlayer], seed: u64) -> Result<()> {
        // Limit applies at the start of a pass. A single original ocean
        // survey recorded eight groups arriving together.
        if players.is_empty()
            || self.dimension != crate::world::Dimension::Overworld
            || self.loaded_mobs().filter(|m| m.kind == 94).count() >= 5 * players.len()
        {
            return Ok(());
        }
        let mut area = BTreeSet::new();
        for p in players {
            if let Some(&((cx, cz), r)) = self.subscriptions.get(&p.id) {
                let r = r.min(6);
                for x in cx - r..=cx + r {
                    for z in cz - r..=cz + r {
                        if self.columns.contains_key(&(x, z)) {
                            area.insert((x, z));
                        }
                    }
                }
            }
        }
        let species = SPECIES.iter().find(|s| s.0 == 94).unwrap();
        let mut random = Draw(seed);
        let mut staged = BTreeMap::new();
        let mut births = Vec::new();
        let mut occupied: BTreeSet<_> = self
            .loaded_mobs()
            .filter(|m| m.kind == 94)
            .map(|m| {
                let [x, y, z] = m.pos;
                (x.floor() as i32, y.floor() as u8, z.floor() as i32)
            })
            .collect();
        // In large views, sample columns in random order before limiting the
        // burst. This keeps deep oceans from favoring a single side.
        let mut attempts: Vec<_> = area.iter().copied().collect();
        if attempts.len() > 49 {
            for i in (1..attempts.len()).rev() {
                attempts.swap(i, random.next(i as i32 + 1) as usize);
            }
        }
        for (cx, cz) in attempts {
            if births.len() >= 32 * players.len() {
                break;
            }
            let y = random.next(64) as u8;
            if !(46..=62).contains(&y) {
                continue;
            }
            let x = cx * 16 + random.next(16);
            let z = cz * 16 + random.next(16);
            // The original left homogeneous Mushroom Island and Shore
            // tanks empty. In mixed tanks a school can extend across
            // the border, so restrict its origin, not each member.
            let index = (x.rem_euclid(16) + 16 * z.rem_euclid(16)) as usize;
            if matches!(self.columns[&(cx, cz)].level.biomes[index], 14 | 15) {
                continue;
            }
            let mut group = 0;
            for i in 0..12 {
                let p = if i == 0 {
                    BlockPos { x, y, z }
                } else {
                    BlockPos {
                        x: x + random.next(11) - 5,
                        y,
                        z: z + random.next(11) - 5,
                    }
                };
                let key = p.column();
                if !area.contains(&key)
                    || !matches!(self.block(p).0, 8 | 9)
                    || opacity(self.block(p.adjacent(1).unwrap()).0) == 15
                {
                    if i == 0 {
                        break;
                    }
                    continue;
                }
                let pos = [p.x as f64 + 0.5, y as f64, p.z as f64 + 0.5];
                let near = |a: [f64; 3]| {
                    pos.iter().zip(a).map(|(u, v)| (u - v).powi(2)).sum::<f64>() < 24. * 24.
                };
                if near(self.spawn.map(f64::from))
                    || players.iter().any(|m| near(m.pos))
                    || !occupied.insert((p.x, p.y, p.z))
                {
                    continue;
                }
                let t = tag(pos, self.mob_id(94), species);
                births.push((key, Mob::from_tag(&t).context("squid spawn")?));
                staged
                    .entry(key)
                    .or_insert_with(|| self.columns[&key].clone())
                    .level
                    .entities()?
                    .push(Value::Compound(t));
                group += 1;
                if group == 4 {
                    break;
                }
            }
        }
        if !staged.is_empty() {
            self.save_batch(staged.values())?;
            self.columns.extend(staged);
            for (k, m) in births {
                self.record_birth(k, m);
            }
        }
        Ok(())
    }
}

#[test]
fn water_pass_has_its_own_clock_and_animal_switch() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut world = World::open(dir.path())?;
    assert!(!world.aquatic_due(6300, true));
    assert!(!world.aquatic_due(6399, true));
    assert!(world.aquatic_due(6404, true));
    assert!(!world.aquatic_due(6414, true));
    assert!(!world.aquatic_due(6801, false));
    assert!(!world.aquatic_due(6811, true));
    assert!(world.aquatic_due(7200, true));
    Ok(())
}
