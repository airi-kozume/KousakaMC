//! A subset of historical block hardness, harvesting and tool speeds.
use crate::inventory::Item;

// None denotes an unimplemented or indestructible block.
pub fn break_ticks(id: u16, tool: i16) -> Option<u32> {
    let hardness: f64 = match id {
        2 => 0.6,
        3 | 12 | 88 | 92 => 0.5,
        13 | 60 | 82 | 110 => 0.6,
        1 | 47 | 98 | 109 => 1.5,
        4 | 5 | 17 | 43 | 44 | 53 | 67 | 85 | 107 | 108 | 112 | 113 | 114 => 2.,
        14..=16 | 21 | 22 | 41 | 42 | 56 | 57 | 64 | 73 | 74 | 121 => 3.,
        49 => 50.,
        52 | 116 => 5.,
        48 => 2.,
        23 | 61 | 62 => 3.5,
        24 | 35 | 100 | 99 => 0.8,
        20 | 89 | 102 | 123 | 124 => 0.3,
        18 | 26 | 79 => 0.2,
        117 => 0.5,
        54 | 58 => 2.5,
        69 | 77 | 70 | 72 => 0.5,
        6 | 31 | 32 | 37..=40 | 50 | 55 | 59 | 75 | 76 | 115 => 0.,
        _ => return None,
    };
    let pick = matches!(tool, 270 | 274 | 257 | 278 | 285);
    let axe = matches!(tool, 271 | 275 | 258 | 279 | 286);
    let shovel = matches!(tool, 269 | 273 | 256 | 277 | 284);
    let rock = matches!(id,1|4|14..=16|21..=24|41..=44|48|49|52|56|57|61|62|67|70|73|74|98|108|109|112..=114|116|117|121);
    let effective = rock && pick
        || axe && matches!(id, 5 | 17 | 47 | 53 | 54 | 58 | 64 | 85 | 107)
        || shovel && matches!(id, 2 | 3 | 12 | 13 | 60 | 82 | 88 | 110);
    let speed = if id == 18 && tool == 359 {
        15.
    } else if id == 18 && matches!(tool, 267 | 268 | 272 | 276 | 283) {
        1.5
    } else if effective {
        match tool {
            269..=271 => 2.,
            273..=275 => 4.,
            256..=258 => 6.,
            277..=279 => 8.,
            _ => 12.,
        }
    } else {
        1.
    };
    Some((hardness * if can_harvest(id, tool) { 30. } else { 100. } / speed).ceil() as u32)
}
fn can_harvest(id: u16, tool: i16) -> bool {
    let tier = match tool {
        270 | 285 => 1,
        274 => 2,
        257 => 3,
        278 => 4,
        _ => 0,
    };
    match id {
        49 => tier == 4,
        14 | 41 | 56 | 57 | 73 | 74 => tier >= 3,
        15 | 21 | 22 | 42 => tier >= 2,
        1
        | 4
        | 16
        | 23
        | 24
        | 43
        | 44
        | 48
        | 52
        | 61
        | 62
        | 67
        | 70
        | 98
        | 108
        | 109
        | 112..=114
        | 116
        | 117
        | 121 => tier >= 1,
        _ => true,
    }
}
pub(super) fn harvest(id: u16, meta: u8, tool: i16) -> anyhow::Result<Option<Item>> {
    if !can_harvest(id, tool) {
        return Ok(None);
    }
    if id == 115 {
        let n = if meta >= 3 {
            2 + super::plants::draws()?.next(3) as i8
        } else {
            1
        };
        return Ok(Some(Item::new(372, n, 0)));
    }
    if matches!(id, 21 | 73 | 74) {
        let roll =
            getrandom::u32().map_err(|_| anyhow::anyhow!("ore loot randomness unavailable"))?;
        return Ok(Some(if id == 21 {
            Item::new(351, 4 + (roll % 5) as i8, 4)
        } else {
            Item::new(331, 4 + (roll % 2) as i8, 0)
        }));
    }
    let (item, damage) = match id {
        49 | 116 => (id, 0),
        117 => (379, 0),
        59 => (if meta == 7 { 296 } else { 295 }, 0),
        18 if tool == 359 => (18, meta & 3),
        18 | 31 => {
            let roll = getrandom::u32()
                .map_err(|_| anyhow::anyhow!("plant loot randomness unavailable"))?;
            if id == 31 && roll.is_multiple_of(8) {
                (295, 0)
            } else if id == 18 && roll.is_multiple_of(if meta & 3 == 3 { 40 } else { 20 }) {
                (6, meta & 3)
            } else if id == 18 && meta & 3 == 0 && (roll >> 12).is_multiple_of(200) {
                (260, 0)
            } else {
                return Ok(None);
            }
        }
        48 => (48, 0),
        2 | 60 | 110 => (3, 0),
        1 => (4, 0),
        62 => (61, 0),
        16 => (263, 0),
        56 => (264, 0),
        64 => (324, 0),
        71 => (330, 0),
        26 => (355, 0),
        63 | 68 => (323, 0),
        55 => (331, 0),
        50 | 54 | 58 | 61 | 69 | 70 | 72 | 77 => (id, 0),
        75 | 76 => (76, 0),
        6 => (6, meta & 3),
        5 | 35 | 44 | 98 => (id, meta),
        17 => (17, meta & 3),
        20 | 30 | 32 | 51 | 79 | 89 | 102 | 92 => return Ok(None),
        3
        | 4
        | 12..=15
        | 24
        | 37..=42
        | 53
        | 67
        | 85
        | 88
        | 107..=109
        | 112..=114
        | 121
        | 123
        | 124 => (if id == 124 { 123 } else { id }, 0),
        _ => return Ok(None),
    };
    Ok(Some(Item::new(item as i16, 1, damage.into())))
}

pub(super) fn wear_hoe(slot: &mut Option<Item>) -> bool {
    wear(slot, 2, 1)
}
pub(super) fn wear_tool(slot: &mut Option<Item>, block: u16) -> bool {
    if slot.as_ref().is_some_and(|i| {
        matches!(i.id, 290..=294) || (i.id == 359 && !matches!(block, 18 | 30 | 31 | 35 | 106))
    }) {
        return false;
    }

    wear(slot, 2, 1)
}
pub fn wear_in_combat(slot: &mut Option<Item>) -> bool {
    if slot
        .as_ref()
        .is_some_and(|i| matches!(i.id, 290..=294 | 359))
    {
        return false;
    }
    wear(slot, 1, 2)
}
fn wear(slot: &mut Option<Item>, sword: i16, other: i16) -> bool {
    let Some(item) = slot else {
        return false;
    };
    let max = match item.id {
        268..=271 | 290 => 59,
        272..=275 | 291 => 131,
        256..=258 | 267 | 292 => 250,
        276..=279 | 293 => 1561,
        283..=286 | 294 => 32,
        359 => 238,
        _ => return false,
    };
    item.damage = item
        .damage
        .saturating_add(if matches!(item.id, 267 | 268 | 272 | 276 | 283) {
            sword
        } else {
            other
        });
    if item.damage > max {
        *slot = None;
    }
    true
}
