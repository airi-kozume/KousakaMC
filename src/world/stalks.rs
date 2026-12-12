//! Support for sugar cane, cactus and water lilies. Stalk age uses a native nibble.
use super::{
    BlockPos, World,
    ground::motion::extent,
    interaction::{Change, Effects},
};
use crate::inventory::Item;
use std::collections::BTreeSet;

fn sides(pos: BlockPos) -> impl Iterator<Item = BlockPos> {
    (2..6).filter_map(move |face| pos.adjacent(face))
}

fn produce(id: u16) -> Item {
    Item::new(if id == 83 { 338 } else { id as i16 }, 1, 0)
}

impl World {
    pub(crate) fn lily_source(
        &mut self,
        pose: &crate::play::Pose,
    ) -> anyhow::Result<Option<BlockPos>> {
        Ok(self
            .item_ray(pose, true)?
            .map(|(p, _)| p)
            .filter(|&p| matches!(self.block(p), (8 | 9, 0))))
    }

    pub(super) fn stalk_supported(&self, pos: BlockPos, id: u16, changes: &[Change]) -> bool {
        let Some(below) = pos.adjacent(0) else {
            return false;
        };
        if id == 111 {
            return matches!(self.planned(changes, below), (8 | 9, 0));
        }
        let soil = self.planned(changes, below).0;
        if id == 81 {
            return matches!(soil, 12 | 81)
                && sides(pos).all(|p| {
                    let (neighbor, meta) = self.planned(changes, p);
                    extent(neighbor, meta).is_none()
                });
        }
        soil == 83
            || matches!(soil, 2 | 3 | 12)
                && sides(below).any(|p| matches!(self.planned(changes, p).0, 8 | 9))
    }

    // A change below or directly beside the plant triggers a support check.
    // Water diagonal to the base is checked on its next tick or neighbor change.
    pub(super) fn detached_stalks(
        &self,
        changes: &[Change],
        effects: &mut Effects<'_>,
    ) -> Vec<Change> {
        let mut broken = BTreeSet::new();
        for c in changes {
            let old = self.block(c.pos);
            let changed = u16::from(c.id) != old.0;
            let water = matches!(old.0, 8 | 9) && matches!(c.id, 8 | 9);
            if !(changed || water && old.1 != c.meta) {
                continue;
            }
            for p in (0..6).filter_map(|face| c.pos.adjacent(face)) {
                let id = self.block(p).0;
                // Settling without a level change leaves a pad undisturbed.
                match id {
                    111 if !water || old.1 != c.meta => {}
                    81 | 83 if changed && sides(p).all(|q| self.contains(q)) => {}
                    _ => continue,
                }
                if self.planned(changes, p).0 != id || self.stalk_supported(p, id, changes) {
                    continue;
                }
                let mut next = Some(p);
                while let Some(q) = next
                    && self.planned(changes, q).0 == id
                    && broken.insert(q)
                {
                    effects.drops.push((q, produce(id)));
                    next = q.adjacent(1);
                }
            }
        }
        broken.into_iter().map(|p| Change::new(p, 0, 0)).collect()
    }

    pub(super) fn tick_stalk(
        &self,
        pos: BlockPos,
        id: u16,
        age: u8,
        changes: &mut Vec<Change>,
        effects: &mut Effects<'_>,
    ) {
        if !sides(pos).all(|p| self.contains(p)) {
            return;
        }
        if !self.stalk_supported(pos, id, changes) {
            effects.drops.push((pos, produce(id)));
            changes.push(Change::new(pos, 0, 0));
            return;
        }
        let Some(top) = pos.adjacent(1) else { return };
        if self.planned(changes, top).0 != 0 {
            return;
        }
        let mut base = pos;
        let mut height = 1;
        while let Some(below) = base.adjacent(0)
            && self.planned(changes, below).0 == id
        {
            height += 1;
            if height >= 3 {
                return;
            }
            base = below;
        }
        if age == 15 {
            if self.stalk_supported(top, id, changes) {
                changes.push(Change::new(top, id as u8, 0));
            } else {
                effects.drops.push((top, produce(id)));
                changes.push(Change::new(top, 0, 0));
            }
        }
        changes.push(Change::new(pos, id as u8, (age + 1) & 15));
    }
}
