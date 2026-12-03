//! Protocol-29 enchanting. Offer ranges and enchantment families were sampled
//! through the original server. Selection weights and thresholds are approximations.
use super::{
    BlockPos, World,
    random::{self, Draw},
};
use crate::{
    inventory::{Item, PlayerState},
    play::Pose,
};
use anyhow::Result;
use fastnbt::Value;
use std::collections::HashMap;

fn candidates(id: i16) -> &'static [i16] {
    match id {
        267 | 268 | 272 | 276 | 283 => &[16, 17, 18, 19, 20, 21],
        256..=258 | 269..=271 | 273..=275 | 277..=279 | 284..=286 => &[32, 33, 34, 35],
        261 => &[48, 49, 50, 51],
        298..=317 => match (id - 298) % 4 {
            0 => &[0, 1, 3, 4, 5, 6],
            3 => &[0, 1, 2, 3, 4],
            _ => &[0, 1, 3, 4],
        },
        _ => &[],
    }
}
fn weight_level(effect: i16, power: i32) -> Option<(i32, i16)> {
    // Rarer effects appear alongside common ones on the same native item.
    let (weight, first, step, max) = match effect {
        0 => (10, 1, 11, 4),
        1 => (5, 8, 8, 4),
        2 => (5, 5, 6, 4),
        3 => (2, 5, 8, 4),
        4 => (5, 3, 6, 4),
        5 => (2, 10, 10, 3),
        6 => (2, 1, 1, 1),
        16 => (10, 1, 11, 5),
        17 | 18 => (5, 5, 8, 5),
        19 => (5, 5, 20, 2),
        20 => (2, 10, 20, 2),
        21 => (2, 15, 9, 3),
        32 => (10, 1, 10, 5),
        33 => (1, 15, 1, 1),
        34 => (5, 5, 8, 3),
        35 => (2, 15, 9, 3),
        48 => (10, 1, 10, 5),
        49 => (2, 12, 20, 2),
        50 | 51 => (1, 20, 1, 1),
        _ => return None,
    };
    (power >= first).then(|| (weight, ((power - first) / step + 1).min(max) as i16))
}
fn compatible(a: i16, b: i16) -> bool {
    let group = |id| match id {
        0 | 1 | 3 | 4 => 100,
        16..=18 => 101,
        33 | 35 => 102,
        id => id,
    };
    group(a) != group(b)
}
fn roll(item: &Item, cost: i16, rng: &mut Draw) -> Vec<(i16, i16)> {
    let material = match item.id {
        283..=286 | 314..=317 => 22,
        267 | 256..=258 | 268..=271 | 298..=301 => 15,
        272..=275 => 5,
        261 => 1,
        _ => 10,
    };
    let bonus = rng.next(material / 2 + 1);
    let power = (i32::from(cost) + 1 + bonus) * (90 + rng.next(21)) / 100;
    let mut pool: Vec<_> = candidates(item.id)
        .iter()
        .filter_map(|&id| weight_level(id, power.max(1)).map(|(weight, level)| (id, level, weight)))
        .collect();
    let mut result = Vec::new();
    let mut chance = power;
    while !pool.is_empty() {
        let mut ticket = rng.next(pool.iter().map(|row| row.2).sum());
        let &(effect, level, _) = pool
            .iter()
            .find(|row| {
                ticket -= row.2;
                ticket < 0
            })
            .unwrap();
        result.push((effect, level));
        pool.retain(|row| compatible(row.0, effect));
        if rng.next(50) >= chance {
            break;
        }
        chance /= 2;
    }
    result
}
impl World {
    fn bookshelf_count(&mut self, p: BlockPos) -> Result<i32> {
        let Some(top) = p.y.checked_add(1) else {
            return Ok(0);
        };
        let mut shelves = 0;
        for dx in -2i32..=2 {
            for dz in -2i32..=2 {
                if dx.abs().max(dz.abs()) != 2 {
                    continue;
                }
                let shelf = BlockPos {
                    x: p.x + dx,
                    y: p.y,
                    z: p.z + dz,
                };
                let gap = BlockPos {
                    x: p.x + dx.signum(),
                    y: p.y,
                    z: p.z + dz.signum(),
                };
                self.load(shelf.column())?;
                self.load(gap.column())?;
                if [p.y, top]
                    .into_iter()
                    .all(|y| self.block(BlockPos { y, ..gap }).0 == 0)
                {
                    shelves += [p.y, top]
                        .into_iter()
                        .filter(|&y| self.block(BlockPos { y, ..shelf }).0 == 47)
                        .count() as i32;
                }
            }
        }
        Ok(shelves.min(30))
    }
    pub(super) fn enchant_offers(&mut self, p: BlockPos, item: Option<&Item>) -> Result<[i16; 3]> {
        let Some(item) = item else { return Ok([0; 3]) };
        if candidates(item.id).is_empty()
            || item
                .native_stack()?
                .get("tag")
                .is_some_and(|v| matches!(v,Value::Compound(t) if t.contains_key("ench")))
        {
            return Ok([0; 3]);
        }
        let shelves = self.bookshelf_count(p)?;
        let mut rng = Draw(random::seed()?);
        let mut base = || 1 + rng.next(5) + shelves / 2 + rng.next(shelves + 1);
        Ok([
            (base() / 2 + 1) as i16,
            (2 * base() / 3 + 1) as i16,
            base() as i16,
        ])
    }
    pub(crate) fn enchant(
        &mut self,
        p: BlockPos,
        name: &str,
        pose: &Pose,
        inv: &mut PlayerState,
        choice: u8,
        creative: bool,
    ) -> Result<bool> {
        let Some(&cost) = inv.enchant_costs.get(usize::from(choice)) else {
            return Ok(false);
        };
        let Some(item) = inv.enchant_item.as_ref() else {
            return Ok(false);
        };
        if cost <= 0
            || !creative && i32::from(cost) > inv.life.xp.level
            || !self.load(p.column())?
            || self.block(p).0 != 116
        {
            return Ok(false);
        }
        let Some(enchanted) = enchant_equipment(item, cost, &mut Draw(random::seed()?))? else {
            return Ok(false);
        };
        let mut next = inv.clone();
        next.enchant_item = Some(enchanted);
        next.enchant_costs = [0; 3];
        next.life.xp.level = (next.life.xp.level - i32::from(cost)).max(0);
        self.save_player(name, pose, &next)?;
        *inv = next;
        Ok(true)
    }
}

pub(super) fn enchant_equipment(item: &Item, cost: i16, rng: &mut Draw) -> Result<Option<Item>> {
    let mut stack = item.native_stack()?;
    let Value::Compound(tag) = stack
        .entry("tag".to_string())
        .or_insert_with(|| Value::Compound(HashMap::new()))
    else {
        return Ok(None);
    };
    if tag.contains_key("ench") {
        return Ok(None);
    }
    let effects = roll(item, cost, rng);
    if effects.is_empty() {
        return Ok(None);
    }
    tag.insert(
        "ench".into(),
        Value::List(
            effects
                .into_iter()
                .map(|(id, lvl)| {
                    Value::Compound(HashMap::from([
                        ("id".into(), Value::Short(id)),
                        ("lvl".into(), Value::Short(lvl)),
                    ]))
                })
                .collect(),
        ),
    );
    Ok(Some(Item::from_stack(&stack)?))
}
