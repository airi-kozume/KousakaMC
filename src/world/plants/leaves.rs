//! The check-decay bit belongs to the saved canopy. Removing a log marks
//! a wider cube than removing a single leaf, including diagonals.
use super::super::{BlockPos, Chunk, Coord, World};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

impl World {
    pub(in crate::world) fn mark_leaves(
        &self,
        staged: &mut BTreeMap<Coord, Chunk>,
        removed: &[(BlockPos, u8)],
    ) {
        for &(center, radius) in removed {
            let r = i32::from(radius);
            for x in center.x.saturating_sub(r)..=center.x.saturating_add(r) {
                for z in center.z.saturating_sub(r)..=center.z.saturating_add(r) {
                    for y in center.y.saturating_sub(radius)..=center.y.saturating_add(radius) {
                        let p = BlockPos { x, y, z };
                        let key = p.column();
                        let Some(chunk) = staged.get(&key).or_else(|| self.columns.get(&key))
                        else {
                            continue;
                        };
                        let (id, m) = chunk.level.read(p);
                        if id == 18 && m & 8 == 0 {
                            staged
                                .entry(key)
                                .or_insert_with(|| self.columns[&key].clone())
                                .level
                                .set(p, 18, m | 8);
                        }
                    }
                }
            }
        }
    }

    pub(super) fn supported_leaf(&self, leaf: BlockPos) -> Option<bool> {
        let mut seen = BTreeSet::from([leaf]);
        let mut queue = VecDeque::from([(leaf, 0)]);
        while let Some((p, d)) = queue.pop_front() {
            for q in (0..6).filter_map(|f| p.adjacent(f)) {
                if !seen.insert(q) {
                    continue;
                }
                // Preserve the flag when the canopy crosses unloaded terrain.
                if !self.contains(q) {
                    return None;
                }
                match self.block(q).0 {
                    17 => return Some(true),
                    18 if d < 3 => queue.push_back((q, d + 1)),
                    _ => (),
                }
            }
        }
        Some(false)
    }
}
