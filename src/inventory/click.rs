//! Legacy window-zero interactions. The client sends its predicted return stack.
use super::{Inventory, Item};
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

fn recipe(grid: &[Option<Item>]) -> Option<Item> {
    let ids = grid
        .iter()
        .map(|v| v.as_ref().map_or(0, |s| s.id))
        .collect::<Vec<_>>();
    let used: Vec<_> = grid.iter().flatten().collect();
    match used.as_slice() {
        [log] if log.id == 17 => Some(Item::new(5, 4, log.damage & 3)),
        [_, _] if ids == [5, 0, 5, 0] || ids == [0, 5, 0, 5] => Some(Item::new(280, 4, 0)),
        [_, _] if ids == [263, 0, 280, 0] || ids == [0, 263, 0, 280] => Some(Item::new(50, 4, 0)),
        [_, _, _, _] if ids == [5; 4] => Some(Item::new(58, 1, 0)),
        [_, _, _, _] if ids == [12; 4] => Some(Item::new(24, 1, 0)),
        [_, _, _, _] if ids == [332; 4] => Some(Item::new(80, 1, 0)),
        [_, _, _, _] if ids == [337; 4] => Some(Item::new(82, 1, 0)),
        [_, _, _, _] if ids == [287; 4] => Some(Item::new(35, 1, 0)),
        [_, _, _, _] if ids == [336; 4] => Some(Item::new(45, 1, 0)),
        _ => None,
    }
}
impl Inventory {
    pub fn update_result(&mut self) {
        self.slots[0] = recipe(&self.slots[1..5]);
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
            let Some(result) = before else {
                return true;
            };
            loop {
                let mut stack = Some(result.clone());
                if c.shift {
                    // Simulate insertion so crafting cannot lose part of an output stack.
                    let mut slots = self.slots[9..].to_vec();
                    into_slots(&mut stack, &mut slots, true);
                    if stack.is_some() {
                        break;
                    }
                    self.slots[9..].clone_from_slice(&slots);
                } else {
                    let mut cursor = self.cursor.clone();
                    transfer(&mut stack, &mut cursor, 64);
                    if stack.is_some() {
                        break;
                    }
                    self.cursor = cursor;
                }
                for slot in self.slots[1..5].iter_mut() {
                    if let Some(s) = slot {
                        s.count -= 1;
                        if s.count <= 0 {
                            *slot = None;
                        }
                    }
                }
                self.update_result();
                if !c.shift || self.slots[0] != Some(result.clone()) {
                    break;
                }
            }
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
                let armor_slot = (item.id - 298).rem_euclid(4) as usize + 5;
                if !(298..=317).contains(&item.id) || armor_slot != n {
                    return false;
                }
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
impl Inventory {
    pub fn container_click(
        &mut self,
        chest: &mut [Option<Item>],
        c: &Click,
        furnace: bool,
    ) -> bool {
        let n = usize::try_from(c.slot).unwrap_or(usize::MAX);
        if n >= chest.len() + 36 || c.right > 1 {
            return false;
        }
        let on_chest = n < chest.len();
        let slot = if on_chest {
            &mut chest[n]
        } else {
            &mut self.slots[9 + n - chest.len()]
        };
        if !same(slot, &c.predicted) {
            return false;
        }
        if !c.shift {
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
            if furnace {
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

impl Inventory {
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
