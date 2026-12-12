//! Legacy window-zero interactions. The client sends its predicted return stack.
use super::{Item, PlayerState, recipe::recipe};
pub struct Click {
    pub window: u8,
    pub slot: i16,
    pub right: u8,
    pub seq: i16,
    pub shift: bool,
    pub predicted: Option<Item>,
}

impl Item {
    pub fn new(id: i16, count: i8, damage: i16) -> Self {
        Self {
            id,
            count,
            damage,
            tag: None,
        }
    }
    pub(crate) fn compatible(&self, other: &Self) -> bool {
        self.id == other.id && self.damage == other.damage && self.tags_equal(other)
    }
    fn limit(&self) -> i8 {
        match self.id {
            256..=259
            | 261
            | 267..=279
            | 282..=286
            | 290..=294
            | 298..=317
            | 323..=330
            | 333
            | 335
            | 342
            | 343
            | 346
            | 354
            | 355
            | 359
            | 373
            | 2256..=2266 => 1,
            332 | 344 | 368 => 16,
            _ => 64,
        }
    }
}

// Move up to limit units. A partially transferred stack stays in its source slot.
pub(super) fn transfer(source: &mut Option<Item>, dest: &mut Option<Item>, limit: i8) -> bool {
    let Some(item) = source.as_mut() else {
        return false;
    };
    if dest.as_ref().is_some_and(|d| !item.compatible(d)) {
        return false;
    }
    let capacity = item
        .limit()
        .saturating_sub(dest.as_ref().map_or(0, |d| d.count));
    let count = capacity.min(item.count).min(limit);
    if count <= 0 {
        return false;
    }
    if let Some(target) = dest {
        target.count += count;
    } else {
        let mut copy = item.clone();
        copy.count = count;
        *dest = Some(copy);
    }
    item.count -= count;
    if item.count == 0 {
        *source = None;
    }
    true
}

pub(super) fn click_slot(slot: &mut Option<Item>, cursor: &mut Option<Item>, right: bool) -> bool {
    if cursor.is_none() {
        // A Creative-created stack can be larger than the Survival stack limit.
        if let Some(s) = slot.as_mut() {
            let n = if right {
                s.count / 2 + s.count % 2
            } else {
                s.count
            };
            let mut item = s.clone();
            item.count = n;
            *cursor = Some(item);
            s.count -= n;
            if s.count == 0 {
                *slot = None;
            }
        }
    } else if slot
        .as_ref()
        .zip(cursor.as_ref())
        .is_some_and(|(a, b)| !a.compatible(b))
    {
        std::mem::swap(slot, cursor);
    } else {
        transfer(cursor, slot, if right { 1 } else { 64 });
    }
    true
}
pub(super) fn into_slots(source: &mut Option<Item>, slots: &mut [Option<Item>], reversed: bool) {
    for occupied in [true, false] {
        for i in 0..slots.len() {
            if source.is_none() {
                return;
            }
            let n = if reversed { slots.len() - 1 - i } else { i };
            if slots[n].is_some() == occupied {
                transfer(source, &mut slots[n], 64);
            }
        }
    }
}

fn craft(
    grid: &mut [Option<Item>],
    width: usize,
    bag: &mut [Option<Item>],
    cursor: &mut Option<Item>,
    shift: bool,
) {
    let Some(result) = recipe(grid, width) else {
        return;
    };
    loop {
        let mut stack = Some(result.clone());
        if shift {
            let mut next = bag.to_vec();
            into_slots(&mut stack, &mut next, true);
            if stack.is_some() {
                return;
            }
            bag.clone_from_slice(&next);
        } else {
            let mut next = cursor.clone();
            transfer(&mut stack, &mut next, 64);
            if stack.is_some() {
                return;
            }
            *cursor = next;
        }
        for slot in grid.iter_mut() {
            if let Some(v) = slot {
                v.count -= 1;
                if v.count == 0 {
                    // Milk buckets go back to the first free hotbar cells,
                    // then the main inventory. Retain overflow in the grid.
                    *slot = if v.id == 335 {
                        let mut bucket = Some(Item::new(325, 1, 0));
                        let (main, hotbar) = bag.split_at_mut(27);
                        into_slots(&mut bucket, hotbar, false);
                        into_slots(&mut bucket, main, false);
                        bucket
                    } else {
                        None
                    };
                }
            }
        }
        if !shift || recipe(grid, width) != Some(result.clone()) {
            break;
        }
    }
}
impl PlayerState {
    pub fn update_result(&mut self) {
        self.slots[0] = recipe(&self.slots[1..5], 2);
    }
    pub fn click(&mut self, c: &Click) -> bool {
        if c.window != 0 || !(0..45).contains(&c.slot) || c.right > 1 {
            return false;
        }
        let n = c.slot as usize;
        let before = self.slots[n].clone();
        if !same(&before, &c.predicted) {
            return false;
        }
        if n == 0 {
            let (crafting, bag) = self.slots.split_at_mut(9);
            craft(&mut crafting[1..5], 2, bag, &mut self.cursor, c.shift);
            self.update_result();
        } else if c.shift {
            let mut stack = self.slots[n].take();
            let target = match n {
                9..=35 => 36..45,
                36..=44 => 9..36,
                _ => 9..45,
            };
            into_slots(&mut stack, &mut self.slots[target], false);
            self.slots[n] = stack;
            self.update_result();
        } else {
            if (5..9).contains(&n)
                && let Some(item) = &self.cursor
            {
                if super::armor::slot(item.id) != Some(n) {
                    return false;
                }
                if self.slots[n].is_none() {
                    transfer(&mut self.cursor, &mut self.slots[n], 1);
                } else if item.count == 1 && !self.slots[n].as_ref().unwrap().compatible(item) {
                    std::mem::swap(&mut self.cursor, &mut self.slots[n]);
                }
                return true;
            }
            click_slot(&mut self.slots[n], &mut self.cursor, c.right == 1);
            self.update_result();
        }
        true
    }
}

