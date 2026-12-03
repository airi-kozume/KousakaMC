//! The Overworld owns the native rain and thunder clocks. Each has its own duration.
mod lightning;
mod winter;
use super::{BlockPos, Column, Dimension, Tags, World, random::Draw};
use fastnbt::Value;

struct Cycle {
    active: bool,
    remaining: i32,
    strength: i32,
}

impl Cycle {
    fn load(tags: &Tags, flag: &str, time: &str) -> Self {
        let active = tags.get(flag).and_then(Value::as_i64).unwrap_or(0) != 0;
        Self {
            active,
            remaining: tags
                .get(time)
                .and_then(Value::as_i64)
                .unwrap_or(0)
                .clamp(0, i64::from(i32::MAX)) as i32,
            strength: if active { 100 } else { 0 },
        }
    }

    fn advance(&mut self, draw: &mut Draw, active_range: (i32, i32)) {
        if self.remaining == 0 {
            let (minimum, width) = if self.active {
                active_range
            } else {
                (12000, 168000)
            };
            self.remaining = minimum + draw.next(width);
        } else {
            self.remaining -= 1;
            if self.remaining == 0 {
                self.active = !self.active;
            }
        }
        self.strength = (self.strength + if self.active { 1 } else { -1 }).clamp(0, 100);
    }

    fn clear(&mut self) {
        self.active = false;
        self.remaining = 0;
    }
}

pub(crate) struct Weather {
    rain: Cycle,
    thunder: Cycle,
    draw: Draw,
    last_tick: i64,
    winter: winter::Winter,
    flashes: Vec<(i32, [i32; 3])>,
}

impl Weather {
    pub(super) fn load(tags: &Tags) -> anyhow::Result<Self> {
        Ok(Self {
            rain: Cycle::load(tags, "raining", "rainTime"),
            thunder: Cycle::load(tags, "thundering", "thunderTime"),
            draw: Draw(super::random::seed()?),
            last_tick: 0,
            winter: winter::Winter::default(),
            flashes: Vec::new(),
        })
    }

    pub(super) fn store(&self, tags: &mut Tags) {
        tags.extend([
            ("raining".into(), Value::Byte(self.rain.active.into())),
            ("rainTime".into(), Value::Int(self.rain.remaining)),
            ("thundering".into(), Value::Byte(self.thunder.active.into())),
            ("thunderTime".into(), Value::Int(self.thunder.remaining)),
        ]);
    }

    pub(crate) fn raining(&self) -> bool {
        self.rain.strength > 20
    }

    pub(crate) fn storm(&self) -> bool {
        self.thunder.active && self.rain.strength * self.thunder.strength > 9000
    }

    pub(crate) fn toggle(&mut self) {
        self.rain.remaining = 1;
    }

    pub(crate) fn clear(&mut self) {
        self.rain.clear();
        self.thunder.clear();
    }

    pub(crate) fn advance_to(&mut self, clock: i64, mut change: impl FnMut(bool)) {
        // An operator can change the weather while an earlier simulation batch awaits the world.
        if clock <= self.last_tick {
            return;
        }
        let elapsed = clock - self.last_tick;
        self.last_tick = clock;
        for _ in 0..elapsed {
            let was_wet = self.raining();
            self.rain.advance(&mut self.draw, (12000, 12000));
            self.thunder.advance(&mut self.draw, (3600, 12000));
            if was_wet != self.raining() {
                change(self.raining());
            }
        }
    }
}

impl World {
    /// Rain can extinguish fire or irrigate soil in this cell. A transparent roof
    /// can keep a player dry even when its column receives full skylight.
    pub(crate) fn rained_on(&self, p: BlockPos) -> bool {
        if self.dimension != Dimension::Overworld || !self.weather.raining() {
            return false;
        }
        let Some(chunk) = self.columns.get(&p.column()) else {
            return false;
        };
        let col = &chunk.level;
        let index = p.index() % 256;
        col.rain_biome(index) && i32::from(p.y) >= col.rain_surface(index)
    }
}

impl Column {
    fn rain_biome(&self, index: usize) -> bool {
        !matches!(self.biomes[index], 2 | 5 | 8..=13 | 17 | 19)
    }

    fn rain_surface(&self, index: usize) -> i32 {
        let lit_height = self.height_map[index];
        for section in self.sections.iter().rev() {
            let base = i32::from(section.y) * 16;
            if base + 16 <= lit_height {
                break;
            }
            for local_y in (0..16).rev() {
                let y = base + local_y;
                if y < lit_height {
                    return lit_height;
                }
                let id = section.block_id(index + local_y as usize * 256);
                // Air, rails, plants and thin decorations let rainfall through.
                if !matches!(id, 0 | 6 | 27 | 28 | 30..=32 | 37..=40 | 50 | 51 | 55 | 59 | 65 | 66 | 69 | 75..=78 | 83 | 90 | 93 | 94 | 104..=106 | 111 | 115 | 119)
                {
                    return y + 1;
                }
            }
        }
        lit_height
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_earlier_simulation_batch_cannot_advance_a_new_rain_transition() {
        let mut weather = Weather::load(&Tags::new()).unwrap();
        let mut events = Vec::new();
        weather.advance_to(100, |wet| events.push(wet));
        weather.toggle();
        for old in [45, 80, 99, 100] {
            weather.advance_to(old, |wet| events.push(wet));
        }
        weather.advance_to(120, |wet| events.push(wet));
        assert!(events.is_empty());
        weather.advance_to(121, |wet| events.push(wet));
        assert_eq!(events, [true]);
        weather.advance_to(300, |wet| events.push(wet));
        weather.toggle();
        weather.advance_to(379, |wet| events.push(wet));
        assert_eq!(events, [true]);
        weather.advance_to(380, |wet| events.push(wet));
        assert_eq!(events, [true, false]);
    }
}
