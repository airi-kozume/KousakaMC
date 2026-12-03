//! Protocol-era obsidian frames. Only the ten edges support the six portal cells.
use super::{BlockPos, World, interaction::Change};
use anyhow::Result;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq, PartialOrd, Ord)]
pub(super) struct Frame {
    /// Lower interior block with the smaller coordinate along the frame.
    pub(super) base: BlockPos,
    pub(super) along_z: bool,
}
impl Frame {
    pub(super) fn cell(self, across: i32, up: i32) -> BlockPos {
        BlockPos {
            x: self.base.x + if self.along_z { 0 } else { across },
            y: (i32::from(self.base.y) + up) as u8,
            z: self.base.z + if self.along_z { across } else { 0 },
        }
    }
    pub(super) fn interior(self) -> impl Iterator<Item = BlockPos> {
        (0..3).flat_map(move |y| (0..2).map(move |u| self.cell(u, y)))
    }
    fn edges(self) -> impl Iterator<Item = BlockPos> {
        (0..2)
            .flat_map(move |u| [-1, 3].map(|y| self.cell(u, y)))
            .chain((0..3).flat_map(move |y| [-1, 2].map(|u| self.cell(u, y))))
    }
    fn candidates(p: BlockPos) -> impl Iterator<Item = Self> {
        [false, true].into_iter().flat_map(move |along_z| {
            (0..=1).flat_map(move |u| {
                (0..=2).filter_map(move |dy| {
                    let by = p.y.checked_sub(dy)?;
                    (1..=252).contains(&by).then_some(Self {
                        base: BlockPos {
                            x: p.x - if along_z { 0 } else { u },
                            y: by,
                            z: p.z - if along_z { u } else { 0 },
                        },
                        along_z,
                    })
                })
            })
        })
    }
    fn valid(self, block: impl Fn(BlockPos) -> u16, active: bool) -> bool {
        self.edges().all(|p| block(p) == 49)
            && self.interior().all(|p| {
                let id = block(p);
                if active {
                    id == 90
                } else {
                    matches!(id, 0 | 51)
                }
            })
    }
}
impl World {
    fn load_frame_area(&mut self, p: BlockPos) -> Result<()> {
        for dx in [-3, 3] {
            for dz in [-3, 3] {
                self.load(((p.x + dx).div_euclid(16), (p.z + dz).div_euclid(16)))?;
            }
        }
        Ok(())
    }
    pub(super) fn ignite_frame(&mut self, p: BlockPos) -> Result<Option<Frame>> {
        if self.dimension == super::Dimension::End {
            return Ok(None);
        }
        self.load_frame_area(p)?;
        Ok(Frame::candidates(p)
            .filter(|f| f.base.y == p.y)
            .find(|f| f.valid(|q| self.block(q).0, false)))
    }
    pub(super) fn portal_collapses(&mut self, changes: &[Change]) -> Result<Vec<Change>> {
        let damaged: Vec<_> = changes
            .iter()
            .filter(|c| {
                let old = self.block(c.pos).0;
                matches!(old, 49 | 90) && old != u16::from(c.id)
            })
            .map(|c| c.pos)
            .collect();
        if damaged.is_empty() {
            return Ok(Vec::new());
        }
        let planned: BTreeMap<_, _> = changes.iter().map(|c| (c.pos, u16::from(c.id))).collect();
        let mut frames = BTreeSet::new();
        for p in damaged {
            self.load_frame_area(p)?;
            for n in (0..6).filter_map(|f| p.adjacent(f)).chain([p]) {
                if self.block(n).0 == 90 {
                    frames.extend(
                        Frame::candidates(n).filter(|f| f.valid(|q| self.block(q).0, true)),
                    );
                }
            }
        }
        let read = |q| planned.get(&q).copied().unwrap_or_else(|| self.block(q).0);
        let mut lost = BTreeSet::new();
        for f in frames {
            if !f.valid(read, true) {
                lost.extend(f.interior().filter(|&q| read(q) == 90));
            }
        }
        Ok(lost.into_iter().map(|p| Change::new(p, 0, 0)).collect())
    }
}
