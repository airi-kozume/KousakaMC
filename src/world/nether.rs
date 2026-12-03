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

impl Frame {
    fn arrival(self, look: [f32; 2]) -> crate::play::Pose {
        let p = self.base;
        crate::play::Pose {
            pos: [
                f64::from(p.x) + if self.along_z { 0.5 } else { 1. },
                f64::from(p.y) + 0.5,
                f64::from(p.z) + if self.along_z { 1. } else { 0.5 },
            ],
            look,
        }
    }
    fn offset(self, across: i32, up: i32, face: i32) -> BlockPos {
        let mut p = self.cell(across, up);
        if self.along_z {
            p.x += face;
        } else {
            p.z += face;
        }
        p
    }
}

impl World {
    pub(crate) fn touches_nether_portal(&self, [x, y, z]: [f64; 3]) -> bool {
        if !(-1.8..256.).contains(&y) {
            return false;
        }
        for a in (x - 0.29).floor() as i32..=(x + 0.29).floor() as i32 {
            for b in (z - 0.29).floor() as i32..=(z + 0.29).floor() as i32 {
                for height in (y.floor() as i32).max(0)..=((y + 1.79).floor() as i32).min(255) {
                    if self
                        .block(BlockPos {
                            x: a,
                            y: height as u8,
                            z: b,
                        })
                        .0
                        == 90
                    {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Search existing columns, including inactive regions, without generating the search area.
    fn linked_frame(&mut self, target: BlockPos) -> Result<Option<Frame>> {
        use fastanvil::Region;
        let min = (
            (target.x - 128).div_euclid(16),
            (target.z - 128).div_euclid(16),
        );
        let max = (
            (target.x + 128).div_euclid(16),
            (target.z + 128).div_euclid(16),
        );
        let mut disk = BTreeMap::new();
        let mut candidates = BTreeSet::new();
        for x in min.0..=max.0 {
            for z in min.1..=max.1 {
                let mut stored;
                let col = if let Some(resident) = self.columns.get(&(x, z)) {
                    &resident.level
                } else {
                    let path = self.region((x, z));
                    if !disk.contains_key(&path) {
                        let file = self.read_region(&path)?;
                        disk.insert(path.clone(), file.map(Region::from_stream).transpose()?);
                    }
                    let Some(reg) = disk.get_mut(&path).and_then(Option::as_mut) else {
                        continue;
                    };
                    let Some(data) =
                        reg.read_chunk(x.rem_euclid(32) as usize, z.rem_euclid(32) as usize)?
                    else {
                        continue;
                    };
                    stored = fastnbt::from_bytes::<super::Chunk>(&data)?;
                    stored.level.validate()?;
                    anyhow::ensure!(
                        (stored.level.x, stored.level.z) == (x, z),
                        "inconsistent portal search column"
                    );
                    &stored.level
                };
                for sec in &col.sections {
                    if !(0..16).contains(&sec.y) || !sec.blocks.contains(&90) {
                        continue;
                    }
                    for (i, _) in sec.blocks.iter().enumerate().filter(|(_, id)| **id == 90) {
                        let p = BlockPos {
                            x: x * 16 + (i % 16) as i32,
                            z: z * 16 + ((i / 16) % 16) as i32,
                            y: sec.y as u8 * 16 + (i / 256) as u8,
                        };
                        if (p.x - target.x).abs() <= 128
                            && (p.z - target.z).abs() <= 128
                            && col.read(p).0 == 90
                        {
                            candidates.extend(Frame::candidates(p));
                        }
                    }
                }
            }
        }
        let mut ranked: Vec<_> = candidates.into_iter().collect();
        ranked.sort_by_key(|f| distance(f.base, target));
        for f in ranked {
            self.load_frame_area(f.base)?;
            if f.valid(|p| self.block(p).0, true) {
                return Ok(Some(f));
            }
        }
        Ok(None)
    }

    fn new_portal_site(&mut self, target: BlockPos) -> Result<(Frame, bool)> {
        let ceiling = if self.dimension == super::Dimension::Nether {
            123
        } else {
            252
        };
        let mut nearest = None;
        // Inspect both orientations and leave a clear, walkable step on both faces.
        for x in (target.x - 19).div_euclid(16)..=(target.x + 19).div_euclid(16) {
            for z in (target.z - 19).div_euclid(16)..=(target.z + 19).div_euclid(16) {
                self.load((x, z))?;
            }
        }
        for x in target.x - 16..=target.x + 16 {
            for z in target.z - 16..=target.z + 16 {
                for y in 1..=ceiling {
                    let p = BlockPos { x, y, z };
                    let d = distance(target, p);
                    if nearest.is_some_and(|(best, _)| best <= d)
                        || self.block(p).0 != 0
                        || !natural_floor(self.block(BlockPos { y: y - 1, ..p }).0)
                    {
                        continue;
                    }
                    for along_z in [false, true] {
                        let f = Frame { base: p, along_z };
                        let free = (-1..=2).all(|u| {
                            (-1..=1).all(|face| {
                                natural_floor(self.block(f.offset(u, -1, face)).0)
                                    && (0..=3).all(|up| self.block(f.offset(u, up, face)).0 == 0)
                            })
                        });
                        if free {
                            nearest = Some((d, f));
                            break;
                        }
                    }
                }
            }
        }
        if let Some((_, f)) = nearest {
            return Ok((f, false));
        }
        // An enclosed or flooded destination needs a supported landing. Skip existing builds.
        for radius in 0i32..=16 {
            for dx in -radius..=radius {
                for dz in -radius..=radius {
                    if dx.abs().max(dz.abs()) != radius {
                        continue;
                    }
                    let x = target.x + dx;
                    let z = target.z + dz;
                    if !self
                        .columns
                        .contains_key(&(x.div_euclid(16), z.div_euclid(16)))
                    {
                        continue;
                    }
                    let preferred = target.y.clamp(70, ceiling);
                    for diff in 0..=ceiling {
                        for y in [
                            preferred.saturating_add(diff),
                            preferred.saturating_sub(diff),
                        ] {
                            if !(6..=ceiling).contains(&y) {
                                continue;
                            }
                            let f = Frame {
                                base: BlockPos { x, y, z },
                                along_z: false,
                            };
                            let clearable = (-1..=2).all(|u| {
                                (-1..=1).all(|face| {
                                    (-1..=3).all(|up| {
                                        let p = f.offset(u,up,face);
                                        self.contains(p) && matches!(self.block(p).0,
                                            0..=3 | 8..=13 | 24 | 31 | 32 | 37..=40 | 51 | 78..=80 | 87..=89)
                                    })
                                })
                            });
                            if clearable {
                                return Ok((f, true));
                            }
                        }
                    }
                }
            }
        }
        anyhow::bail!("no available terrain for a portal landing")
    }
    pub(crate) fn prepare_nether_arrival(
        &mut self,
        origin: crate::play::Pose,
        name: &str,
        inv: &crate::inventory::PlayerState,
    ) -> Result<(crate::play::Pose, super::Updates)> {
        let scale = if self.dimension == super::Dimension::Nether {
            0.125
        } else {
            8.
        };
        let target = BlockPos {
            x: (origin.pos[0] * scale)
                .floor()
                .clamp(-29_999_800., 29_999_800.) as i32,
            y: origin.pos[1].floor().clamp(1., 252.) as u8,
            z: (origin.pos[2] * scale)
                .floor()
                .clamp(-29_999_800., 29_999_800.) as i32,
        };
        if let Some(f) = self.linked_frame(target)? {
            let pose = f.arrival(origin.look);
            self.save_player(name, &pose, inv)?;
            return Ok((pose, super::Updates::default()));
        }
        let (f, platform) = self.new_portal_site(target)?;
        let mut changes = Vec::new();
        for u in -1..=2 {
            for up in -1..=3 {
                for side in -1..=1 {
                    let p = f.offset(u, up, side);
                    let id = if side == 0 {
                        if (0..=1).contains(&u) && (0..=2).contains(&up) {
                            90
                        } else {
                            49
                        }
                    } else if !platform {
                        continue;
                    } else if up == -1 {
                        49
                    } else {
                        0
                    };
                    if self.block(p) != (id, 0) {
                        changes.push(Change::new(p, id as u8, 0));
                    }
                }
            }
        }
        let pose = f.arrival(origin.look);
        let mut effects = super::interaction::Effects::default();
        effects.player = Some((name, Self::player_bytes(&pose, inv)?));
        Ok((pose, self.commit_blocks(&changes, effects)?))
    }
}

fn natural_floor(id: u16) -> bool {
    matches!(id, 1..=3 | 12 | 13 | 24 | 80 | 87 | 88)
}
fn distance(a: BlockPos, b: BlockPos) -> i32 {
    (a.x - b.x).pow(2) + (i32::from(a.y) - i32::from(b.y)).pow(2) + (a.z - b.z).pow(2)
}
