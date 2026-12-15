//! Version multi-column generation within an aligned 128-block area.
use super::{Coord, structures::Village};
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
    #[serde(default, rename = "KousakaSprings")]
    pub(super) springs: i8,
    #[serde(skip)]
    pub(super) prior_springs: [u16; 2],
    #[serde(default, rename = "KousakaMines")]
    pub(super) mines: i8,
    #[serde(skip)]
    pub(super) prior_mines: u16,
    #[serde(default, rename = "KousakaResidents")]
    pub(super) residents: i8,
    #[serde(skip)]
    pub(super) prior_villages: [u16; 7],
    #[serde(default, rename = "KousakaStrongholds")]
    pub(in crate::world) strongholds: i8,
    #[serde(default, rename = "KousakaWinter")]
    pub(super) winter: i8,
    #[serde(default, rename = "KousakaCanopies")]
    pub(super) canopies: i8,
    #[serde(skip)]
    pub(super) prior_canopies: [u16; 8],
    #[serde(skip)]
    pub(super) legacy_neighbors: u16,
    #[serde(default, rename = "KousakaFortresses")]
    pub(in crate::world) fortresses: i8,
}

impl Features {
    pub(super) const CURRENT: Self = Self {
        winter: 1,
        canopies: 8,
        prior_canopies: [0; 8],
        legacy_neighbors: 0,
        ravines: 1,
        springs: 2,
        prior_springs: [0; 2],
        mines: 1,
        prior_mines: 0,
        residents: 7,
        prior_villages: [0; 7],
        strongholds: 2,
        fortresses: 1,
    };
    pub(super) const LEGACY: Self = Self {
        winter: 0,
        canopies: 0,
        prior_canopies: [0; 8],
        legacy_neighbors: 0,
        ravines: 0,
        springs: 0,
        prior_springs: [0; 2],
        mines: 0,
        prior_mines: 0,
        residents: 0,
        prior_villages: [0; 7],
        strongholds: 0,
        fortresses: 0,
    };
    pub(super) fn spring_at(self, key: Coord, x: i32, z: i32) -> bool {
        self.springs >= 1 && Self::clear_of_legacy(key, x, z, self.prior_springs[0], 16)
    }
    pub(super) fn pond_at(self, key: Coord, x: i32, z: i32) -> bool {
        self.springs >= 2 && Self::clear_of_legacy(key, x, z, self.prior_springs[1], 16)
    }
    pub(super) fn nest_at(self, key: Coord, x: i32, z: i32) -> bool {
        self.mines >= 1 && Self::clear_of_legacy(key, x, z, self.prior_mines, 5)
    }
    pub(super) fn residents_at(self, key: Coord, x: i32, z: i32) -> bool {
        // Skip entire settlements touching a cell generated without residents.
        self.residents >= 1
            && Self::clear_of_legacy(key, x, z, self.prior_villages[0], Village::LEVEL)
    }
    pub(super) fn smithy_at(self, key: Coord, x: i32, z: i32) -> bool {
        self.residents >= 2
            && Self::clear_of_legacy(key, x, z, self.prior_villages[1], Village::LEVEL)
    }
    pub(super) fn specialists_at(self, key: Coord, x: i32, z: i32) -> bool {
        self.residents >= 3
            && Self::clear_of_legacy(key, x, z, self.prior_villages[2], Village::LEVEL)
    }
    pub(super) fn plots_at(self, key: Coord, x: i32, z: i32) -> bool {
        self.residents >= 4
            && Self::clear_of_legacy(key, x, z, self.prior_villages[3], Village::LEVEL)
    }
    pub(super) fn roads_at(self, key: Coord, x: i32, z: i32) -> bool {
        self.residents >= 5
            && Self::clear_of_legacy(key, x, z, self.prior_villages[4], Village::EDGE - 1)
    }
    pub(super) fn south_house_at(self, key: Coord, x: i32, z: i32) -> bool {
        self.residents >= 6
            && Self::clear_of_legacy(key, x, z, self.prior_villages[5], Village::LEVEL)
    }
    pub(super) fn long_lane_at(self, key: Coord, x: i32, z: i32) -> bool {
        self.residents >= 7
            && Self::clear_of_legacy(key, x, z, self.prior_villages[6], Village::LONG_LOOKUP)
    }
    pub(super) fn winter_at(self, key: Coord, x: i32, z: i32) -> bool {
        self.winter != 0 && Self::clear_of_legacy(key, x, z, self.legacy_neighbors, 5)
    }
    pub(super) fn canopy_at(self, key: Coord, x: i32, z: i32) -> bool {
        self.canopies != 0
            && Self::clear_of_legacy(key, x, z, self.prior_canopies[0], super::CROWN_REACH)
    }
    pub(super) fn taiga_at(self, key: Coord, x: i32, z: i32) -> bool {
        self.canopies >= 2
            && Self::clear_of_legacy(key, x, z, self.prior_canopies[1], super::CROWN_REACH)
    }
    pub(super) fn jungle_at(self, key: Coord, x: i32, z: i32) -> bool {
        self.canopies >= 3
            && Self::clear_of_legacy(key, x, z, self.prior_canopies[2], super::jungle::REACH)
    }
    pub(super) fn island_at(self, key: Coord, x: i32, z: i32) -> bool {
        self.canopies >= 4
            && Self::clear_of_legacy(key, x, z, self.prior_canopies[3], super::island::REACH)
    }
    pub(super) fn ridges_at(self, key: Coord, x: i32, z: i32) -> bool {
        self.canopies >= 5
            && Self::clear_of_legacy(key, x, z, self.prior_canopies[4], super::CROWN_REACH)
    }
    pub(super) fn beach_at(self, key: Coord, x: i32, z: i32) -> bool {
        self.canopies >= 6
            && Self::clear_of_legacy(key, x, z, self.prior_canopies[5], super::CROWN_REACH)
    }
    pub(super) fn river_weight(self, key: Coord, x: i32, z: i32) -> f64 {
        if self.canopies < 7 {
            return 0.;
        }
        let mask = self.prior_canopies[6];
        if mask == 0 {
            return 1.;
        }
        // Fade the cut to ground level before a pre-river coastline.
        for distance in 0..=16 {
            if !Self::clear_of_legacy(key, x, z, mask, super::jungle::REACH + distance) {
                return super::smooth(f64::from(distance) / 16.);
            }
        }
        1.
    }
    pub(super) fn marsh_at(self, key: Coord, x: i32, z: i32) -> bool {
        self.canopies >= 8
            && Self::clear_of_legacy(key, x, z, self.prior_canopies[7], super::CROWN_REACH)
    }
    fn clear_of_legacy(key: Coord, x: i32, z: i32, mask: u16, pad: i32) -> bool {
        if mask == 0 {
            return true;
        }
        // Keep border trees intact at an upgrade frontier. New neighboring cells
        // share climate and trees across their boundary normally.
        let span = CELL * 16;
        let ox = key.0.div_euclid(CELL) * span;
        let oz = key.1.div_euclid(CELL) * span;
        for dz in -1..=1 {
            for dx in -1..=1 {
                if mask & (1 << ((dz + 1) * 3 + dx + 1)) != 0 {
                    let left = ox + dx * span;
                    let back = oz + dz * span;
                    if (left - pad..left + span + pad).contains(&x)
                        && (back - pad..back + span + pad).contains(&z)
                    {
                        return false;
                    }
                }
            }
        }
        true
    }
}
impl World {
    /// A cell inherits its first saved column's policy. Old columns have no
    /// marker. Every multi-column feature inherits the same policy across a save upgrade.
    pub(in crate::world) fn terrain_features(&mut self, key: Coord) -> Result<Features> {
        let cell = (key.0.div_euclid(CELL), key.1.div_euclid(CELL));
        let mut f = self.cell_features(cell)?;
        if (f.springs != 0 || f.mines != 0 || f.winter != 0 || f.canopies != 0 || f.residents != 0)
            && self.dimension == crate::world::Dimension::Overworld
        {
            for dz in -1..=1 {
                for dx in -1..=1 {
                    if (dx, dz) == (0, 0) {
                        continue;
                    }
                    let other = self.cell_features((cell.0 + dx, cell.1 + dz))?;
                    let bit = 1 << ((dz + 1) * 3 + dx + 1);
                    for (revision, mask) in f.prior_villages.iter_mut().enumerate() {
                        if other.residents <= revision as i8 {
                            *mask |= bit;
                        }
                    }
                    for (revision, mask) in f.prior_springs.iter_mut().enumerate() {
                        if other.springs <= revision as i8 {
                            *mask |= bit;
                        }
                    }
                    if other.mines == 0 {
                        f.prior_mines |= bit;
                    }
                    if other.winter == 0 {
                        f.legacy_neighbors |= bit;
                    }
                    for (revision, mask) in f.prior_canopies.iter_mut().enumerate() {
                        if other.canopies <= revision as i8 {
                            *mask |= bit;
                        }
                    }
                }
            }
        }
        Ok(f)
    }
    fn cell_features(&mut self, cell: Coord) -> Result<Features> {
        if let Some(&enabled) = self.feature_cells.get(&cell) {
            return Ok(enabled);
        }
        let mut enabled = Features::CURRENT;
        if let Some(file) = self.read_region(&self.region((cell.0 * CELL, cell.1 * CELL)))? {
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
