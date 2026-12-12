//! Simulation that creates native entities and saves them with their parent.
use super::{BlockPos, Coord, Mob, SPECIES, Tags, World, combat::column, tag};
use crate::{inventory::Item, world::Chunk};
use anyhow::{Context, Result};
use fastnbt::Value;
use std::collections::BTreeMap;

/// Java observers saw grazing animals under open midnight skies and on
/// grass below a glowstone ceiling. Check both unattenuated light channels.
pub(super) fn pasture(
    world: &World,
    col: &super::Column,
    x: i32,
    z: i32,
    surface: i32,
) -> Option<i32> {
    (1..=surface.min(252)).rev().find(|&y| {
        let p = BlockPos { x, y: y as u8, z };
        if col.read(p.adjacent(0).unwrap()).0 != 2
            || col.read(p.adjacent(1).unwrap()).0 != 0
            || col.brightness(p, 6000) < 9
        {
            return false;
        }
        match col.read(p) {
            (0, _) => true,
            // A herd can extend from open terrain into low vegetation
            // or thin snow. Four blocks is an estimated search radius.
            (31, _) | (37 | 78, 0) => (-4..=4).any(|dx| {
                (-4..=4).any(|dz| {
                    let q = BlockPos {
                        x: x + dx,
                        z: z + dz,
                        ..p
                    };
                    world.contains(q) && world.block(q).0 == 0
                })
            }),
            _ => false,
        }
    })
}

fn random() -> Result<u32> {
    getrandom::u32().map_err(|_| anyhow::anyhow!("random source unavailable"))
}
impl World {
    // Ocelots appeared on the frequent monster pass even on Peaceful. With
    // animals off the Java server immediately destroyed the new entities.
    pub(crate) fn frequent_group(
        &mut self,
        players: &[super::MobPlayer],
        day: i64,
        animals: bool,
        seed: u64,
    ) -> Result<()> {
        if animals && self.dimension == crate::world::Dimension::Overworld {
            self.jungle_family(players, seed)?;
        }
        if self.difficulty != 0 {
            self.spawn_group(players, day, true, seed)?;
        }
        Ok(())
    }

    fn jungle_family(&mut self, players: &[super::MobPlayer], seed: u64) -> Result<()> {
        // Attempt frequency and the local cap are estimates. Leave room for a
        // complete litter even when the last adult reaches the cap.
        let mut rng = crate::world::random::Draw(seed);
        if rng.next(8) != 0 {
            return Ok(());
        }
        let anchor = players[rng.next(players.len() as i32) as usize].pos;
        for _ in 0..16 {
            let x = anchor[0].floor() as i32 + rng.next(113) - 56;
            let z = anchor[2].floor() as i32 + rng.next(113) - 56;
            let key = (x.div_euclid(16), z.div_euclid(16));
            let Some(chunk) = self.columns.get(&key) else {
                continue;
            };
            let col = &chunk.level;
            let i = (x.rem_euclid(16) + z.rem_euclid(16) * 16) as usize;
            if !matches!(col.biomes[i], 21 | 22)
                || !self
                    .subscriptions
                    .values()
                    .any(|&((cx, cz), r)| (key.0 - cx).abs() <= r && (key.1 - cz).abs() <= r)
            {
                continue;
            }
            // Search beneath the canopy. Every confirmed stand in our
            // mixed-floor Java census had grass underneath, including at Y63.
            let Some(y) = (63..=col.height_map[i].min(254)).rev().find(|&h| {
                let block = |dy| {
                    col.read(BlockPos {
                        x,
                        y: (h + dy) as u8,
                        z,
                    })
                    .0
                };
                block(-1) == 2 && block(0) == 0 && block(1) == 0
            }) else {
                continue;
            };
            let pos = [x as f64 + 0.5, y as f64, z as f64 + 0.5];
            let dist2 = |a: [f64; 3]| pos.iter().zip(a).map(|(v, w)| (v - w).powi(2)).sum::<f64>();
            if dist2(self.spawn.map(f64::from)) < 24. * 24.
                || players.iter().any(|p| dist2(p.pos) < 24. * 24.)
            {
                continue;
            }
            let mut adults = 0;
            for mob in self.loaded_mobs() {
                let d = dist2(mob.pos);
                if d < 1. {
                    return Ok(());
                }
                if mob.kind == 98 && mob.owner.is_empty() && mob.age >= 0 && d < 64. * 64. {
                    adults += 1;
                    if adults >= 4 {
                        return Ok(());
                    }
                }
            }
            let species = SPECIES.iter().find(|s| s.0 == 98).unwrap();
            let mut next = chunk.clone();
            let mut births = Vec::new();
            let litter = if rng.next(7) == 0 { 3 } else { 1 };
            for n in 0..litter {
                let mut entity = tag(pos, self.mob_id(98), species);
                if n > 0 {
                    entity.insert("Age".into(), Value::Int(-24_000));
                }
                births.push(Mob::from_tag(&entity).context("wild ocelot")?);
                next.level.entities()?.push(Value::Compound(entity));
            }
            self.save_batch([&next])?;
            self.columns.insert(key, next);
            for mob in births {
                self.record_birth(key, mob);
            }
            break;
        }
        Ok(())
    }
    pub(in crate::world) fn hatch_silverfish(&mut self, p: BlockPos) -> (Coord, Tags) {
        let pos = [f64::from(p.x) + 0.5, f64::from(p.y), f64::from(p.z) + 0.5];
        let species = SPECIES
            .iter()
            .find(|s| s.0 == 60)
            .expect("silverfish species");
        (p.column(), tag(pos, self.mob_id(60), species))
    }

