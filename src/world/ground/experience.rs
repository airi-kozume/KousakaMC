//! Experience totals, orb denominations and native XPOrb records.
use super::{Column, GroundItem, Payload, Tags, World, column};
use anyhow::Result;
use fastnbt::Value;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Experience {
    #[serde(rename = "XpP")]
    pub progress: f32,
    #[serde(rename = "XpLevel")]
    pub level: i32,
    #[serde(rename = "XpTotal")]
    pub total: i32,
}
impl Experience {
    fn capacity(self) -> f32 {
        (7 + 7 * i64::from(self.level) / 2) as f32
    }
    pub fn add(&mut self, amount: i16) {
        let amount = i32::from(amount).min(i32::MAX - self.total);
        self.total += amount;
        self.progress += amount as f32 / self.capacity();
        while self.progress >= 1. {
            let overflow = (self.progress - 1.) * self.capacity();
            self.level = self.level.saturating_add(1);
            self.progress = overflow / self.capacity();
        }
    }
    pub fn packet(self) -> Vec<u8> {
        let mut p = vec![0x2b];
        p.extend(self.progress.to_be_bytes());
        p.extend((self.level as i16).to_be_bytes());
        p.extend((self.total as i16).to_be_bytes());
        p
    }
}
pub(in crate::world) fn split(mut amount: i32) -> Vec<i16> {
    let mut values = vec![];
    for value in [2477i16, 1237, 617, 307, 149, 73, 37, 17, 7, 3, 1] {
        while amount >= i32::from(value) {
            values.push(value);
            amount -= i32::from(value);
        }
    }
    values
}
impl Column {
    pub(in crate::world) fn append_orb(
        &mut self,
        pos: [f64; 3],
        value: i16,
        motion: [f64; 3],
    ) -> Result<usize> {
        let es = self.entities()?;
        let index = es.len();
        es.push(Value::Compound(Tags::from([
            ("id".into(), Value::String("XPOrb".into())),
            ("Value".into(), Value::Short(value)),
            ("Health".into(), Value::Short(5)),
            ("Age".into(), Value::Short(0)),
            ("Pos".into(), Value::List(pos.map(Value::Double).to_vec())),
            (
                "Motion".into(),
                Value::List(motion.map(Value::Double).to_vec()),
            ),
            ("Rotation".into(), Value::List(vec![Value::Float(0.); 2])),
            ("Air".into(), Value::Short(300)),
            ("Fire".into(), Value::Short(-1)),
            ("OnGround".into(), Value::Byte(0)),
            ("FallDistance".into(), Value::Float(0.)),
        ])));
        Ok(index)
    }
}
impl World {
    pub(in crate::world) fn register_orb(
        &mut self,
        index: usize,
        pos: [f64; 3],
        value: i16,
        motion: [f64; 3],
    ) {
        let id = self.entity_id();
        self.ground
            .entry(column(pos))
            .or_default()
            .push(GroundItem {
                id,
                index,
                pos,
                payload: Payload::Experience(value),
                motion,
                age: 0,
                health: 5,
                orb_fire: -1,
                delay: 0,
                webbed: false,
                lava_impulse: false,
                grounded: false,
            });
    }
}
pub(in crate::world) fn release_motion() -> Result<[f64; 3]> {
    let bytes = super::super::random::seed()?.to_le_bytes();
    let f = |i: usize| f64::from(bytes[i]) / 255.;
    Ok([(f(0) - 0.5) * 0.4, f(1) * 0.35, (f(2) - 0.5) * 0.4])
}
