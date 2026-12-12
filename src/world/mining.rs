//! A subset of historical block hardness, harvesting and tool speeds.
use crate::inventory::Item;

// None denotes an unimplemented or indestructible block.
pub fn break_ticks(id: u16, held: Option<&Item>) -> Option<u32> {
    mining_ticks(id, held, 1)
}
pub fn mining_ticks(id: u16, held: Option<&Item>, penalty: u32) -> Option<u32> {
    let tool = held.map_or(0, |i| i.id);
    let hardness: f64 = match id {
        63 | 68 | 86 | 91 | 103 => 1.,
        2 => 0.6,
        3 | 12 | 88 | 92 => 0.5,
        13 | 19 | 60 | 82 | 110 => 0.6,
        1 | 47 | 98 | 109 => 1.5,
        4 | 5 | 17 | 43..=45 | 53 | 67 | 85 | 96 | 107 | 108 | 112 | 113 | 114 => 2.,
        14..=16 | 21 | 22 | 41 | 42 | 56 | 57 | 64 | 73 | 74 | 118 | 121 => 3.,
        49 => 50.,
        52 | 71 | 101 | 116 => 5.,
        48 | 84 => 2.,
        23 | 61 | 62 => 3.5,
        24 | 25 | 35 => 0.8,
        20 | 89 | 102 | 123 | 124 => 0.3,
        78 => 0.1,
        18 | 26 | 80 | 99 | 100 | 106 => 0.2,
        79 => 0.5,
        97 => 0.75,
        65 | 81 | 87 => 0.4,
        30 => 4.,
        27 | 28 | 66 => 0.7,
        117 => 0.5,
        54 | 58 => 2.5,
        29 | 33 | 34 | 69 | 77 | 70 | 72 => 0.5,
        6 | 31 | 32 | 37..=40 | 46 | 50 | 55 | 59 | 75 | 76 | 83 | 93 | 94 | 104 | 105 | 115 => 0.,
        111 => 0.,
        _ => return None,
    };
    if !can_harvest(id, tool) {
        return Some((hardness * 100.).ceil() as u32);
    }
    let pick = matches!(tool, 270 | 274 | 257 | 278 | 285);
    let axe = matches!(tool, 271 | 275 | 258 | 279 | 286);
    let shovel = matches!(tool, 269 | 273 | 256 | 277 | 284);
    let rock = matches!(id,1|4|14..=16|21..=24|41..=45|48|49|52|56|57|61|62|67|70|71|73|74|79|87|98|101|108|109|112..=114|116|117|118|121);
    let effective = (rock || matches!(id, 27 | 28 | 66)) && pick
        || axe
            && matches!(
                id,
                5 | 17
                    | 25
                    | 47
                    | 53
                    | 54
                    | 58
                    | 63
                    | 64
                    | 68
                    | 72
                    | 84
                    | 85
                    | 86
                    | 91
                    | 96
                    | 99
                    | 100
                    | 107
            )
        || shovel && matches!(id, 2 | 3 | 12 | 13 | 60 | 78 | 80 | 82 | 88 | 110);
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
    let efficiency = held.map_or(0, |i| i.enchantment(32));
    let bonus = if efficiency > 0 {
        f64::from(efficiency).powi(2) + 1.
    } else {
        0.
    };
    Some((hardness * 30. * f64::from(penalty) / (speed + bonus)).ceil() as u32)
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
        78 | 80 => matches!(tool, 269 | 273 | 256 | 277 | 284),
        30 => matches!(tool, 267 | 268 | 272 | 276 | 283 | 359),
        49 => tier == 4,
        14 | 41 | 56 | 57 | 73 | 74 => tier >= 3,
        15 | 21 | 22 | 42 => tier >= 2,
        1
        | 4
        | 16
        | 23
        | 24
        | 43..=45
        | 48
        | 52
        | 61
        | 62
        | 67
        | 70
        | 71
        | 87
        | 98
        | 101
        | 108
        | 109
        | 112..=114
        | 116
        | 117
        | 118
        | 121 => tier >= 1,
        _ => true,
    }
}
pub(super) fn harvest(id: u16, meta: u8, tool: i16) -> anyhow::Result<Option<Item>> {
    harvest_with(id, meta, tool, 0, false)
}
// A stone plate requires a pick for direct mining but drops intact
// when a support disappears or a piston breaks the plate.
pub(super) fn detached(id: u16, meta: u8) -> anyhow::Result<Option<Item>> {
    if id == 70 {
        return Ok(Some(Item::new(70, 1, 0)));
    }
    harvest(id, meta, 0)
}
pub(super) fn player_harvest(
    id: u16,
    meta: u8,
    held: Option<&Item>,
) -> anyhow::Result<Option<Item>> {
    let tool = held.map_or(0, |i| i.id);
    let fortune = held.map_or(0, |i| i.enchantment(35).min(3));
    let silk = held.is_some_and(|i| i.enchantment(33) > 0);
    harvest_with(id, meta, tool, fortune, silk)
}
fn harvest_with(
    id: u16,
    meta: u8,
    tool: i16,
    fortune: i16,
    silk: bool,
) -> anyhow::Result<Option<Item>> {
    if !can_harvest(id, tool) {
        return Ok(None);
    }
    if silk
        && matches!(
            id,
            1 | 2
                | 13
                | 16
                | 18
                | 20
                | 21
                | 47
                | 56
                | 73
                | 74
                | 80
                | 82
                | 89
                | 99
                | 100
                | 103
                | 110
        )
    {
        let block = if id == 74 { 73 } else { id };
        return Ok(Some(Item::new(
            block as i16,
            1,
            if id == 18 { i16::from(meta) } else { 0 },
        )));
    }
    if matches!(id, 78 | 80) {
        return Ok(Some(Item::new(332, if id == 78 { 1 } else { 4 }, 0)));
    }
    let fortune = i32::from(fortune);
    if matches!(id, 13 | 16 | 21 | 56 | 73 | 74 | 89) {
        let mut rng = super::plants::draws()?;
        let multiple = if fortune > 0 {
            (rng.next(fortune + 2) - 1).max(0) + 1
        } else {
            1
        };
        let (drop, count, damage) = match id {
            13 => (
                if rng.next(10 - 3 * fortune) == 0 {
                    318
                } else {
                    13
                },
                1,
                0,
            ),
            16 => (263, multiple, 0),
            21 => (351, (4 + rng.next(5)) * multiple, 4),
            56 => (264, multiple, 0),
            73 | 74 => (331, 4 + rng.next(2) + rng.next(fortune + 1), 0),
            _ => (348, (2 + rng.next(3) + rng.next(fortune + 1)).min(4), 0),
        };
        return Ok(Some(Item::new(drop, count as i8, damage)));
    }
    if matches!(id, 104 | 105) {
        let mut rng = super::plants::draws()?;
        let n = (0..3).filter(|_| rng.next(15) <= i32::from(meta)).count();
        let seed = if id == 104 { 361 } else { 362 };
        return Ok((n > 0).then(|| Item::new(seed, n as i8, 0)));
    }
    if matches!(id, 99 | 100) {
        let n = (super::plants::draws()?.next(10) - 7).max(0) as i8;
        return Ok((n > 0).then(|| Item::new(id as i16 - 60, n, 0)));
    }
    if id == 103 {
        let mut rng = super::plants::draws()?;
        let slices = (3 + rng.next(5) + rng.next(fortune + 1)).min(9);
        return Ok(Some(Item::new(360, slices as i8, 0)));
    }
    if id == 115 {
        let n = if meta >= 3 {
            2 + super::plants::draws()?.next(3) as i8
        } else {
            1
        };
        return Ok(Some(Item::new(372, n, 0)));
    }
    let (item, damage) = match id {
        47 => return Ok(Some(Item::new(340, 3, 0))),
        82 => return Ok(Some(Item::new(337, 4, 0))),
        49 | 116 => (id, 0),
        117 => (379, 0),
        118 => (380, 0),
        59 => (if meta == 7 { 296 } else { 295 }, 0),
        18 if tool == 359 => (18, meta & 3),
        31 if tool == 359 => (31, meta),
        32 if tool == 359 => (32, 0),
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
        106 if tool == 359 => (106, 0),
        83 => (338, 0),
        19 | 29 | 33 | 45 | 46 | 48 | 81 | 86 | 87 | 91 => (id, 0),
        2 | 60 | 110 => (3, 0),
        1 => (4, 0),
        62 => (61, 0),
        64 => (324, 0),
        71 => (330, 0),
        26 => (355, 0),
        63 | 68 => (323, 0),
        55 => (331, 0),
        23 | 25 | 50 | 54 | 58 | 61 | 65 | 69 | 70 | 72 | 77 | 84 => (id, 0),
        27 | 28 | 66 => (id, 0),
        75 | 76 => (76, 0),
        93 | 94 => (356, 0),
        6 => (6, meta & 3),
        5 | 24 | 35 | 98 => (id, meta),
        44 => (44, meta & 7),
        43 => return Ok(Some(Item::new(44, 2, i16::from(meta & 7)))),
        17 => (17, meta & 3),
        20 | 30 | 32 | 51 | 79 | 89 | 102 | 92 => return Ok(None),
        3
        | 4
        | 12..=15
        | 37..=42
        | 53
        | 67
        | 85
        | 88
        | 96
        | 101
        | 107..=109
        | 111..=114
        | 121
        | 123
        | 124 => (if id == 124 { 123 } else { id }, 0),
        _ => return Ok(None),
    };
    Ok(Some(Item::new(item as i16, 1, damage.into())))
}

pub(super) fn wear_farming_tool(slot: &mut Option<Item>) -> bool {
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
    let Some(max) = item.tool_wear_limit() else {
        return false;
    };
    let cost = if matches!(item.id, 267 | 268 | 272 | 276 | 283) {
        sword
    } else {
        other
    };
    let unbreaking = item.enchantment(34).min(3) as u32;
    let points = if unbreaking == 0 {
        cost
    } else {
        (0..cost)
            .filter(|_| getrandom::u32().unwrap_or(0).is_multiple_of(unbreaking + 1))
            .count() as i16
    };
    if points == 0 {
        return false;
    }
    item.damage = item.damage.saturating_add(points);
    if item.damage > max {
        *slot = None;
    }
    true
}

#[test]
fn ladder_break_time_matches_bare_hand_with_an_iron_axe() {
    assert_eq!(break_ticks(65, None), Some(12));
    assert_eq!(break_ticks(65, Some(&Item::new(258, 1, 0))), Some(12));
}