    pub(in crate::world) fn pumpkin_golem(
        &mut self,
        head: BlockPos,
    ) -> Option<(Vec<BlockPos>, Coord, Tags)> {
        let body = head.adjacent(0)?;
        let base = body.adjacent(0)?;
        let material = self.block(body).0;
        if self.block(base).0 != material {
            return None;
        }
        let mut parts = vec![head, body, base];
        let kind = match material {
            80 => 97,
            42 => {
                let arms = [(4, 5), (2, 3)].into_iter().find_map(|(a, b)| {
                    let arms = [body.adjacent(a)?, body.adjacent(b)?];
                    arms.iter().all(|p| self.block(*p).0 == 42).then_some(arms)
                })?;
                parts.extend(arms);
                99
            }
            _ => return None,
        };
        let pos = [
            f64::from(base.x) + 0.5,
            f64::from(base.y) + 0.05,
            f64::from(base.z) + 0.5,
        ];
        let mut mob = tag(
            pos,
            self.mob_id(kind),
            SPECIES.iter().find(|s| s.0 == kind)?,
        );
        if kind == 99 {
            mob.insert("PlayerCreated".into(), Value::Byte(1));
        }
        Some((parts, base.column(), mob))
    }
    pub(super) fn split_slime(&mut self, mob: &Mob, key: Coord, parent: Chunk) -> Result<()> {
        let mut staged = BTreeMap::from([(key, parent)]);
        let size = mob.variant / 2;
        let mut births = Vec::new();
        let species = SPECIES.iter().find(|s| s.0 == mob.kind).unwrap();
        for n in 0..2 + random()? % 3 {
            let spread = f64::from(mob.variant) * 0.125;
            let pos = [
                mob.pos[0] + if n & 1 == 0 { -spread } else { spread },
                mob.pos[1] + 0.1,
                mob.pos[2] + if n & 2 == 0 { -spread } else { spread },
            ];
            let dest = column(pos);
            if !self.load(dest)? {
                continue;
            }
            let mut child = tag(pos, self.mob_id(species.0), species);
            child.insert("Size".into(), Value::Int(i32::from(size) - 1));
            child.insert("Health".into(), Value::Short(i16::from(size).pow(2)));
            births.push((dest, Mob::from_tag(&child).context("new slime")?));
            staged
                .entry(dest)
                .or_insert_with(|| self.columns[&dest].clone())
                .level
                .entities()?
                .push(Value::Compound(child));
        }
        self.save_batch(staged.values())?;
        self.mob_columns.extend(staged.keys().copied());
        self.columns.extend(staged);
        for (key, mob) in births {
            self.record_birth(key, mob);
        }
        Ok(())
    }
    pub(super) fn tick_chicken(
        &mut self,
        key: Coord,
        index: usize,
        mob: &Mob,
        t: &mut Tags,
        ticks: u32,
    ) -> Result<()> {
        let interval = || random().map(|n| 6000 + (n % 6000) as i32);
        let left = match t.get("EggLayTime").and_then(Value::as_i64) {
            Some(value) => value.clamp(0, 12000) as i32,
            None => interval()?,
        } - ticks.min(12000) as i32;
        if left > 0 {
            t.insert("EggLayTime".into(), Value::Int(left));
            return Ok(());
        }
        t.insert("EggLayTime".into(), Value::Int(interval()?));
        let mut chunk = self.columns[&key].clone();
        chunk.level.entities()?[index] = Value::Compound(t.clone());
        let mut pos = mob.pos;
        pos[1] += 0.25;
        let egg = Item::new(344, 1, 0);
        let i = chunk.level.append_drop(pos, &egg, 10, [0.; 3])?;
        self.save_batch([&chunk])?;
        self.columns.insert(key, chunk);
        self.register_drop(key, i, pos, egg, 10, [0.; 3]);
        Ok(())
    }
}

// Match the geographic slime filter. Keep the two horizontal polynomial
// contributions separate because their quadratic terms wrap at different widths.
pub(super) fn slime_chunk(world_seed: i64, (x, z): Coord) -> bool {
    let west = x.wrapping_mul(x).wrapping_mul(4_987_142);
    let east = x.wrapping_mul(5_947_611);
    let north = i64::from(z.wrapping_mul(z)) * 4_392_871;
    let south = z.wrapping_mul(389_711);
    let offset = i64::from(west) + i64::from(east) + north + i64::from(south);
    // Java's 48-bit random stream, sampled uniformly over ten choices.
    const MULT: u64 = 25_214_903_917;
    let mut state = (world_seed.wrapping_add(offset) as u64) ^ 987_234_911 ^ MULT;
    loop {
        state = state.wrapping_mul(MULT).wrapping_add(11) & ((1 << 48) - 1);
        let n = state >> 17;
        if n < 2_147_483_640 {
            return n.is_multiple_of(10);
        }
    }
}

#[test]
fn daylight_slime_sites_on_the_original_flat_seed() {
    for key in [
        (-27, 13),
        (-20, 12),
        (-28, 16),
        (-20, 15),
        (-25, 8),
        (-26, 12),
        (-27, 8),
        (-22, 17),
        (-23, 7),
        (-26, 13),
        (-19, 8),
        (-25, 9),
        (-29, 15),
    ] {
        assert!(slime_chunk(12529, key), "{key:?}");
    }
    assert!(slime_chunk(0, (1, -3)));
    assert!(!slime_chunk(0, (0, 0)));
}