fn same(a: &Option<Item>, b: &Option<Item>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a.matches(b),
        (None, None) => true,
        _ => false,
    }
}
impl PlayerState {
    pub fn container_click(
        &mut self,
        chest: &mut [Option<Item>],
        c: &Click,
        container: &crate::world::Container,
    ) -> bool {
        let n = usize::try_from(c.slot).unwrap_or(usize::MAX);
        if n >= chest.len() + 36 || c.right > 1 {
            return false;
        }
        let furnace = matches!(container, crate::world::Container::Furnace(_));
        let enchanting = matches!(container, crate::world::Container::Enchant(_));
        let brewing = matches!(container, crate::world::Container::Brewing(_));
        let on_chest = n < chest.len();
        let slot = if on_chest {
            &mut chest[n]
        } else {
            &mut self.slots[9 + n - chest.len()]
        };
        if enchanting && c.shift && !on_chest {
            return c.predicted.is_none();
        }
        if !same(slot, &c.predicted) {
            return false;
        }
        if !c.shift {
            if enchanting
                && on_chest
                && let Some(item) = &self.cursor
            {
                if slot.is_none() {
                    return transfer(&mut self.cursor, slot, 1);
                }
                if item.count != 1 || slot.as_ref().is_some_and(|other| other.compatible(item)) {
                    return true;
                }
            }
            if brewing
                && on_chest
                && let Some(item) = &self.cursor
            {
                if n == 3 && !super::brewing::ingredient(item.id)
                    || n < 3 && !matches!(item.id, 373 | 374)
                {
                    return true;
                }
                if n < 3 {
                    if slot.is_none() {
                        return transfer(&mut self.cursor, slot, 1);
                    }
                    if item.count != 1 || slot.as_ref().is_some_and(|s| s.compatible(item)) {
                        return true;
                    }
                }
            }
            if furnace && n == 2 && self.cursor.is_some() {
                return slot
                    .as_ref()
                    .zip(self.cursor.as_ref())
                    .is_some_and(|(a, b)| a.compatible(b))
                    && transfer(slot, &mut self.cursor, 64);
            }
            return click_slot(slot, &mut self.cursor, c.right == 1);
        }
        let mut stack = slot.take();
        if on_chest {
            into_slots(&mut stack, &mut self.slots[9..], true);
            chest[n] = stack;
        } else {
            if brewing
                && stack
                    .as_ref()
                    .is_some_and(|s| super::brewing::ingredient(s.id))
            {
                transfer(&mut stack, &mut chest[3], 64);
            } else if brewing && stack.as_ref().is_some_and(|s| matches!(s.id, 373 | 374)) {
                for bottle in chest[..3].iter_mut().filter(|s| s.is_none()) {
                    if transfer(&mut stack, bottle, 1) {
                        break;
                    }
                }
            } else if brewing {
                let target = if n - chest.len() < 27 { 36..45 } else { 9..36 };
                into_slots(&mut stack, &mut self.slots[target], false);
            } else if furnace {
                if let Some(item) = &stack {
                    if crate::world::smelt(item.id).is_some() {
                        transfer(&mut stack, &mut chest[0], 64);
                    } else if crate::world::fuel(item.id) > 0 {
                        transfer(&mut stack, &mut chest[1], 64);
                    } else {
                        let target = if n - chest.len() < 27 { 36..45 } else { 9..36 };
                        into_slots(&mut stack, &mut self.slots[target], false);
                    }
                }
            } else {
                into_slots(&mut stack, chest, false);
            }
            self.slots[9 + n - chest.len()] = stack;
        }
        true
    }
}

impl PlayerState {
    pub fn collect(&mut self, item: &Item) -> i8 {
        let mut stack = Some(item.clone());
        for occupied in [true, false] {
            for slot in (36..45).chain(9..36) {
                if self.slots[slot].is_some() == occupied {
                    transfer(&mut stack, &mut self.slots[slot], 64);
                }
                if stack.is_none() {
                    return item.count;
                }
            }
        }
        item.count - stack.unwrap().count
    }
}

impl PlayerState {
    pub fn bench_contents(&self) -> Vec<Option<Item>> {
        let mut slots = vec![recipe(&self.bench, 3)];
        slots.extend_from_slice(&self.bench);
        slots.extend_from_slice(&self.slots[9..]);
        slots
    }
    pub fn bench_click(&mut self, c: &Click) -> bool {
        if !(0..46).contains(&c.slot) || c.right > 1 {
            return false;
        }
        let n = c.slot as usize;
        if n == 0 {
            if !same(&recipe(&self.bench, 3), &c.predicted) {
                return false;
            }
            craft(
                &mut self.bench,
                3,
                &mut self.slots[9..],
                &mut self.cursor,
                c.shift,
            );
            return true;
        }
        let on_grid = n <= 9;
        let slot = if on_grid {
            &mut self.bench[n - 1]
        } else {
            &mut self.slots[n - 1]
        };
        if !same(slot, &c.predicted) {
            return false;
        }
        if !c.shift {
            return click_slot(slot, &mut self.cursor, c.right == 1);
        }
        let mut stack = slot.take();
        if on_grid {
            into_slots(&mut stack, &mut self.slots[9..], false);
            self.bench[n - 1] = stack;
        } else {
            let target = if n <= 36 { 36..45 } else { 9..36 };
            into_slots(&mut stack, &mut self.slots[target], false);
            self.slots[n - 1] = stack;
        }
        true
    }
}
