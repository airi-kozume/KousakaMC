//! Rebuild the two independent 4-bit light fields in an overworld column.
use super::{Chunk, Column, Coord, Section, World, nibble};
use anyhow::Result;
use std::collections::BTreeMap;
use std::collections::VecDeque;

pub(super) fn opacity(id: u16) -> u8 {
    match id {
        8 | 9 | 79 => 3,
        18 | 30 => 1,
        0
        | 6
        | 10
        | 11
        | 20
        | 26..=29
        | 31..=34
        | 36..=40
        | 44
        | 50
        | 51
        | 52
        | 54
        | 55
        | 59
        | 63..=72
        | 75..=78
        | 81
        | 83
        | 85
        | 90
        | 92..=94
        | 96
        | 101
        | 102
        | 104..=107
        | 111
        | 113
        | 115..=120
        | 122 => 0,
        _ => 15,
    }
}
/// Time reduces direct and indirect skylight; torches keep their stored brightness.
pub(super) fn sky_loss(day: i64) -> u8 {
    let t = day.rem_euclid(24000);
    match t {
        0..=11000 => 0,
        11001..=14000 => ((t - 11000) * 11 / 3000) as u8,
        14001..=22000 => 11,
        _ => ((24000 - t) * 11 / 2000) as u8,
    }
}
impl Column {
    pub(super) fn block_light(&self, p: super::BlockPos) -> u8 {
        self.sections
            .iter()
            .find(|s| s.y == p.section())
            .map_or(0, |s| nibble(&s.block_light, p.index()))
    }
    pub(super) fn brightness(&self, p: super::BlockPos, day: i64) -> u8 {
        let (block, sky) = self.sections.iter().find(|s| s.y == p.section()).map_or(
            (
                0,
                if matches!(
                    self.biomes[(p.x.rem_euclid(16) + 16 * p.z.rem_euclid(16)) as usize],
                    8 | 9
                ) {
                    0
                } else {
                    15
                },
            ),
            |s| {
                (
                    nibble(&s.block_light, p.index()),
                    nibble(&s.sky_light, p.index()),
                )
            },
        );
        block.max(sky.saturating_sub(sky_loss(day)))
    }
}
fn emission(id: u16) -> u8 {
    match id {
        10 | 11 | 51 | 89 | 91 | 95 | 119 | 124 => 15,
        50 => 14,
        62 => 13,
        90 => 11,
        74 | 94 => 9,
        76 => 7,
        39 | 117 | 120 | 122 => 1,
        _ => 0,
    }
}
// A one-column border contains every possible incoming light path: a level
// of 15 falls to zero within 15 lateral steps.
pub(super) struct LightGrid {
    origin: Coord,
    width: usize,
    sky: Vec<u8>,
    block: Vec<u8>,
    heights: Vec<i32>,
    skylit: bool,
}

