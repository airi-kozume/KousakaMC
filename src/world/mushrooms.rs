//! Light-sensitive mushroom placement and atomic giant mushroom growth.
use super::{
    BlockPos, World,
    interaction::{Change, Effects, supports_door},
    random::Draw,
};
use crate::inventory::Item;

impl World {
    pub(super) fn mushroom_site(&self, pos: BlockPos) -> bool {
        let Some(ground) = pos.adjacent(0) else {
            return false;
        };
        let soil = self.block(ground).0;
        // Open grass failed even at midnight. Use full sky light here.
        soil == 110
            || (supports_door(soil)
                && self
                    .columns
                    .get(&pos.column())
                    .is_some_and(|c| c.level.brightness(pos, 6000) < 13))
    }

    pub(super) fn grow_mushroom(
        &self,
        root: BlockPos,
        kind: u16,
        rng: &mut Draw,
        changes: &mut Vec<Change>,
    ) -> bool {
        let Some(soil) = root.adjacent(0) else {
            return false;
        };
        if !matches!(self.block(soil).0, 2 | 3 | 110) {
            return false;
        }
        let height = 4 + rng.next(3) as u8;
        let Some(peak) = root.y.checked_add(height) else {
            return false;
        };
        let mut growth = vec![Change::new(soil, 3, 0)];
        growth.extend(giant_shape(root, kind, peak));
        if growth.iter().skip(1).any(|c| {
            c.pos != root && (!self.contains(c.pos) || !matches!(self.block(c.pos).0, 0 | 18))
        }) {
            return false;
        }
        changes.extend(growth);
        true
    }

    pub(super) fn tick_mushroom(
        &self,
        pos: BlockPos,
        kind: u16,
        rng: &mut Draw,
        changes: &mut Vec<Change>,
        effects: &mut Effects<'_>,
    ) {
        if !self.mushroom_site(pos) {
            changes.push(Change::new(pos, 0, 0));
            effects.drops.push((pos, Item::new(kind as i16, 1, 0)));
            return;
        }
        if rng.next(25) != 0 {
            return;
        }
        let mut nearby = 0;
        for x in pos.x - 4..=pos.x + 4 {
            for z in pos.z - 4..=pos.z + 4 {
                for y in pos.y.saturating_sub(1)..=pos.y.saturating_add(1) {
                    if self.planned(changes, BlockPos { x, y, z }).0 == kind {
                        nearby += 1;
                        if nearby >= 5 {
                            return;
                        }
                    }
                }
            }
        }
        let mut site = pos;
        for _ in 0..5 {
            let Some(y) = site.y.checked_add_signed((rng.next(2) - rng.next(2)) as i8) else {
                continue;
            };
            let next = BlockPos {
                x: site.x + rng.next(3) - 1,
                y,
                z: site.z + rng.next(3) - 1,
            };
            if self.planned(changes, next).0 == 0 && self.mushroom_site(next) {
                site = next
            }
        }
        if site != pos {
            changes.push(Change::new(site, kind as u8, 0));
        }
    }
}

/// Shared by planted mushrooms and mushroom island generation.
pub(super) fn giant_shape(root: BlockPos, kind: u16, peak: u8) -> Vec<Change> {
    let giant = kind as u8 + 60;
    let mut growth = Vec::new();
    for y in root.y..peak {
        growth.push(Change::new(BlockPos { y, ..root }, giant, 10));
    }
    // Brown caps are a single filled layer. Red caps have three
    // hollow skirts around the stem and a smaller filled top.
    let bottom = if kind == 39 { peak } else { peak - 3 };
    for y in bottom..=peak {
        let radius: i32 = if kind == 39 {
            3
        } else if y == peak {
            1
        } else {
            2
        };
        for x in -radius..=radius {
            for z in -radius..=radius {
                let outer = x.abs().max(z.abs());
                let inner = x.abs().min(z.abs());
                if radius > 1 && inner == radius || y < peak && outer < radius {
                    continue;
                }
                // Each edge has its own face metadata. At a clipped
                // corner both adjoining cells show the corner texture.
                let edge = |d: i32| {
                    if outer == radius && d.abs() >= radius - 1 {
                        d.signum()
                    } else {
                        0
                    }
                };
                let meta = (5 + edge(x) + 3 * edge(z)) as u8;
                let pos = BlockPos {
                    x: root.x + x,
                    y,
                    z: root.z + z,
                };
                growth.push(Change::new(pos, giant, meta));
            }
        }
    }
    growth
}
