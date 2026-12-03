//! A hand strike takes its damage from the held item and the kind of target.
use super::{Game, Pose, WeaponImpact};
use crate::inventory::PlayerState;
use anyhow::Result;

#[derive(Clone, Copy)]
pub(crate) struct MeleeStrike {
    base: i16,
    sharpness: i16,
    smite: i16,
    bane: i16,
    impact: WeaponImpact,
}

impl MeleeStrike {
    pub(super) fn from_hand(
        inventory: &PlayerState,
        slot: usize,
        pose: Pose,
        sprinting: bool,
        falling: bool,
    ) -> Self {
        let held = inventory.slots[slot].as_ref();
        let base = match held.map_or(0, |i| i.id) {
            276 => 7,
            267 | 279 => 6,
            272 | 258 | 278 => 5,
            268 | 283 | 257 | 275 | 277 => 4,
            256 | 271 | 274 | 286 => 3,
            270 | 273 | 285 => 2,
            _ => 1,
        };
        let [sharp, smite, bane, knockback, fire, looting] =
            held.map_or([0; 6], |i| i.enchantment_levels([16, 17, 18, 19, 20, 21]));
        let yaw = f64::from(pose.look[0]).to_radians();
        let strength = 0.5 * f64::from(knockback.min(2) + i16::from(sprinting));
        let base = base + 3 * inventory.potency(5) - 2 * inventory.potency(18);
        Self {
            base,
            sharpness: sharp.min(5),
            smite: smite.min(5),
            bane: bane.min(5),
            impact: WeaponImpact {
                push: [
                    -strength * yaw.sin(),
                    if strength > 0. { 0.1 } else { 0. },
                    strength * yaw.cos(),
                ],
                fire: 80 * fire.min(2),
                looting: looting.min(3) as u8,
                physical: true,
                skeleton_arrow: false,
                magic: false,
                critical: falling && base > 0,
            },
        }
    }

    fn bonus_range(self, kind: u8) -> i16 {
        let special = match kind {
            51 | 54 | 57 => self.smite,
            52 | 59 | 60 => self.bane,
            _ => 0,
        };
        3 * self.sharpness + 4 * special
    }
    pub(crate) fn impact_against(self, kind: u8) -> WeaponImpact {
        WeaponImpact {
            magic: self.bonus_range(kind) > 0,
            ..self.impact
        }
    }
    pub(crate) fn damage_against(self, kind: u8) -> Result<i16> {
        let range = self.bonus_range(kind);
        let bonus = if range > 0 {
            let roll =
                getrandom::u32().map_err(|_| anyhow::anyhow!("combat randomness unavailable"))?;
            1 + (roll % range as u32) as i16
        } else {
            0
        };
        let extra = if self.impact.critical {
            let roll =
                getrandom::u32().map_err(|_| anyhow::anyhow!("combat randomness unavailable"))?;
            (roll % (self.base as u32 / 2 + 2)) as i16
        } else {
            0
        };
        Ok(self.base.max(0) + extra + bonus)
    }
}

impl Game {
    pub(super) fn finish_melee(
        &self,
        actor: i32,
        inventory: &mut PlayerState,
        selected: usize,
    ) -> Vec<u8> {
        let mut packet = self.set_flag(actor, 8, false).unwrap_or_default();
        if !self.creative && inventory.life.health > 0 {
            if crate::world::wear_in_combat(&mut inventory.slots[selected]) {
                packet.extend(crate::inventory::slot_packet(
                    selected as i16,
                    inventory.slots[selected].as_ref(),
                ));
                self.equip(actor, inventory, selected);
            }
            inventory.life.exert(0.3);
        }
        packet
    }
}
