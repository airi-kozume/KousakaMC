//! Historical shaped recipes. Trim empty borders so small shapes fit either grid.
use super::Item;
pub(super) fn recipe(grid: &[Option<Item>], width: usize) -> Option<Item> {
    let used: Vec<_> = grid
        .iter()
        .enumerate()
        .filter_map(|(i, v)| v.as_ref().map(|s| (i, s)))
        .collect();
    if (2..=4).contains(&used.len())
        && used.iter().all(|(_, i)| matches!(i.id, 35 | 351))
        && used.iter().any(|(_, i)| i.id == 351)
    {
        return dye(&used);
    }
    if let [(_, item)] = used.as_slice()
        && item.id == 17
    {
        return Some(Item::new(5, 4, item.damage & 3));
    }
    if let [(_, item)] = used.as_slice()
        && matches!(item.id, 37 | 38)
    {
        return Some(Item::new(351, 2, if item.id == 37 { 11 } else { 1 }));
    }
    if let [(_, item)] = used.as_slice()
        && item.id == 352
    {
        return Some(Item::new(351, 3, 15));
    }
    if let [(_, item)] = used.as_slice()
        && item.id == 369
    {
        return Some(Item::new(377, 2, 0));
    }
    if let [(_, a), (_, b)] = used.as_slice() {
        if a.id == b.id
            && a.count == 1
            && b.count == 1
            && let Some(limit) = repair_limit(a)
        {
            // Two diamond picks at damage 1000 produced damage 283. The
            // original grants a tenth of maximum durability, rounded down.
            let restored = limit + limit / 10;
            let damage = a
                .damage
                .saturating_add(b.damage)
                .saturating_sub(restored)
                .max(0);
            return Some(Item::new(a.id, 1, damage));
        }
        let pair = (a.id.min(b.id), a.id.max(b.id));
        match pair {
            (368, 377) => return Some(Item::new(381, 1, 0)),
            (341, 377) => return Some(Item::new(378, 1, 0)),
            (360, 371) => return Some(Item::new(382, 1, 0)),
            _ => {}
        }
    }
    if let [(_, a), (_, b), (_, c)] = used.as_slice() {
        let mut trio = [a.id, b.id, c.id];
        trio.sort_unstable();
        match trio {
            [39, 40, 281] => return Some(Item::new(282, 1, 0)),
            [39, 353, 375] => return Some(Item::new(376, 1, 0)),
            [263, 289, 377] => return Some(Item::new(385, 3, 0)),
            _ => {}
        }
    }
    // Only lapis lazuli can be packed into the blue storage block.
    for (compact, unit, damage) in [
        (41, 266, 0),
        (42, 265, 0),
        (57, 264, 0),
        (22, 351, 4),
        (266, 371, 0),
    ] {
        if used.len() == 1 && used[0].1.id == compact {
            return Some(Item::new(unit, 9, damage));
        }
        if used.len() == 9
            && used
                .iter()
                .all(|(_, item)| item.id == unit && item.damage == damage)
        {
            return Some(Item::new(compact, 1, 0));
        }
    }
    let xs = used.iter().map(|(i, _)| i % width);
    let x0 = xs.clone().min()?;
    let x1 = xs.max()?;
    let y0 = used.first()?.0 / width;
    let y1 = used.last()?.0 / width;
    let mut ids = Vec::new();
    for y in y0..=y1 {
        for x in x0..=x1 {
            ids.push(grid[y * width + x].as_ref().map_or(0, |i| i.id));
        }
    }
    let w = x1 - x0 + 1;
    if let Some(armor) = super::armor::recipe(w, &ids) {
        return Some(armor);
    }
    let (id, count) = match (w, ids.as_slice()) {
        (3, [371, 371, 371, 371, 260, 371, 371, 371, 371]) => (322, 1),
        (3, [5, 0, 5, 0, 5, 0]) => (281, 4),
        (1, [86]) => (361, 4),
        (1, [360]) => (362, 1),
        (3, [360, 360, 360, 360, 360, 360, 360, 360, 360]) => (103, 1),
        (3, [0, 280, 287, 280, 0, 287, 0, 280, 287] | [287, 280, 0, 287, 0, 280, 287, 280, 0]) => {
            (261, 1)
        }
        (3, [0, 0, 280, 0, 280, 287, 280, 0, 287] | [280, 0, 0, 287, 280, 0, 287, 0, 280]) => {
            (346, 1)
        }
        (3, [296, 351, 296]) if used[1].1.damage == 3 => (357, 8),
        (1, [338]) => (353, 1),
        (3, [339, 339, 339, 339, 345, 339, 339, 339, 339]) => (358, 1),
        (3, [280, 280, 280, 280, 35, 280, 280, 280, 280]) => (321, 1),
        (3, [335, 335, 335, 353, 344, 353, 296, 296, 296]) => (354, 1),
        (3, [338, 338, 338]) => (339, 3),
        (1, [339, 339, 339]) => (340, 1),
        (3, [5, 5, 5, 340, 340, 340, 5, 5, 5]) => (47, 1),
        (3, [0, 340, 0, 264, 49, 264, 49, 49, 49]) => (116, 1),
        (1, [318, 280, 288]) => (262, 4),
        (1, [5, 5]) => (280, 4),
        (3, [289, 12, 289, 12, 289, 12, 289, 12, 289]) => (46, 1),
        (3, [5, 5, 5, 4, 265, 4, 4, 331, 4]) => (33, 1),
        (3, [4, 4, 4, 4, 261, 4, 4, 331, 4]) => (23, 1),
        (3, [265, 0, 265, 265, 280, 265, 265, 0, 265]) => (66, 16),
        (3, [266, 0, 266, 266, 280, 266, 266, 331, 266]) => (27, 6),
        (3, [265, 0, 265, 265, 70, 265, 265, 331, 265]) => (28, 6),
        (3, [265, 0, 265, 265, 265, 265]) => (328, 1),
        (3, [5, 0, 5, 5, 5, 5]) => (333, 1),
        (1, [61, 328]) => (343, 1),
        (1, [54, 328]) => (342, 1),
        (1, [341, 33]) => (29, 1),
        (1, [331, 280]) => (76, 1),
        (3, [76, 331, 76, 1, 1, 1]) => (356, 1),
        (1, [263, 280]) => (50, 4),
        (1, [280, 4]) => (69, 1),
        (3, [0, 331, 0, 331, 89, 331, 0, 331, 0]) => (123, 1),
        (2, [265, 0, 0, 318] | [0, 265, 318, 0]) => (259, 1),
        (3, [265, 0, 265, 0, 265, 0]) => (325, 1),
        (3, [20, 0, 20, 0, 20, 0]) => (374, 3),
        (3, [0, 369, 0, 4, 4, 4]) => (379, 1),
        (2, [0, 265, 265, 0] | [265, 0, 0, 265]) => (359, 1),
        (2, [a, b, 0, 280, 0, 280] | [a, b, 280, 0, 280, 0]) if a == b => (tool(*a, 4)?, 1),
        (2, [5, 5, 5, 5]) => (58, 1),
        (2, [12, 12, 12, 12]) => (24, 1),
        (2, [24, 24, 24, 24]) => return Some(Item::new(24, 4, 2)),
        (1, [44, 44]) if used.iter().all(|(_, item)| item.damage == 1) => {
            return Some(Item::new(24, 1, 1));
        }
        (2, [332, 332, 332, 332]) => (80, 1),
        (2, [337, 337, 337, 337]) => (82, 1),
        (2, [287, 287, 287, 287]) => (35, 1),
        (2, [336, 336, 336, 336]) => (45, 1),
        (3, [5, 5, 5, 5, 331, 5, 5, 5, 5]) => (25, 1),
        (3, [5, 5, 5, 5, 264, 5, 5, 5, 5]) => (84, 1),
        (3, [5, 5, 5, 5, 0, 5, 5, 5, 5]) => (54, 1),
        (3, [4, 4, 4, 4, 0, 4, 4, 4, 4]) => (61, 1),
        (2, [5, 5, 5, 5, 5, 5]) => (324, 1),
        (2, [265, 265, 265, 265, 265, 265]) => (330, 1),
        (3, [35, 35, 35, 5, 5, 5]) => (355, 1),
        (3, [296, 296, 296]) => (297, 1),
        (3, [5, 5, 5, 5, 5, 5, 0, 280, 0]) => (323, 1),
        (3, [280, 280, 280, 280, 280, 280]) => (85, 2),
        (3, [280, 5, 280, 280, 5, 280]) => (107, 1),
        (3, [5, 5, 5, 5, 5, 5]) => (96, 2),
        (2, [1, 1]) => (70, 1),
        (2, [5, 5]) => (72, 1),
        (1, [1, 1]) => (77, 1),
        (3, [265, 265, 265, 265, 265, 265]) => (101, 16),
        (3, [265, 0, 265, 265, 0, 265, 265, 265, 265]) => (380, 1),
        (3, [0, 265, 0, 265, 331, 265, 0, 265, 0]) => (345, 1),
        (3, [0, 266, 0, 266, 331, 266, 0, 266, 0]) => (347, 1),
        (1, [86, 50]) => (91, 1),
        (2, [348, 348, 348, 348]) => (89, 1),
        (2, [1, 1, 1, 1]) => (98, 4),
        (3, [112, 112, 112, 112, 112, 112]) => (113, 6),
        (3, [a, b, c]) if a == b && b == c => {
            let variant = [1, 24, 5, 4, 45, 98].iter().position(|id| id == a)?;
            return Some(Item::new(44, 6, variant as i16));
        }
        (3, [a, 0, 0, b, c, 0, d, e, f] | [0, 0, a, 0, b, c, d, e, f])
            if [b, c, d, e, f].iter().all(|v| *v == a) =>
        {
            let stair = match a {
                5 => 53,
                4 => 67,
                45 => 108,
                98 => 109,
                112 => 114,
                _ => return None,
            };
            (stair, 4)
        }
        (3, [280, 0, 280, 280, 280, 280, 280, 0, 280]) => (65, 3),
        (3, [20, 20, 20, 20, 20, 20]) => (102, 16),
        (3, [a, b, c, 0, 280, 0, 0, 280, 0]) if a == b && b == c => (tool(*a, 0)?, 1),
        (1, [a, 280, 280]) => (tool(*a, 1)?, 1),
        (1, [a, b, 280]) if a == b => (tool(*a, 2)?, 1),
        (2, [a, b, c, 280, 0, 280] | [a, b, 280, c, 280, 0]) if a == b && b == c => {
            (tool(*a, 3)?, 1)
        }
        _ => return None,
    };
    Some(Item::new(id, count, 0))
}
fn tool(material: i16, kind: usize) -> Option<i16> {
    let ids = match material {
        5 => [270, 269, 268, 271, 290],
        4 => [274, 273, 272, 275, 291],
        265 => [257, 256, 267, 258, 292],
        264 => [278, 277, 276, 279, 293],
        266 => [285, 284, 283, 286, 294],
        _ => return None,
    };
    Some(ids[kind])
}

