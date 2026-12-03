//! Narrow, winding Overworld cuts planned in world coordinates.
use super::{Coord, Draw, Terrain};
use crate::world::World;
use anyhow::Result;
use fastanvil::Region;
use serde::Deserialize;

const CELL: i32 = 8; // 128 blocks. One feature always fits inside its cell.
pub(super) struct Ravine {
    x: f64,
    z: f64,
    dx: f64,
    dz: f64,
    half_length: f64,
    width: f64,
    bend: f64,
    phase: f64,
    center_y: f64,
    vertical_radius: f64,
}
impl Terrain {
    pub(super) fn ravine(self, key: Coord) -> Option<Ravine> {
        let (gx, gz) = (key.0.div_euclid(CELL), key.1.div_euclid(CELL));
        let mut r = Draw(self.hash(gx, gz, 177));
        if r.next(5) >= 3 {
            return None;
        }
        let x = (gx * 128 + 60 + r.next(9)) as f64;
        let z = (gz * 128 + 60 + r.next(9)) as f64;
        let angle = f64::from(r.next(360)).to_radians();
        let (dz, dx) = angle.sin_cos();
        let half_length = f64::from(33 + r.next(14));
        let width = f64::from(3 + r.next(4));
        let bend = f64::from(2 + r.next(5));
        let phase = f64::from(r.next(360)).to_radians();
        let center_y = f64::from(20 + r.next(43));
        let vertical_radius = f64::from(12 + r.next(10));
        Some(Ravine {
            x,
            z,
            dx,
            dz,
            half_length,
            width,
            bend,
            phase,
            center_y,
            vertical_radius,
        })
    }
}
impl Ravine {
    pub(super) fn span(&self, x: i32, z: i32) -> Option<(i32, i32)> {
        let (rx, rz) = (f64::from(x) + 0.5 - self.x, f64::from(z) + 0.5 - self.z);
        let t = (rx * self.dx + rz * self.dz) / self.half_length;
        if t.abs() >= 1. {
            return None;
        }
        let across = rz * self.dx - rx * self.dz;
        let taper = (1. - t * t).sqrt();
        let curve = self.bend * (3.7 * t + self.phase).sin() + 1.3 * (8. * t - self.phase).sin();
        let width = self.width * taper * (0.85 + 0.15 * (7. * t + self.phase).cos());
        let cross = (across - curve) / width;
        if cross.abs() >= 1. {
            return None;
        }
        let mid = self.center_y + 3.5 * (3. * t - self.phase).sin();
        let height = self.vertical_radius * taper * (1. - cross.powi(4)).sqrt();
        Some(((mid - height).ceil() as i32, (mid + height).floor() as i32))
    }
}

#[derive(Deserialize)]
struct ColumnHeader {
    #[serde(rename = "Level")]
    level: FeatureFlags,
}
#[derive(Deserialize)]
struct FeatureFlags {
    #[serde(default, rename = "KousakaRavines")]
    ravines: i8,
}

impl World {
    /// A cell inherits its first saved column's policy. Old columns have no
    /// marker. The whole ravine is either present or absent across a save upgrade.
    pub(in crate::world) fn ravines_enabled(&mut self, key: Coord) -> Result<bool> {
        let cell = (key.0.div_euclid(CELL), key.1.div_euclid(CELL));
        if let Some(&enabled) = self.ravine_cells.get(&cell) {
            return Ok(enabled);
        }
        let mut enabled = true;
        if let Some(file) = self.read_region(&self.region(key))? {
            let mut r = Region::from_stream(file)?;
            let x = (cell.0 * CELL).rem_euclid(32) as usize;
            let z = (cell.1 * CELL).rem_euclid(32) as usize;
            'scan: for dz in 0..CELL as usize {
                for dx in 0..CELL as usize {
                    if let Some(data) = r.read_chunk(x + dx, z + dz)? {
                        enabled = fastnbt::from_bytes::<ColumnHeader>(&data)?.level.ravines == 1;
                        break 'scan;
                    }
                }
            }
        }
        if self.ravine_cells.len() >= 1024 {
            self.ravine_cells.clear();
        }
        self.ravine_cells.insert(cell, enabled);
        Ok(enabled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Generator, Mode};
    use crate::world::{Chunk, terrain::Terrain};
    #[test]
    fn previously_explored_cell_keeps_old_geometry_after_restart() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let t = Terrain { seed: 12613 };
        let owner = (-12, 19);
        let neighbor = (-13, 19);
        assert!(t.ravine(owner).is_some());
        {
            let w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(t.seed),
            )?;
            let mut legacy = t.generate(neighbor, true, false)?;
            legacy.extra.remove("KousakaRavines");
            w.save_batch([&Chunk {
                level: legacy,
                extra: Default::default(),
            }])?;
        }
        for _ in 0..2 {
            let mut w = World::open(dir.path())?;
            assert!(!w.ravines_enabled(owner)?);
            w.load(owner)?;
            let stored = &w.columns[&owner];
            assert_eq!(
                stored.level.packet()?,
                t.generate(owner, true, false)?.packet()?
            );
            assert_ne!(stored.level.packet()?, t.column(owner)?.packet()?);
            w.save_batch([stored])?;
            assert!(w.ravines_enabled((12, -20))?);
        }
        Ok(())
    }
}
