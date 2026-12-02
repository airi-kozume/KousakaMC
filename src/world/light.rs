//! Rebuild the two independent 4-bit light fields in an overworld column.
use super::{Column, Section, nibble};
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
fn propagate(light: &mut [u8], opacity: &[u8], queue: &mut VecDeque<usize>) {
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
        if i % 16 > 0 {
            visit(i - 1)
        }
        if i % 16 < 15 {
            visit(i + 1)
        }
        if i % 256 >= 16 {
            visit(i - 16)
        }
        if i % 256 < 240 {
            visit(i + 16)
        }
        if i >= 256 {
            visit(i - 256)
        }
        if i + 256 < opacity.len() {
            visit(i + 256)
        }
    }
}
impl Column {
    pub(super) fn relight(&mut self) {
        // Leave room above emitters for their light, including across Anvil sections.
        let highest = self.sections.last().map_or(0, |s| s.y as usize);
        let len = ((highest + 2).min(16)) * 4096;
        let mut opacity_map = vec![0; len];
        let mut emitted = vec![0; len];
        let mut sky = vec![0; len];
        let mut sources = VecDeque::new();
        for s in &self.sections {
            for (idx, &low) in s.blocks.iter().enumerate() {
                let hi = s.add.as_ref().map_or(0, |a| nibble(a, idx));
                let id = u16::from(low as u8) | (u16::from(hi) << 8);
                let i = s.y as usize * 4096 + idx;
                opacity_map[i] = opacity(id);
                emitted[i] = emission(id);
                if emitted[i] > 0 {
                    sources.push_back(i);
                }
            }
        }
        propagate(&mut emitted, &opacity_map, &mut sources);
        for horizontal in 0..256 {
            let mut direct = 15u8;
            let mut height = 0;
            for i in (horizontal..len).step_by(256).rev() {
                let attenuation = opacity_map[i];
                if height == 0 && attenuation > 0 {
                    height = (i / 256 + 1) as i32;
                }
                direct = direct.saturating_sub(if direct == 15 {
                    attenuation
                } else {
                    attenuation.max(1)
                });
                sky[i] = direct;
                if direct > 1 {
                    sources.push_back(i);
                }
            }
            self.height_map[horizontal] = height;
        }
        propagate(&mut sky, &opacity_map, &mut sources);
        for y in 0..len / 4096 {
            let range = y * 4096..(y + 1) * 4096;
            let sky = &sky[range.clone()];
            let emitted = &emitted[range];
            let index = match self.sections.binary_search_by_key(&(y as i8), |s| s.y) {
                Ok(i) => i,
                Err(i) if sky.iter().any(|&v| v != 15) || emitted.iter().any(|&v| v != 0) => {
                    self.sections.insert(i, Section::empty(y as i8));
                    i
                }
                Err(_) => continue,
            };
            let s = &mut self.sections[index];
            for i in 0..2048 {
                s.sky_light[i] = (sky[2 * i] | sky[2 * i + 1] << 4) as i8;
                s.block_light[i] = (emitted[2 * i] | emitted[2 * i + 1] << 4) as i8;
            }
        }
    }
}