// The original accepts dyes on white wool only. Wool stores its colors in
// reverse dye order. Each occupied dye cell contributes one item to a mix.
fn dye(used: &[(usize, &Item)]) -> Option<Item> {
    if let [(_, a), (_, b)] = used {
        let (wool, color) = if a.id == 35 { (a, b) } else { (b, a) };
        if wool.id == 35 && wool.damage == 0 && color.id == 351 && (0..=15).contains(&color.damage)
        {
            return Some(Item::new(35, 1, 15 - color.damage));
        }
    }
    if used.iter().any(|(_, item)| item.id != 351) {
        return None;
    }
    let mut colors: Vec<_> = used.iter().map(|(_, item)| item.damage).collect();
    colors.sort_unstable();
    let result = match colors.as_slice() {
        [0, 15] => 8,
        [8, 15] | [0, 15, 15] => 7,
        [4, 15] => 12,
        [2, 4] => 6,
        [1, 4] => 5,
        [1, 15] => 9,
        [1, 11] => 14,
        [2, 15] => 10,
        [5, 9] | [1, 4, 9] | [1, 1, 4, 15] => 13,
        _ => return None,
    };
    Some(Item::new(351, used.len() as i8, result))
}

fn repair_limit(item: &Item) -> Option<i16> {
    match item.id {
        259 | 346 => Some(64),
        261 => Some(384),
        298..=317 => super::armor::properties(item.id).map(|(_, limit)| limit),
        _ => item.tool_wear_limit(),
    }
}
