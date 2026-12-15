//! Persistent Survival vitals and session-local damage and item-use timers.
use super::{Effect, Event, Game, PlayerState, Pose};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio::time::Instant;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Life {
    #[serde(flatten)]
    pub(crate) xp: crate::world::Experience,
    #[serde(rename = "Health")]
    pub health: i16,
    #[serde(rename = "FallDistance")]
    pub(super) fall: f32,
    #[serde(rename = "Fire")]
    pub fire: i16,
    #[serde(rename = "Air")]
    pub air: i16,
    #[serde(rename = "foodLevel")]
    pub food: i32,
    #[serde(rename = "foodSaturationLevel")]
    pub saturation: f32,
    #[serde(rename = "foodExhaustionLevel")]
    exhaustion: f32,
    #[serde(rename = "foodTickTimer")]
    food_ticks: i32,
}
impl Default for Life {
    fn default() -> Self {
        Self {
            xp: Default::default(),
            health: 20,
            fall: 0.,
            fire: 0,
            air: 300,
            food: 20,
            saturation: 5.,
            exhaustion: 0.,
            food_ticks: 0,
        }
    }
}
impl Life {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.xp.level >= 0
                && self.xp.total >= 0
                && (0.0..1.0).contains(&self.xp.progress)
                && self.fall.is_finite()
                && self.fall >= 0.
                && (-19..=300).contains(&self.air)
                && (0..=20).contains(&self.health)
                && (0..=20).contains(&self.food)
                && (0.0..=20.0).contains(&self.saturation)
                && (0.0..=40.0).contains(&self.exhaustion)
                && (0..80).contains(&self.food_ticks),
            "invalid saved vitals"
        );
        Ok(())
    }
    pub fn packet(&self) -> Vec<u8> {
        let mut out = vec![8];
        out.extend(self.health.to_be_bytes());
        out.extend((self.food as i16).to_be_bytes());
        out.extend(self.saturation.to_be_bytes());
        out
    }
    pub fn exert(&mut self, amount: f32) {
        self.exhaustion = (self.exhaustion + amount).min(40.);
    }
    fn advance(&mut self, ticks: u32, difficulty: u8) -> (bool, bool) {
        let mut starving = false;
        let old = (self.health, self.food, self.saturation);
        if self.health <= 0 {
            return (false, false);
        }
        while self.exhaustion > 4. {
            self.exhaustion -= 4.;
            if self.saturation > 0. {
                self.saturation = (self.saturation - 1.).max(0.);
            } else if difficulty != 0 {
                self.food = (self.food - 1).max(0);
            }
        }
        if (self.food >= 18 && self.health < 20) || self.food == 0 {
            self.food_ticks = self.food_ticks.saturating_add(ticks as i32);
            while self.food_ticks >= 80 {
                self.food_ticks -= 80;
                if self.food >= 18 && self.health < 20 {
                    self.health += 1;
                    self.exert(3.);
                } else if self.food == 0 {
                    let floor = match difficulty {
                        3 => 0,
                        2 => 1,
                        _ => 10,
                    };
                    starving = self.health > floor;
                }
            }
        } else {
            self.food_ticks = 0;
        }
        (old != (self.health, self.food, self.saturation), starving)
    }
}
pub(super) fn air_packet(actor: i32, air: i16) -> Vec<u8> {
    let mut packet = vec![0x28];
    packet.extend(actor.to_be_bytes());
    packet.push(0x21); // short, entity metadata field 1
    packet.extend(air.to_be_bytes());
    packet.push(0x7f);
    packet
}

