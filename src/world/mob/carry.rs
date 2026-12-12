//! Enderman hands and their source or destination block must commit together.
use super::{BlockPos, Mob, MobEvents, World};
use crate::world::interaction::{Change, Effects, supports_door};
use anyhow::Result;
use fastnbt::Value;

fn carried(id: u16) -> bool {
    matches!(id, 2 | 3 | 12 | 13 | 37..=40 | 46 | 82 | 86 | 103 | 110)
}

impl World {
    pub(super) fn carry_tick(&mut self, mob: &Mob, ticks: u32, out: &mut MobEvents) -> Result<()> {
        let lifting = mob.variant == 0;
        // Limit imported blocks to ordinary, non-tile materials.
        if !lifting && !(carried(u16::from(mob.variant)) || mob.variant == 35) {
            return Ok(());
        }
        let rng = &mut self.carry_rng;
        for _ in 0..ticks.min(40) {
            if rng.next(if lifting { 20 } else { 2000 }) != 0 {
                continue;
            }
            let radius = if lifting { 2. } else { 1. };
            let x = mob.pos[0] + radius * (f64::from(rng.next(2000)) / 1000. - 1.);
            let y = mob.pos[1] + f64::from(rng.next(if lifting { 3000 } else { 2000 })) / 1000.;
            let z = mob.pos[2] + radius * (f64::from(rng.next(2000)) / 1000. - 1.);
            if !(0.0..256.).contains(&y) {
                continue;
            }
            let p = BlockPos {
                x: x.floor() as i32,
                y: y.floor() as u8,
                z: z.floor() as i32,
            };
            if !self.contains(p) {
                return Ok(());
            }
            let (id, data) = self.block(p);
            let change = if lifting {
                if !carried(id) {
                    return Ok(());
                }
                Change::new(p, 0, 0)
            } else {
                let supported = match mob.variant {
                    37 | 38 => p
                        .adjacent(0)
                        .is_some_and(|q| matches!(self.block(q).0, 2 | 3 | 60)),
                    39 | 40 => self.mushroom_site(p),
                    _ => p
                        .adjacent(0)
                        .is_some_and(|q| supports_door(self.block(q).0)),
                };
                if id != 0 || !supported {
                    return Ok(());
                }
                Change::new(p, mob.variant, mob.carried_data)
            };
            let Some((key, index, _)) = self.locate_mob(mob.id) else {
                return Ok(());
            };
            let Value::Compound(mut tag) =
                self.columns.get_mut(&key).unwrap().level.entities()?[index].clone()
            else {
                return Ok(());
            };
            tag.insert("carried".into(), Value::Short(id as i16));
            // Both original observers retained slot 17 after slot 16 cleared.
            if lifting {
                tag.insert("carriedData".into(), Value::Short(i16::from(data)));
            }
            let mut effects = Effects::default();
            effects.replace_entity = Some((key, index, tag));
            let mut changes = vec![change];
            self.update_attachments(&mut changes);
            self.update_power(&mut changes, &mut effects)?;
            let updates = self.commit_blocks(&changes, effects)?;
            out.packets.extend(updates.changes);
            break;
        }
        Ok(())
    }
}
