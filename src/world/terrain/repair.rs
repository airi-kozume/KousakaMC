//! Explicit offline retrofit of intact revision-one village farms and wells.
use crate::world::{
    World,
    interaction::{Change, Effects},
};
use anyhow::{Context, Result};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
};

impl World {
    pub fn repair_villages(&mut self) -> Result<()> {
        let terrain = self
            .terrain
            .context("expected a Kousaka generated Overworld")?;
        let mut saved = BTreeSet::new();
        for entry in fs::read_dir(self.dir.join("region"))? {
            let path = entry?.path();
            let Some(name) = path.file_name().and_then(|v| v.to_str()) else {
                continue;
            };
            let parts: Vec<_> = name.split('.').collect();
            let ["r", rx, rz, "mca"] = parts.as_slice() else {
                continue;
            };
            let (rx, rz) = (rx.parse::<i32>()?, rz.parse::<i32>()?);
            anyhow::ensure!(
                rx.unsigned_abs() <= 58600 && rz.unsigned_abs() <= 58600,
                "region outside world bounds"
            );
            let mut table = [0; 4096];
            fs::File::open(&path)?.read_exact(&mut table)?;
            for (i, entry) in table.as_chunks::<4>().0.iter().enumerate() {
                if entry[..3] != [0, 0, 0] {
                    saved.insert((rx * 32 + i as i32 % 32, rz * 32 + i as i32 / 32));
                }
            }
        }
        let sites: BTreeSet<_> = saved
            .iter()
            .flat_map(|&key| terrain.villages(key))
            .collect();
        let mut repaired = 0;
        for site in sites {
            let mut baseline = BTreeMap::new();
            for (label, u0, u1, v0, v1, lo, hi) in
                [("well", 2, 7, 2, 7, -1, 5), ("farm", 9, 17, 5, 12, 0, 2)]
            {
                let mut changes = Vec::new();
                let mut edited = false;
                for u in u0..=u1 {
                    for v in v0..=v1 {
                        let key = site.at(u, 0, v).column();
                        if !saved.contains(&key) {
                            continue;
                        }
                        if let std::collections::btree_map::Entry::Vacant(e) = baseline.entry(key) {
                            e.insert((
                                terrain.column_layout(key, false)?,
                                terrain.generate(
                                    key,
                                    true,
                                    super::Features {
                                        // The retrofit only compares the two early footprints.
                                        residents: 3,
                                        winter: 0,
                                        ..super::Features::CURRENT
                                    },
                                )?,
                            ));
                            self.load(key)?;
                        }
                        let (old, new) = &baseline[&key];
                        let mut legacy = true;
                        let mut current = true;
                        for y in lo..=hi {
                            let p = site.at(u, y, v);
                            legacy &= self.block(p) == old.read(p);
                            current &= self.block(p) == new.read(p);
                        }
                        if !legacy && !current {
                            edited = true;
                        }
                        if legacy && !current {
                            for y in lo..=hi {
                                let p = site.at(u, y, v);
                                let (id, m) = new.read(p);
                                if old.read(p) != (id, m) {
                                    changes.push(Change::new(p, id as u8, m));
                                }
                            }
                        }
                    }
                }
                if edited {
                    eprintln!("Preserved edited {label} near {:?}", site.at(u0, 0, v0));
                } else if !changes.is_empty() {
                    self.commit_blocks(&changes, Effects::default())?;
                    eprintln!(
                        "Raised {label} near {:?} ({} blocks)",
                        site.at(u0, 0, v0),
                        changes.len()
                    );
                    repaired += 1;
                }
            }
        }
        eprintln!("Repaired {repaired} village structures");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        config::Generator,
        world::{BlockPos, Chunk},
    };
    #[test]
    fn existing_farmer_edits_survive_repairing_an_intact_well() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let terrain = super::super::Terrain { seed: 12613 };
        {
            let w = World::open_generated(dir.path(), None, Generator::Overworld, Some(12613))?;
            let mut old = Vec::new();
            for key in [(3, 2), (4, 2), (3, 3), (4, 3)] {
                let mut col = terrain.column_layout(key, false)?;
                if key == (3, 2) {
                    col.set(
                        BlockPos {
                            x: 62,
                            y: 72,
                            z: 45,
                        },
                        0,
                        0,
                    );
                }
                old.push(Chunk {
                    level: col,
                    extra: Default::default(),
                });
            }
            w.save_batch(old.iter())?;
        }
        for _ in 0..2 {
            let mut w = World::open(dir.path())?;
            w.repair_villages()?;
            for key in [(3, 2), (4, 2)] {
                w.load(key)?;
            }
            assert_eq!(
                w.block(BlockPos {
                    x: 62,
                    y: 72,
                    z: 45
                })
                .0,
                0
            );
            assert_eq!(
                w.block(BlockPos {
                    x: 67,
                    y: 71,
                    z: 43
                })
                .0,
                17
            );
            assert_eq!(
                w.block(BlockPos {
                    x: 73,
                    y: 73,
                    z: 41
                })
                .0,
                4
            );
        }
        Ok(())
    }
}
