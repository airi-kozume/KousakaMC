//! The Overworld owns the native rain and thunder clocks. Each has its own duration.
use super::{Tags, random::Draw};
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
}

impl Weather {
    pub(super) fn load(tags: &Tags) -> anyhow::Result<Self> {
        Ok(Self {
            rain: Cycle::load(tags, "raining", "rainTime"),
            thunder: Cycle::load(tags, "thundering", "thunderTime"),
            draw: Draw(super::random::seed()?),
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

    pub(crate) fn advance(&mut self, ticks: i32, mut change: impl FnMut(bool)) {
        for _ in 0..ticks {
            let was_wet = self.raining();
            self.rain.advance(&mut self.draw, (12000, 12000));
            self.thunder.advance(&mut self.draw, (3600, 12000));
            if was_wet != self.raining() {
                change(self.raining());
            }
        }
    }
}
