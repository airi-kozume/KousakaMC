//! Version multi-column generation within an aligned 128-block area.
use super::Coord;
use crate::world::World;
use anyhow::Result;
use fastanvil::Region;
use serde::Deserialize;
pub(super) const CELL: i32 = 8;
#[derive(Deserialize)]
struct ColumnHeader {
    #[serde(rename = "Level")]
    level: Features,
}
#[derive(Clone, Copy, Deserialize)]
pub(in crate::world) struct Features {
    #[serde(default, rename = "KousakaRavines")]
    pub(super) ravines: i8,
    #[serde(default, rename = "KousakaStrongholds")]
    pub(in crate::world) strongholds: i8,
    #[serde(default, rename = "KousakaFortresses")]
    pub(in crate::world) fortresses: i8,
}

impl Features {
    pub(super) const CURRENT: Self = Self {
        ravines: 1,
        strongholds: 1,
        fortresses: 1,
    };
    pub(super) const LEGACY: Self = Self {
        ravines: 0,
        strongholds: 0,
        fortresses: 0,
    };
}
impl World {
    /// A cell inherits its first saved column's policy. Old columns have no
    /// marker. Every multi-column feature inherits the same policy across a save upgrade.
    pub(in crate::world) fn terrain_features(&mut self, key: Coord) -> Result<Features> {
        let cell = (key.0.div_euclid(CELL), key.1.div_euclid(CELL));
        if let Some(&enabled) = self.feature_cells.get(&cell) {
            return Ok(enabled);
        }
        let mut enabled = Features::CURRENT;
        if let Some(file) = self.read_region(&self.region(key))? {
            let mut r = Region::from_stream(file)?;
            let x = (cell.0 * CELL).rem_euclid(32) as usize;
            let z = (cell.1 * CELL).rem_euclid(32) as usize;
            'scan: for dz in 0..CELL as usize {
                for dx in 0..CELL as usize {
                    if let Some(data) = r.read_chunk(x + dx, z + dz)? {
                        enabled = fastnbt::from_bytes::<ColumnHeader>(&data)?.level;
                        break 'scan;
                    }
                }
            }
        }
        if self.feature_cells.len() >= 1024 {
            self.feature_cells.clear();
        }
        self.feature_cells.insert(cell, enabled);
        Ok(enabled)
    }
}
