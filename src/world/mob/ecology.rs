//! Simulation that creates native entities and saves them with their parent.
use super::{BlockPos, Coord, Mob, SPECIES, Tags, World, combat::column, tag};
use crate::{inventory::Item, world::Chunk};
use anyhow::{Context, Result};
use fastnbt::Value;
use std::collections::BTreeMap;

fn random() -> Result<u32> {
    getrandom::u32().map_err(|_| anyhow::anyhow!("random source unavailable"))
}
impl World {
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