#[derive(Default)]
pub(super) struct Contact {
    pub wet: bool,
    rain: bool,
    pub climbing: bool,
    pub webbed: bool,
    pub(super) submerged: bool,
    lava: bool,
    flame: bool,
    cactus: bool,
}
impl Game {
    pub(super) async fn contact(&self, pose: Pose) -> Result<Contact> {
        let world = self.world.clone();
        Ok(tokio::task::spawn_blocking(move || {
            let w = world.lock().unwrap();
            let [x, y, z] = pose.pos;
            let eye = y + super::EYE_HEIGHT;
            let mut contact = Contact {
                rain: (0.0..256.).contains(&y)
                    && w.rained_on(crate::world::BlockPos {
                        x: x.floor() as i32,
                        y: y.floor() as u8,
                        z: z.floor() as i32,
                    }),
                ..Default::default()
            };
            for cx in (x - 0.299).floor() as i32..=(x + 0.299).floor() as i32 {
                for cz in (z - 0.299).floor() as i32..=(z + 0.299).floor() as i32 {
                    for cy in
                        (y + 0.001).floor().max(0.) as i32..=(y + 1.799).floor().min(255.) as i32
                    {
                        let (id, m) = w.block(crate::world::BlockPos {
                            x: cx,
                            y: cy as u8,
                            z: cz,
                        });
                        let surface =
                            f64::from(cy) + 1. - f64::from(if m >= 8 { 0 } else { m }) / 9.;
                        match id {
                            8 | 9 if y + 0.001 < surface => {
                                contact.wet = true;
                                contact.submerged |= cx == x.floor() as i32
                                    && cz == z.floor() as i32
                                    && eye >= f64::from(cy)
                                    && eye < surface;
                            }
                            10 | 11 if y + 0.001 < surface => contact.lava = true,
                            30 => contact.webbed = true,
                            51 => contact.flame = true,
                            81 => contact.cactus = true,
                            65 | 106
                                if cx == x.floor() as i32
                                    && cy == y.floor() as i32
                                    && cz == z.floor() as i32 =>
                            {
                                contact.climbing = true
                            }
                            _ => (),
                        }
                    }
                }
            }
            contact
        })
        .await?)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Cause {
    Melee,
    Projectile,
    Fireball { blast: i16 },
    Blast,
    FireContact,
    Cactus,
    Burning,
    Drowning,
    Starvation,
    Command,
    Fall,
    Magic,
    Void,
}
#[derive(Clone, Copy)]
pub(crate) struct Damage {
    amount: i16,
    cause: Cause,
    attacker: Option<i32>,
    poison_ticks: i32,
}
impl Damage {
    pub(crate) fn with_attacker(mut self, id: i32) -> Self {
        self.attacker = (id > 0).then_some(id);
        self
    }
    pub(crate) fn with_poison(mut self, ticks: i32) -> Self {
        self.poison_ticks = ticks;
        self
    }
    pub(super) fn after_resistance(self, state: &PlayerState) -> Option<Self> {
        if state.potency(12) == 0 {
            return Some(self);
        }
        match self.cause {
            Cause::FireContact | Cause::Burning => None,
            Cause::Fireball { blast } => (blast > 0).then_some(Self {
                amount: blast,
                cause: Cause::Blast,
                ..self
            }),
            _ => Some(self),
        }
    }
}
impl Cause {
    pub(crate) fn hit(self, amount: i16) -> Damage {
        Damage {
            amount,
            cause: self,
            attacker: None,
            poison_ticks: 0,
        }
    }
    fn wears_armor(self) -> bool {
        matches!(
            self,
            Self::Melee
                | Self::Projectile
                | Self::Fireball { .. }
                | Self::Blast
                | Self::FireContact
                | Self::Cactus
        )
    }
}
#[derive(Clone, Copy, Default)]
pub(crate) struct WeaponImpact {
    pub push: [f64; 3],
    pub looting: u8,
    pub skeleton_arrow: bool,
    pub physical: bool,
    pub magic: bool,
    pub critical: bool,
    pub fire: i16,
}
impl WeaponImpact {
    pub(crate) fn particles(self, target: i32) -> Vec<u8> {
        let mut packet = Vec::new();
        if self.critical {
            packet.extend(crate::protocol::animation(target, 6));
        }
        if self.magic {
            packet.extend(crate::protocol::animation(target, 7));
        }
        packet
    }
}
pub(crate) struct Hit {
    pub receipt: Option<tokio::sync::oneshot::Sender<bool>>,
    pub weapon: WeaponImpact,
    pub damage: Damage,
    pub source: [f64; 3],
    pub impulse: Option<[f64; 3]>,
}
impl Hit {
    pub(crate) fn include_fireball_blast(&mut self, blast: Self) {
        self.damage.cause = Cause::Fireball {
            blast: blast.damage.amount,
        };
        self.impulse = blast.impulse;
    }
    pub fn velocity(&self, target: Pose) -> [f64; 3] {
        if let Some(v) = self.impulse {
            return v;
        }
        let dx = target.pos[0] - self.source[0];
        let dz = target.pos[2] - self.source[2];
        let angle = if dx.hypot(dz) < 0.0001 {
            0.
        } else {
            dz.atan2(dx)
        };
        [
            (0.4 * angle.cos() + self.weapon.push[0]) * 0.546,
            (0.3608 - 0.08 + self.weapon.push[1]) * 0.98,
            (0.4 * angle.sin() + self.weapon.push[2]) * 0.546,
        ]
    }
}
pub(super) struct Survival {
    last: Instant,
    peaceful_ticks: u32,
    hurt_until: Option<Instant>,
    peak_melee: i16,
    armor_remainder: i16,
    pub meal: Option<(Instant, usize, super::Item)>,
    pub bow: Option<(Instant, usize)>,
    pub grounded: bool,
}
impl Default for Survival {
    fn default() -> Self {
        Self {
            last: Instant::now(),
            peaceful_ticks: 0,
            armor_remainder: 0,
            peak_melee: 0,
            hurt_until: Some(Instant::now() + Duration::from_secs(3)),
            meal: None,
            bow: None,
            grounded: true,
        }
    }
}
fn food(id: i16) -> Option<(i32, f32)> {
    Some(match id {
        260 => (4, 0.3),
        322 => (4, 1.2),
        282 | 366 => (6, 0.6),
        297 | 350 => (5, 0.6),
        320 | 364 => (8, 0.8),
        349 => (2, 0.1),
        354 => return None,
        357 => (1, 0.1),
        360 => (2, 0.3),
        319 | 363 => (3, 0.3),
        365 => (2, 0.3),
        367 => (4, 0.1),
        375 => (2, 0.8),
        _ => return None,
    })
}
fn food_effect(game: &Game, item: i16) -> Option<Effect> {
    let (id, duration) = match item {
        322 => (10, 100),
        375 => (19, 100),
        365 | 367 => {
            let chance = if item == 365 { 30 } else { 80 };
            if game.world.lock().unwrap().food_rng.next(100) >= chance {
                return None;
            }
            (17, 600)
        }
        _ => return None,
    };
    Some(Effect {
        id,
        amplifier: 0,
        duration,
    })
}
impl Survival {
    pub fn start_consuming(
        &mut self,
        state: &PlayerState,
        selected: usize,
        creative: bool,
    ) -> bool {
        if self.meal.is_some() {
            return false;
        }
        let Some(item) = &state.slots[selected] else {
            return false;
        };
        let drink = item.id == 335 || (item.id == 373 && item.damage & 0x4000 == 0);
        if !drink
            && (creative || (state.life.food >= 20 && item.id != 322) || food(item.id).is_none())
        {
            return false;
        }
        self.meal = Some((Instant::now(), selected, item.clone()));
        true
    }
    pub async fn tick(
        &mut self,
        game: &Game,
        state: &mut PlayerState,
        selected: usize,
        actor: i32,
        name: &str,
        pose: Pose,
    ) -> Result<Vec<u8>> {
        let now = Instant::now();
        let ticks = (now - self.last).as_millis() / 50;
        self.last += Duration::from_millis(ticks as u64 * 50);
        let mut out = Vec::new();
        let mut changed = false;
        if !game.creative && ticks > 0 && state.life.health > 0 {
            if game.difficulty == 0 {
                self.peaceful_ticks += ticks as u32;
                if self.peaceful_ticks >= 20 {
                    let healing = (self.peaceful_ticks / 20).min(20) as i16;
                    self.peaceful_ticks %= 20;
                    changed = state.life.health < 20;
                    state.life.health = (state.life.health + healing).min(20);
                }
            }
            let (updated, starving) = state.life.advance(ticks as u32, game.difficulty);
            changed |= updated;
            if starving {
                out.extend(
                    self.damage(game, actor, name, pose, state, Cause::Starvation.hit(1))
                        .await?,
                );
                if !out.is_empty() {
                    changed = false;
                }
            }
        }
        if !game.creative && ticks > 0 && state.life.health > 0 {
            let contact = game.contact(pose).await?;
            if contact.wet {
                state.life.fall = 0.;
            }
            let old = state.life.air;
            let remaining = if contact.submerged {
                let respiration = state.slots[5]
                    .as_ref()
                    .map_or(0, |i| i.enchantment(5).min(3));
                let mut elapsed = ticks.min(u16::MAX.into()) as i64;
                if respiration > 0 {
                    let mut draws = crate::world::random::Draw(crate::world::random::seed()?);
                    elapsed = (0..elapsed)
                        .filter(|_| draws.next(i32::from(respiration) + 1) == 0)
                        .count() as i64;
                }
                i64::from(old) - elapsed
            } else {
                300
            };
            let drowning = remaining <= -20;
            state.life.air = if drowning {
                (remaining % 20) as i16
            } else {
                remaining as i16
            };
            if state.life.air != old {
                let packet = air_packet(actor, state.life.air);
                if let Some(av) = game.avatars.lock().unwrap().get_mut(&actor) {
                    av.air = state.life.air;
                }
                game.player_event(actor, packet.clone());
                out.extend(packet);
            }
            let previous_fire = state.life.fire.max(0);
            state.life.fire = if contact.wet || contact.rain {
                0
            } else if contact.lava {
                300
            } else if contact.flame {
                previous_fire.max(160)
            } else {
                previous_fire
                    .saturating_sub(ticks.min(i16::MAX as u128) as i16)
                    .max(0)
            };
            if (previous_fire > 0) != (state.life.fire > 0) {
                let burning = state.life.fire > 0;
                if let Some(flags) = game.set_flag(actor, 1, burning) {
                    out.extend(flags);
                }
            }
            let fireproof = state.potency(12) > 0;
            let damage = if contact.lava && !fireproof {
                Some(Cause::FireContact.hit(4))
            } else if drowning {
                Some(Cause::Drowning.hit(2))
            } else if contact.flame && !fireproof {
                Some(Cause::FireContact.hit(1))
            } else if contact.cactus {
                Some(Cause::Cactus.hit(1))
            } else if !fireproof
                && !contact.wet
                && !contact.rain
                && previous_fire > 0
                && (previous_fire - 1) / 20 != (state.life.fire - 1).div_euclid(20)
            {
                Some(Cause::Burning.hit(1))
            } else {
                None
            };
            if let Some(hit) = damage {
                out.extend(self.damage(game, actor, name, pose, state, hit).await?);
            }
        }
        if ticks > 0 && state.life.health > 0 && !state.effects.is_empty() {
            out.extend(
                self.tick_effects(
                    game,
                    state,
                    actor,
                    name,
                    pose,
                    ticks.min(u32::MAX.into()) as u32,
                )
                .await?,
            );
        }
        if let Some((since, slot, item)) = self.meal.as_ref() {
            let slot = *slot;
            let matches = state.slots[slot]
                .as_ref()
                .is_some_and(|held| held.id == item.id && held.damage == item.damage);
            if state.life.health == 0 || slot != selected || !matches {
                self.meal = None;
                if let Some(flags) = game.set_flag(actor, 16, false) {
                    out.extend(flags);
                }
            } else if now - *since >= Duration::from_millis(1600) {
                if let Some((n, sat)) = food(item.id) {
                    // At full hunger a golden apple still adds saturation.
                    // The original sends no vitals just for a positive-to-positive change.
                    changed |= state.life.food < 20 || state.life.saturation == 0.;
                    state.life.food = (state.life.food + n).min(20);
                    state.life.saturation =
                        (state.life.saturation + n as f32 * sat * 2.).min(state.life.food as f32);
                    let held = state.slots[slot].as_mut().unwrap();
                    held.count -= 1;
                    if held.count == 0 {
                        state.slots[slot] = (item.id == 282).then(|| super::Item::new(281, 1, 0));
                    }
                    if let Some(effect) = food_effect(game, item.id) {
                        out.extend(state.add_effect(actor, effect));
                        out.extend(game.update_color(actor, state.potion_color()));
                    }
                } else {
                    out.extend(state.drink(actor, slot, item.clone()));
                    out.extend(game.update_color(actor, state.potion_color()));
                    let w = game.world.clone();
                    let next = state.clone();
                    let key = name.to_ascii_lowercase();
                    tokio::task::spawn_blocking(move || {
                        w.lock().unwrap().save_player(&key, &pose, &next)
                    })
                    .await??;
                }
                self.meal = None;
                if let Some(flags) = game.set_flag(actor, 16, false) {
                    out.extend(flags);
                }
                out.push(0x26);
                out.extend(actor.to_be_bytes());
                out.push(9);
                out.extend(crate::inventory::window_items(0, &state.slots));
                out.extend(crate::inventory::slot_packet(
                    slot as i16,
                    state.slots[slot].as_ref(),
                ));
            }
        }
        if changed {
            out.extend(state.life.packet());
        }
        Ok(out)
    }
    pub fn can_take_damage(&self, game: &Game, state: &PlayerState) -> bool {
        !game.creative
            && state.life.health > 0
            && self.hurt_until.is_none_or(|t| t <= Instant::now())
    }
    pub async fn damage(
        &mut self,
        game: &Game,
        actor: i32,
        name: &str,
        pose: Pose,
        state: &mut PlayerState,
        hit: Damage,
    ) -> Result<Vec<u8>> {
        if game.creative {
            return Ok(vec![]);
        }
        self.apply_damage(game, actor, name, pose, state, hit).await
    }
    fn after_armor(
        &mut self,
        slots: &mut [Option<super::Item>],
        cause: Cause,
        raw: i16,
    ) -> Result<i16> {
        let amount = if cause.wears_armor() {
            crate::inventory::armor::absorb(slots, raw, &mut self.armor_remainder)
        } else {
            raw
        };
        if amount <= 0 || matches!(cause, Cause::Void | Cause::Starvation | Cause::Command) {
            return Ok(amount);
        }
        let special: &[i16] = match cause {
            Cause::FireContact | Cause::Burning => &[1],
            Cause::Fall => &[2],
            Cause::Blast => &[3],
            Cause::Projectile => &[4],
            // Both kinds of protection count toward the same capped roll.
            Cause::Fireball { .. } => &[1, 4],
            _ => &[],
        };
        let ward = crate::inventory::armor::ward(slots, special)?;
        Ok(if ward > 0 {
            crate::inventory::armor::reduce(amount, ward, &mut self.armor_remainder)
        } else {
            amount
        })
    }
    pub(super) async fn apply_damage(
        &mut self,
        game: &Game,
        actor: i32,
        name: &str,
        pose: Pose,
        state: &mut PlayerState,
        hit: Damage,
    ) -> Result<Vec<u8>> {
        if state.life.health == 0 {
            return Ok(vec![]);
        }
        let now = Instant::now();
        let overlapping = self.hurt_until.is_some_and(|until| until > now);
        // A stronger melee hit replaces the previous peak without restarting
        // the hurt interval. Zero also protects newly spawned players.
        let hit = if overlapping {
            if hit.cause != Cause::Melee || self.peak_melee == 0 || hit.amount <= self.peak_melee {
                return Ok(vec![]);
            }
            let extra = hit.amount - self.peak_melee;
            self.peak_melee = hit.amount;
            Damage {
                amount: extra,
                ..hit
            }
        } else {
            self.hurt_until = Some(now + Duration::from_millis(500));
            self.peak_melee = if hit.cause == Cause::Melee {
                hit.amount
            } else {
                0
            };
            hit
        };
        let world = game.world.clone();
        let name = name.to_ascii_lowercase();
        let mut next = state.clone();
        let slots = &mut next.slots[5..9];
        let mut amount = self.after_armor(slots, hit.cause, hit.amount)?;
        // Contact and explosion share a single hurt interval. Only the
        // excess blast damage gets a second pass through the armor.
        if let Cause::Fireball { blast } = hit.cause
            && blast > hit.amount
        {
            amount += self.after_armor(slots, Cause::Blast, blast - hit.amount)?;
        }
        let mut updates = Vec::new();
        for slot in 5..9 {
            if state.slots[slot] != next.slots[slot] {
                updates.extend(crate::inventory::slot_packet(
                    slot as i16,
                    next.slots[slot].as_ref(),
                ));
            }
        }
        let remaining = next.life.health.saturating_sub(amount);
        next.life.health = remaining.max(0);
        // Save venom with a successful, nonlethal hit. Rejected attacks
        // during login protection or the hurt interval never reach this point.
        let poisoned = hit.poison_ticks > 0 && next.life.health > 0;
        if poisoned {
            updates.extend(next.add_effect(
                actor,
                Effect {
                    id: 19,
                    amplifier: 0,
                    duration: hit.poison_ticks,
                },
            ));
        }
        let previous_effects = state.effects.clone();
        let shooter = hit
            .attacker
            .filter(|&id| id < 1 << 30 && id != actor)
            .and_then(|id| {
                game.avatars
                    .lock()
                    .unwrap()
                    .get(&id)
                    .filter(|p| p.alive)
                    .map(|p| (id, p.pose.pos))
            });
        *state = tokio::task::spawn_blocking(move || {
            let mut w = world.lock().unwrap();
            if next.life.health == 0 {
                w.die(&pose, &name, &mut next)?;
            } else {
                w.save_player(&name, &pose, &next)?;
                if let Some((id, pos)) = shooter {
                    w.guard_against_archer(&name, id, pos);
                } else if let Some(id) = hit.attacker.filter(|&id| id >= 1 << 30) {
                    w.defend_owner(&name, id);
                }
            }
            Ok::<_, anyhow::Error>(next)
        })
        .await??;
        if poisoned {
            updates.extend(game.update_color(actor, state.potion_color()));
        }
        if overlapping && state.life.health > 0 {
            let mut packet = state.life.packet();
            packet.extend(updates);
            return Ok(packet);
        }
        let mut status = vec![0x26];
        status.extend(actor.to_be_bytes());
        // Both original observers saw hurt, even when starvation was lethal.
        status.push(
            if state.life.health == 0 && !matches!(hit.cause, Cause::Starvation | Cause::Command) {
                3
            } else {
                2
            },
        );
        game.player_event(actor, status.clone());
        // The command sends the signed result of the hit. Keep the
        // persisted death sentinel at zero for the respawn handshake.
        let mut vitals = state.life;
        if hit.cause == Cause::Command {
            vitals.health = remaining;
        }
        status.extend(vitals.packet());
        status.extend(updates);
        if state.life.health == 0 {
            if let Some(a) = game.avatars.lock().unwrap().get_mut(&actor) {
                a.alive = false;
            }
            for effect in previous_effects {
                status.extend(super::potion::Effect::removed(actor, effect.id));
            }
            status.extend(game.update_color(actor, 0));
            self.bow = None;
            if let Some(flags) = game.set_flag(actor, 16, false) {
                status.extend(flags);
            }
            status.extend(crate::inventory::window_items(0, &state.slots));
            status.extend(state.cursor_packet());
            self.meal = None;
        }
        Ok(status)
    }
}
impl Game {
    pub(super) fn set_flag(&self, actor: i32, mask: u8, on: bool) -> Option<Vec<u8>> {
        let flags = {
            let mut players = self.avatars.lock().unwrap();
            let a = players.get_mut(&actor)?;
            let f = if on { a.flags | mask } else { a.flags & !mask };
            if f == a.flags {
                return None;
            }
            a.flags = f;
            f
        };
        let packet = crate::protocol::flags_packet(actor, flags);
        self.player_event(actor, packet.clone());
        Some(packet)
    }
    pub(super) fn player_event(&self, actor: i32, data: Vec<u8>) {
        let data: std::sync::Arc<[u8]> = data.into();
        for (&id, av) in self.avatars.lock().unwrap().iter() {
            if av.seen.contains(&actor) {
                let _ = self.events.send(Event {
                    exclude: None,
                    only: Some(id),
                    column: None,
                    data: data.clone(),
                });
            }
        }
    }
    pub(super) fn attack(
        &self,
        actor: i32,
        target: i32,
        amount: i16,
        weapon: WeaponImpact,
    ) -> Option<tokio::sync::oneshot::Receiver<bool>> {
        if self.creative || actor == target || amount == 0 {
            return None;
        }
        let avatars = self.avatars.lock().unwrap();
        let (Some(a), Some(b)) = (avatars.get(&actor), avatars.get(&target)) else {
            return None;
        };
        if !a.alive
            || !b.alive
            || !a.seen.contains(&target)
            || a.pose
                .pos
                .iter()
                .zip(b.pose.pos)
                .map(|(a, b)| (a - b).powi(2))
                .sum::<f64>()
                >= 36.
        {
            return None;
        }
        let (receipt, confirmed) = tokio::sync::oneshot::channel();
        let mut hit = Hit {
            receipt: Some(receipt),
            damage: Cause::Melee.hit(amount),
            source: a.pose.pos,
            impulse: None,
            weapon,
        };
        let [x, y, z] = hit.velocity(b.pose);
        // A stationary victim has typically undergone one drag step at publication.
        // The reference applies a second step when the victim has just sent its feet.
        if b.last_position
            .is_none_or(|t| t.elapsed() < Duration::from_millis(50))
        {
            hit.impulse = Some([x * 0.546, (y - 0.08) * 0.98, z * 0.546]);
        } else {
            hit.impulse = Some([x, y, z]);
        }
        b.hits.try_send(hit).ok()?;
        Some(confirmed)
    }
}

impl Game {
    pub(super) async fn respawn(
        &self,
        actor: i32,
        name: &str,
        state: &mut PlayerState,
        old: &super::View,
    ) -> Result<(Pose, super::View, Vec<u8>)> {
        let [x, y, z] = self.origin;
        let mut spawn = Pose {
            pos: [x as f64 + 0.5, y as f64, z as f64 + 0.5],
            look: [0.; 2],
        };
        let mut next = PlayerState::empty();
        next.bed_spawn = state.bed_spawn;
        let world = self.world.clone();
        let key = name.to_ascii_lowercase();
        let radius = self.distance;
        let mut retained = old.clone();
        let (next, spawn, view, mut out, chunks) = tokio::task::spawn_blocking(move || {
            let mut world = world.lock().unwrap();
            if let Some(b) = next.bed_spawn {
                if world.bed_head(b)?.is_some()
                    && let Some(pos) = world.bed_exit(b)?
                {
                    spawn.pos = pos;
                } else {
                    next.bed_spawn = None;
                }
            }
            world.clear_spawn(&mut spawn)?;
            let landing = spawn.column();
            let mut landing_packet = Vec::new();
            if !retained.contains_key(&landing) {
                world.stream_column(landing, &mut retained, &mut landing_packet)?;
            }
            let (view, chunks) = world
                .view(actor, landing, radius, &retained)?
                .ok_or_else(|| anyhow::anyhow!("missing spawn"))?;
            world.save_player(&key, &spawn, &next)?;
            Ok::<_, anyhow::Error>((next, spawn, view, landing_packet, chunks))
        })
        .await??;
        // The same-dimension client keeps its terrain. Supply a missing landing
        // column while it is dead, then release the camera directly at its feet.
        crate::protocol::respawn_abilities(&mut out, self.creative);
        out.push(9);
        out.extend(0i32.to_be_bytes());
        out.extend([self.difficulty, u8::from(self.creative)]);
        out.extend(256u16.to_be_bytes());
        super::put_string(&mut out, self.level_type);
        out.extend(spawn.correction());
        out.extend(next.packets());
        out.extend(next.cursor_packet());
        out.extend(next.life.packet());
        out.extend(next.life.xp.packet());
        out.extend(chunks);
        let mut remove = vec![0x1d];
        remove.extend(actor.to_be_bytes());
        self.player_event(actor, remove);
        let mut avatars = self.avatars.lock().unwrap();
        for avatar in avatars.values_mut() {
            avatar.seen.remove(&actor);
        }
        if let Some(a) = avatars.get_mut(&actor) {
            a.pose = spawn;
            a.alive = true;
            a.air = next.life.air;
            a.flags = 0;
            a.last_position = None;
            a.potion_color = 0;
            a.equipment = super::Equipment([(-1, 0); 5]);
            a.seen.clear();
            a.moved = true;
        }
        *state = next;
        Ok((spawn, view, out))
    }
}
