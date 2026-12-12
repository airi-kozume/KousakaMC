//! Status effects observed on the protocol-29 client, server and native player save.
use super::{Game, Pose, life::Survival};
use crate::inventory::{Item, PlayerState};
use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct Effect {
    pub id: u8,
    pub amplifier: u8,
    pub duration: i32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Dose {
    Timed(Effect),
    /// Positive values heal and negative values harm living recipients.
    Instant(i16),
}

#[derive(Clone, Copy)]
pub(crate) struct SplashHit {
    pub dose: Dose,
    pub source: Option<[f64; 3]>,
}

impl Effect {
    pub(crate) fn bottled(damage: i16) -> Option<Self> {
        let (id, basic, extended, can_strengthen) = match damage & 15 {
            1 => (10, 900, 2400, true),
            2 => (1, 3600, 9600, true),
            3 => (12, 3600, 9600, false),
            4 => (19, 900, 2400, true),
            5 => (6, 1, 1, true),
            8 => (18, 1800, 4800, false),
            9 => (5, 3600, 9600, true),
            10 => (2, 1800, 4800, false),
            12 => (7, 1, 1, true),
            _ => return None,
        };
        let amplifier = u8::from(can_strengthen && damage & 32 != 0);
        let duration = if damage & 64 != 0 { extended } else { basic };
        Some(Self {
            id,
            amplifier,
            duration: (duration >> amplifier).max(1),
        })
    }

    pub(super) fn packet(self, actor: i32) -> Vec<u8> {
        let mut packet = vec![0x29];
        packet.extend(actor.to_be_bytes());
        packet.extend([self.id, self.amplifier]);
        packet.extend((self.duration.clamp(0, i16::MAX.into()) as i16).to_be_bytes());
        packet
    }
    pub(super) fn removed(actor: i32, id: u8) -> Vec<u8> {
        let mut packet = vec![0x2a];
        packet.extend(actor.to_be_bytes());
        packet.push(id);
        packet
    }
    fn rgb(self) -> Option<u32> {
        Some(match self.id {
            1 => 8171462,
            2 => 5926017,
            5 => 9643043,
            10 => 13458603,
            12 => 14981690,
            17 => 5797459,
            18 => 4738376,
            19 => 5149489,
            _ => return None,
        })
    }
    pub(crate) fn pulses(self, elapsed: i32, period: i32) -> i32 {
        let period = (period >> self.amplifier.min(7)).max(1);
        self.duration / period - (self.duration - elapsed).max(0) / period
    }
}

impl Effect {
    pub(crate) fn potency(effects: &[Self], id: u8) -> i16 {
        effects
            .iter()
            .find(|e| e.id == id)
            .map_or(0, |e| i16::from(e.amplifier) + 1)
    }
    pub(crate) fn color(effects: &[Self]) -> i32 {
        let mut channels = [0u32; 3];
        let mut weights = 0;
        for &effect in effects {
            if let Some(color) = effect.rgb() {
                let weight = u32::from(effect.amplifier) + 1;
                for (c, shift) in channels.iter_mut().zip([16, 8, 0]) {
                    *c += ((color >> shift) & 255) * weight;
                }
                weights += weight;
            }
        }
        if weights == 0 {
            return 0;
        }
        channels
            .into_iter()
            .fold(0, |packed, value| (packed << 8) | (value / weights) as i32)
    }
    pub(crate) fn merge(effects: &mut Vec<Self>, new: Self) -> bool {
        if let Some(old) = effects.iter_mut().find(|e| e.id == new.id) {
            if old.amplifier > new.amplifier
                || (old.amplifier == new.amplifier && old.duration >= new.duration)
            {
                return false;
            }
            *old = new;
        } else {
            effects.push(new);
        }
        true
    }
}

impl PlayerState {
    pub(crate) fn potency(&self, id: u8) -> i16 {
        Effect::potency(&self.effects, id)
    }
    pub(super) fn potion_color(&self) -> i32 {
        Effect::color(&self.effects)
    }
    pub(super) fn add_effect(&mut self, actor: i32, e: Effect) -> Vec<u8> {
        // Every dose sends the recipient the effective amplifier and time,
        // including a weaker or shorter dose that leaves both unchanged.
        Effect::merge(&mut self.effects, e);
        self.effects
            .iter()
            .find(|current| current.id == e.id)
            .expect("merged effect must be present")
            .packet(actor)
    }
    pub(super) fn drink(&mut self, actor: i32, slot: usize, item: Item) -> Vec<u8> {
        let mut out = Vec::new();
        let vessel = if item.id == 335 {
            for effect in self.effects.drain(..) {
                out.extend(Effect::removed(actor, effect.id));
            }
            325
        } else {
            if let Some(effect) = Effect::bottled(item.damage) {
                out.extend(self.add_effect(actor, effect));
            }
            374
        };
        let held = self.slots[slot].as_mut().unwrap();
        held.count -= 1;
        let empty = Item::new(vessel, 1, 0);
        if held.count <= 0 {
            self.slots[slot] = Some(empty);
        } else {
            self.collect(&empty);
        }
        out
    }
}

pub(super) fn color_packet(actor: i32, color: i32) -> Vec<u8> {
    let mut p = vec![0x28];
    p.extend(actor.to_be_bytes());
    p.push(0x48);
    p.extend(color.to_be_bytes());
    p.push(0x7f);
    p
}

impl Game {
    pub(super) fn update_color(&self, actor: i32, color: i32) -> Vec<u8> {
        if let Some(a) = self.avatars.lock().unwrap().get_mut(&actor) {
            if a.potion_color == color {
                return Vec::new();
            }
            a.potion_color = color;
        }
        let packet = color_packet(actor, color);
        self.player_event(actor, packet.clone());
        packet
    }
}

impl Survival {
    pub(super) async fn receive_splash(
        &mut self,
        game: &Game,
        state: &mut PlayerState,
        actor: i32,
        name: &str,
        pose: Pose,
        splash: SplashHit,
    ) -> Result<Vec<u8>> {
        if state.life.health <= 0 {
            return Ok(Vec::new());
        }
        match splash.dose {
            Dose::Timed(e) => {
                let mut out = state.add_effect(actor, e);
                out.extend(game.update_color(actor, state.potion_color()));
                Ok(out)
            }
            Dose::Instant(n) if n < 0 => {
                let mut packet = self
                    .damage(game, actor, name, pose, state, super::Cause::Magic.hit(-n))
                    .await?;
                if !packet.is_empty()
                    && state.life.health > 0
                    && let Some(source) = splash.source
                {
                    let hit = super::Hit {
                        receipt: None,
                        damage: super::Cause::Magic.hit(-n),
                        source,
                        impulse: None,
                        weapon: Default::default(),
                    };
                    let motion = crate::protocol::velocity(actor, hit.velocity(pose));
                    game.player_event(actor, motion.clone());
                    packet.extend(motion);
                }
                Ok(packet)
            }
            Dose::Instant(n) => {
                state.life.health = (state.life.health + n).min(20);
                Ok(state.life.packet())
            }
        }
    }

    pub(super) async fn tick_effects(
        &mut self,
        game: &Game,
        state: &mut PlayerState,
        actor: i32,
        name: &str,
        pose: Pose,
        ticks: u32,
    ) -> Result<Vec<u8>> {
        let ticks = ticks.min(i32::MAX as u32) as i32;
        let mut heal = 0;
        let mut poison = 0;
        let mut harm = 0;
        let mut packet = Vec::new();
        for effect in &mut state.effects {
            let intensity = 1i32 << effect.amplifier.min(7);
            match effect.id {
                6 => heal += 6 * intensity,
                7 => harm += 6 * intensity,
                10 => heal += effect.pulses(ticks, 25),
                17 if !game.creative => {
                    let active = ticks.min(effect.duration).max(0);
                    state
                        .life
                        .exert(0.025 * (1. + f32::from(effect.amplifier)) * active as f32);
                }
                19 => poison += effect.pulses(ticks, 25),
                _ => (),
            }
            effect.duration = effect.duration.saturating_sub(ticks);
        }
        state.effects.retain(|e| {
            if e.duration > 0 {
                return true;
            }
            packet.extend(Effect::removed(actor, e.id));
            false
        });
        if heal > 0 && state.life.health > 0 && state.life.health < 20 {
            state.life.health = (i32::from(state.life.health) + heal).min(20) as i16;
            packet.extend(state.life.packet());
        }
        let damage = harm + poison.min(i32::from(state.life.health.saturating_sub(1)).max(0));
        if damage > 0 {
            packet.extend(
                self.damage(
                    game,
                    actor,
                    name,
                    pose,
                    state,
                    super::Cause::Magic.hit(damage.min(i16::MAX.into()) as i16),
                )
                .await?,
            );
        }
        packet.extend(game.update_color(actor, state.potion_color()));
        Ok(packet)
    }
}
