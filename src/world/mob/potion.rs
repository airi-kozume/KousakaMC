//! The same native ActiveEffects list drives a mob's particles and gameplay.
use super::{Mob, MobEvents, MobPlayer, SPECIES, Tags, World};
use crate::play::{Dose, Effect};
use anyhow::Result;
use fastnbt::Value;

pub(super) fn read(tag: &Tags) -> Vec<Effect> {
    let Some(Value::List(rows)) = tag.get("ActiveEffects") else {
        return Vec::new();
    };
    rows.iter()
        .filter_map(|row| {
            let Value::Compound(t) = row else {
                return None;
            };
            let n = |key: &str| t.get(key).and_then(Value::as_i64);
            let e = Effect {
                id: u8::try_from(n("Id")?).ok()?,
                amplifier: u8::try_from(n("Amplifier")?).ok()?,
                duration: i32::try_from(n("Duration")?).ok()?,
            };
            (e.duration > 0).then_some(e)
        })
        .collect()
}
fn write(tag: &mut Tags, effects: &[Effect]) {
    if effects.is_empty() {
        tag.remove("ActiveEffects");
        return;
    }
    tag.insert(
        "ActiveEffects".into(),
        Value::List(
            effects
                .iter()
                .map(|e| {
                    Value::Compound(Tags::from([
                        ("Id".into(), Value::Byte(e.id as i8)),
                        ("Amplifier".into(), Value::Byte(e.amplifier as i8)),
                        ("Duration".into(), Value::Int(e.duration)),
                    ]))
                })
                .collect(),
        ),
    );
}
impl Mob {
    pub(super) fn max_health(&self) -> i32 {
        if matches!(self.kind, 55 | 62) {
            return i32::from(self.variant).pow(2);
        }
        if self.kind == 95 && !self.owner.is_empty() {
            return 20;
        }
        i32::from(SPECIES.iter().find(|s| s.0 == self.kind).unwrap().2)
    }
    pub(super) fn potency(&self, kind: u8) -> i16 {
        Effect::potency(&self.effects, kind)
    }
    pub(super) fn tick_effects(&self, tag: &mut Tags, ticks: u32) -> i16 {
        let dt = ticks.min(i32::MAX as u32) as i32;
        let mut effects = self.effects.clone();
        let mut healing = 0;
        let mut poison = 0;
        for e in &mut effects {
            match e.id {
                10 => healing += e.pulses(dt, 25),
                19 => poison += e.pulses(dt, 25),
                _ => (),
            }
            e.duration = e.duration.saturating_sub(dt);
        }
        effects.retain(|e| e.duration > 0);
        write(tag, &effects);
        let hp = (self.health + healing).min(self.max_health());
        if healing > 0 && hp > self.health {
            tag.insert("Health".into(), Value::Short(hp as i16));
        }
        poison.min((hp - 1).max(0)) as i16
    }
}

impl World {
    pub(super) fn dose_mob(
        &mut self,
        id: i32,
        dose: Dose,
        caster: Option<&MobPlayer>,
        out: &mut MobEvents,
    ) -> Result<()> {
        let Some((key, index, mob)) = self.locate_mob(id) else {
            return Ok(());
        };
        if mob.health <= 0 || mob.kind == 63 {
            return Ok(());
        }
        let undead = matches!(mob.kind, 51 | 54 | 57);
        let mut tag = match &self.columns[&key].level.extra["Entities"] {
            Value::List(entities) => match &entities[index] {
                Value::Compound(tag) => tag.clone(),
                _ => unreachable!(),
            },
            _ => unreachable!(),
        };
        match dose {
            Dose::Instant(amount) => {
                let change = if undead { -amount } else { amount };
                if change < 0 {
                    if let Some(packet) = self.damage_mob(
                        key,
                        index,
                        &mob,
                        -change,
                        caster.map(|p| {
                            super::MobAttacker::Player(
                                crate::play::Pose {
                                    pos: p.pos,
                                    look: p.look,
                                },
                                p.name.as_str(),
                            )
                        }),
                        Default::default(),
                    )? {
                        out.packets.push(packet);
                    }
                    return Ok(());
                }
                let hp = (mob.health + i32::from(change)).min(mob.max_health());
                if hp <= mob.health {
                    return Ok(());
                }
                tag.insert("Health".into(), Value::Short(hp as i16));
            }
            Dose::Timed(effect) => {
                if (undead && matches!(effect.id, 10 | 19))
                    || (matches!(mob.kind, 52 | 59) && effect.id == 19)
                {
                    return Ok(());
                }
                let mut effects = mob.effects;
                if !Effect::merge(&mut effects, effect) {
                    return Ok(());
                }
                write(&mut tag, &effects);
            }
        }
        self.store_moved_mob(key, index, key, tag)
    }
}
