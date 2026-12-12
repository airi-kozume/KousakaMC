//! Inventory slots and material properties of the four protocol-29 armor pieces.
use super::Item;

pub(crate) fn slot(id: i16) -> Option<usize> {
    match id {
        298..=317 => Some(5 + ((id - 298) % 4) as usize),
        86 => Some(5),
        _ => None,
    }
}

pub(crate) fn properties(id: i16) -> Option<(i16, i16)> {
    let (points, factor) = match id {
        298..=301 => ([1, 3, 2, 1], 5),
        302..=305 => ([2, 5, 4, 1], 15),
        306..=309 => ([2, 6, 5, 2], 15),
        310..=313 => ([3, 8, 6, 3], 33),
        314..=317 => ([2, 5, 3, 1], 7),
        _ => return None,
    };
    let piece = ((id - 298) % 4) as usize;
    Some((points[piece], [11, 16, 15, 13][piece] * factor))
}

pub(super) fn recipe(width: usize, ids: &[i16]) -> Option<Item> {
    if width != 3 {
        return None;
    }
    let material = *ids.iter().find(|&&id| id != 0)?;
    let head = match material {
        334 => 298,
        51 => 302,
        265 => 306,
        264 => 310,
        266 => 314,
        _ => return None,
    };
    if ids.iter().any(|&id| id != 0 && id != material) {
        return None;
    }
    let shape = ids
        .iter()
        .fold(0u16, |bits, &id| (bits << 1) | u16::from(id != 0));
    let part = match shape {
        0b111_101 => 0,
        0b101_111_111 => 1,
        0b111_101_101 => 2,
        0b101_101 => 3,
        _ => return None,
    };
    Some(Item::new(head + part, 1, 0))
}

pub(crate) fn absorb(slots: &mut [Option<Item>], incoming: i16, remainder: &mut i16) -> i16 {
    let mut total = 0;
    let wear = (incoming / 4).max(1);
    for slot in slots {
        let Some(item) = slot else { continue };
        let Some((points, max_wear)) = properties(item.id) else {
            continue;
        };
        total += points;
        item.damage = item.damage.saturating_add(wear);
        if item.damage > max_wear {
            *slot = None;
        }
    }
    reduce(incoming, total, remainder)
}

pub(crate) fn reduce(amount: i16, points: i16, remainder: &mut i16) -> i16 {
    let scaled = i32::from(amount) * i32::from(25 - points) + i32::from(*remainder);
    *remainder = (scaled % 25) as i16;
    (scaled / 25) as i16
}

pub(crate) fn ward(slots: &[Option<Item>], special: &[i16]) -> anyhow::Result<i16> {
    let points = |level: i16| {
        if level == 0 {
            0
        } else {
            (6 + level.min(4).pow(2)) / 2
        }
    };
    let mut total = 0;
    for item in slots.iter().flatten() {
        let ids = [0, 1, 2, 3, 4];
        for (id, level) in ids.into_iter().zip(item.enchantment_levels(ids)) {
            if id == 0 || special.contains(&id) {
                total += points(level) * if id == 2 { 2 } else { 1 };
            }
        }
    }
    if total == 0 {
        return Ok(0);
    }
    total = total.min(25);
    let roll = getrandom::u32().map_err(|_| anyhow::anyhow!("armor randomness unavailable"))?;
    Ok(((total + 1) / 2 + (roll % (1 + total / 2) as u32) as i16).min(20))
}
