//! Historical shaped recipes. Trim empty borders so small shapes fit either grid.
use super::Item;
pub(super) fn recipe(grid: &[Option<Item>], width: usize) -> Option<Item> {
    let used: Vec<_> = grid
        .iter()
        .enumerate()
        .filter_map(|(i, v)| v.as_ref().map(|s| (i, s)))
        .collect();
    if let [(_, item)] = used.as_slice()
        && item.id == 17
    {
        return Some(Item::new(5, 4, item.damage & 3));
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
    if let [(_, a), (_, b)] = used.as_slice()
        && matches!((a.id, b.id), (368, 377) | (377, 368))
    {
        return Some(Item::new(381, 1, 0));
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
        (3, [0, 280, 287, 280, 0, 287, 0, 280, 287] | [287, 280, 0, 287, 0, 280, 287, 280, 0]) => {
            (261, 1)
        }
        (3, [338, 338, 338]) => (339, 3),
        (1, [339, 339, 339]) => (340, 1),
        (3, [5, 5, 5, 340, 340, 340, 5, 5, 5]) => (47, 1),
        (3, [0, 340, 0, 264, 49, 264, 49, 49, 49]) => (116, 1),
        (1, [318, 280, 288]) => (262, 4),
        (1, [5, 5]) => (280, 4),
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
        (2, [332, 332, 332, 332]) => (80, 1),
        (2, [337, 337, 337, 337]) => (82, 1),
        (2, [287, 287, 287, 287]) => (35, 1),
        (2, [336, 336, 336, 336]) => (45, 1),
        (3, [5, 5, 5, 5, 0, 5, 5, 5, 5]) => (54, 1),
        (3, [4, 4, 4, 4, 0, 4, 4, 4, 4]) => (61, 1),
        (2, [5, 5, 5, 5, 5, 5]) => (324, 1),
        (2, [265, 265, 265, 265, 265, 265]) => (330, 1),
        (3, [35, 35, 35, 5, 5, 5]) => (355, 1),
        (3, [296, 296, 296]) => (297, 1),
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