fn propagate(light: &mut [u8], opacity: &[u8], queue: &mut VecDeque<usize>, width: usize) {
    let plane = width * width;
    while let Some(i) = queue.pop_front() {
        let level = light[i];
        if level < 2 {
            continue;
        }
        let mut visit = |j: usize| {
            let v = level.saturating_sub(opacity[j].max(1));
            if v > light[j] {
                light[j] = v;
                queue.push_back(j);
            }
        };
        if !i.is_multiple_of(width) {
            visit(i - 1)
        }
        if i % width + 1 < width {
            visit(i + 1)
        }
        if i % plane >= width {
            visit(i - width)
        }
        if i % plane < plane - width {
            visit(i + width)
        }
        if i >= plane {
            visit(i - plane)
        }
        if i + plane < opacity.len() {
            visit(i + plane)
        }
    }
}
impl LightGrid {
    fn calculate<'a>(
        origin: Coord,
        span: usize,
        cols: impl Iterator<Item = &'a Column> + Clone,
        skylit: bool,
    ) -> Self {
        let width = span * 16;
        let plane = width * width;
        let highest = cols
            .clone()
            .filter_map(|c| c.sections.last())
            .map(|s| s.y as usize)
            .max()
            .unwrap_or(0);
        let height = ((highest + 2) * 16).min(256);
        let len = height * plane;
        let mut opacity_map = vec![0; len];
        let mut block = vec![0; len];
        let mut sky = vec![0; len];
        let mut heights = vec![0; plane];
        let mut queue = VecDeque::new();
        for c in cols {
            let base = (c.z - origin.1) as usize * 16 * width + (c.x - origin.0) as usize * 16;
            for s in &c.sections {
                for (k, &low) in s.blocks.iter().enumerate() {
                    let upper = s.add.as_ref().map_or(0, |a| nibble(a, k));
                    let id = (u16::from(upper) << 8) | u16::from(low as u8);
                    if id == 0 {
                        continue;
                    }
                    let y = s.y as usize * 16 + k / 256;
                    let col = base + (k % 256 / 16) * width + k % 16;
                    let i = y * plane + col;
                    opacity_map[i] = opacity(id);
                    if opacity_map[i] > 0 {
                        heights[col] = heights[col].max(y as i32 + 1);
                    }
                    block[i] = emission(id);
                    if block[i] > 0 {
                        queue.push_back(i);
                    }
                }
            }
        }
        propagate(&mut block, &opacity_map, &mut queue, width);
        if skylit {
            for horizontal in 0..plane {
                let mut direct = 15u8;
                for i in (horizontal..len).step_by(plane).rev() {
                    let loss = opacity_map[i];
                    direct = direct.saturating_sub(if direct == 15 { loss } else { loss.max(1) });
                    sky[i] = direct;
                }
            }
            let shaded_layers = *heights.iter().max().unwrap() as usize;
            for (i, &level) in sky[..plane * shaded_layers].iter().enumerate() {
                if level > 1 {
                    queue.push_back(i);
                }
            }
            propagate(&mut sky, &opacity_map, &mut queue, width);
        }
        Self {
            origin,
            width,
            sky,
            block,
            heights,
            skylit,
        }
    }

    pub(super) fn apply(&self, c: &mut Column) -> bool {
        let plane = self.width * self.width;
        let base =
            (c.z - self.origin.1) as usize * 16 * self.width + (c.x - self.origin.0) as usize * 16;
        let mut changed = false;
        for k in 0..256 {
            let v = self.heights[base + k / 16 * self.width + k % 16];
            changed |= c.height_map[k] != v;
            c.height_map[k] = v;
        }
        for sy in 0..self.sky.len() / plane / 16 {
            let mut sky = [0i8; 2048];
            let mut block = [0i8; 2048];
            for i in 0..2048 {
                let k = i * 2;
                let g = base + (sy * 16 + k / 256) * plane + (k % 256 / 16) * self.width + k % 16;
                sky[i] = (self.sky[g] | self.sky[g + 1] << 4) as i8;
                block[i] = (self.block[g] | self.block[g + 1] << 4) as i8;
            }
            let s = match c.sections.binary_search_by_key(&(sy as i8), |s| s.y) {
                Ok(i) => &mut c.sections[i],
                Err(i)
                    if sky.iter().any(|&v| v != if self.skylit { -1 } else { 0 })
                        || block.iter().any(|&v| v != 0) =>
                {
                    c.sections.insert(i, Section::empty(sy as i8));
                    &mut c.sections[i]
                }
                Err(_) => continue,
            };
            changed |= s.sky_light[..] != sky || s.block_light[..] != block;
            s.sky_light.copy_from_slice(&sky);
            s.block_light.copy_from_slice(&block);
        }
        changed
    }
}
impl World {
    pub(super) fn light_grid(
        &mut self,
        center: Coord,
        radius: i32,
        replacements: &BTreeMap<Coord, Chunk>,
    ) -> Result<LightGrid> {
        let origin = (center.0 - radius, center.1 - radius);
        let keys: Vec<_> = (origin.0..=center.0 + radius)
            .flat_map(|x| (origin.1..=center.1 + radius).map(move |z| (x, z)))
            .collect();
        for &key in &keys {
            self.load(key)?;
        }
        let cols = keys.iter().filter_map(|key| {
            replacements
                .get(key)
                .or_else(|| self.columns.get(key))
                .map(|c| &c.level)
        });
        Ok(LightGrid::calculate(
            origin,
            (2 * radius + 1) as usize,
            cols,
            self.dimension == super::Dimension::Overworld,
        ))
    }

    pub(super) fn ensure_light(&mut self, key: Coord) -> Result<()> {
        if !self.lit.contains(&key) {
            if self.terrain.is_some() || self.dimension != super::Dimension::Overworld {
                // Compute nine interiors together, with a full column of light sources on every edge.
                let center = (key.0.div_euclid(3) * 3 + 1, key.1.div_euclid(3) * 3 + 1);
                let grid = self.light_grid(center, 2, &BTreeMap::new())?;
                for x in center.0 - 1..=center.0 + 1 {
                    for z in center.1 - 1..=center.1 + 1 {
                        grid.apply(&mut self.columns.get_mut(&(x, z)).unwrap().level);
                        self.lit.insert((x, z));
                    }
                }
                return Ok(());
            }
            if self.pristine.contains(&key) {
                let mut clear = true;
                for x in key.0 - 1..=key.0 + 1 {
                    for z in key.1 - 1..=key.1 + 1 {
                        clear &= self.load((x, z))? && self.pristine.contains(&(x, z));
                    }
                }
                if clear {
                    self.lit.insert(key);
                    return Ok(());
                }
            }
            let grid = self.light_grid(key, 1, &BTreeMap::new())?;
            grid.apply(&mut self.columns.get_mut(&key).unwrap().level);
            self.lit.insert(key);
        }
        Ok(())
    }
}
