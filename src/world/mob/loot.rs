//! Adult death drops and player-earned equipment in protocol 29.
use super::{Item, Mob};
use anyhow::Result;

pub(super) fn experience(mob: &Mob) -> Result<i16> {
    if mob.age < 0 {
        return Ok(0);
    }
    Ok(match mob.kind {
        90..=96 | 98 => 1 + (crate::world::random::seed()? % 3) as i16,
        50..=52 | 54 | 56..=60 => 5,
        55 | 62 => i16::from(mob.variant),
        61 => 10,
        _ => 0,
    })
}

pub(super) fn loot(
    mob: &Mob,
    player_kill: bool,
    burning: bool,
    looting: u8,
    rng: &mut crate::world::random::Draw,
) -> Result<Vec<Item>> {
    let mut rolls = [0u32; 4];
    for roll in &mut rolls {
        *roll = getrandom::u32().map_err(|_| anyhow::anyhow!("random source unavailable"))?;
    }
    let mut out = Vec::new();
    let mut add = |id, count, damage| {
        out.extend((0..count).map(|_| Item::new(id, 1, damage)));
    };
    if mob.age < 0 {
        return Ok(out);
    }
    let bonus = |i: usize| rolls[i + 2] % (1 + u32::from(looting));
    let count = rolls[0] % 3 + bonus(0);
    match mob.kind {
        50 => add(289, count, 0),
        51 => {
            add(262, count, 0);
            add(352, rolls[1] % 3 + bonus(1), 0);
        }
        52 | 59 => {
            add(287, count, 0);
            if player_kill && rolls[1].is_multiple_of(3) {
                add(375, 1, 0);
            }
        }
        54 => add(367, count, 0),
        55 if mob.variant == 1 => add(341, count, 0),
        56 => {
            add(370, rolls[1] % 2 + bonus(1), 0);
            add(289, count, 0);
        }
        57 => {
            add(367, rolls[0] % 2 + bonus(0), 0);
            add(371, rolls[1] % 2 + bonus(1), 0);
        }
        58 => add(368, rolls[0] % (2 + u32::from(looting)), 0),
        61 if player_kill => add(369, rolls[0] % (2 + u32::from(looting)), 0),
        62 if mob.variant > 1 => add(378, count.saturating_sub(1), 0),
        90 => add(if burning { 320 } else { 319 }, count, 0),
        91 if mob.variant & 16 == 0 => add(35, 1, i16::from(mob.variant & 15)),
        92 | 96 => {
            add(334, count, 0);
            add(
                if burning { 364 } else { 363 },
                1 + rolls[1] % 3 + bonus(1),
                0,
            );
        }
        93 => {
            add(288, count, 0);
            add(if burning { 366 } else { 365 }, 1, 0);
        }
        94 => add(351, 1 + count, 0),
        97 => add(332, rolls[0] % 16, 0),
        99 => {
            add(265, 3 + rolls[0] % 3, 0);
            add(38, rolls[1] % 3, 0);
        }
        _ => {}
    }
    if player_kill && let Some(item) = equipment(mob.kind, looting, rng)? {
        out.push(item);
    }
    Ok(out)
}

fn equipment(kind: u8, looting: u8, rng: &mut crate::world::random::Draw) -> Result<Option<Item>> {
    if !matches!(kind, 51 | 54 | 57) {
        return Ok(None);
    }
    // Relative odds are provisional. The original trials establish the item families
    // and distinguish enchanted pickups from plain ones via the recipient's slot.
    let roll = rng.next(200);
    if roll >= 5 + i32::from(looting) {
        return Ok(None);
    }
    let id = match kind {
        51 => 261,
        54 => [256, 265, 267, 306][rng.next(4) as usize],
        57 => [266, 283][rng.next(2) as usize],
        _ => unreachable!(),
    };
    let item = Item::new(id, 1, 0);
    if roll <= i32::from(looting) && id == 261 {
        return crate::world::enchanting::enchant_equipment(&item, 5, rng);
    }
    Ok(Some(item))
}
