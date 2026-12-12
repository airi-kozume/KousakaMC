//! Living targets of a fishing line. The float itself remains transient.
use super::{Mob, MobEvents, MobPlayer, Pose, World, mob_list, reaction};
use anyhow::{Context, Result};
use fastnbt::Value;

impl Mob {
    pub(in crate::world) fn hook_point(&self) -> [f64; 3] {
        let mut point = self.pos;
        point[1] += self.half_size()[1] * 1.4;
        point
    }

    pub(in crate::world) fn catches_line(&self, at: [f64; 3]) -> bool {
        let [w, h, _] = self.half_size();
        (self.pos[0] - at[0]).abs() <= w + 0.3
            && (self.pos[2] - at[2]).abs() <= w + 0.3
            && (self.pos[1] - 0.3..self.pos[1] + 2. * h + 0.3).contains(&at[1])
    }
}

impl World {
    pub(in crate::world) fn line_targets(&self, pos: [f64; 3]) -> impl Iterator<Item = Mob> + '_ {
        let (cx, cz) = super::combat::column(pos);
        self.mob_columns
            .iter()
            .filter(move |&&(x, z)| (x - cx).abs() <= 1 && (z - cz).abs() <= 1)
            .flat_map(|k| mob_list(&self.columns[k].level).map(|(_, _, m)| m))
            .filter(|m| m.health > 0 && !matches!(m.kind, 58 | 63))
    }

    pub(in crate::world) fn snag_mob(
        &mut self,
        id: i32,
        owner: &MobPlayer,
        events: &mut MobEvents,
    ) -> Result<bool> {
        let Some((key, index, mob)) = self.locate_mob(id) else {
            return Ok(false);
        };
        let source = Pose {
            pos: owner.pos,
            look: owner.look,
        };
        // The hit animation, knockback and panic all occur without losing health.
        if let Some(hit) = self.damage_mob(
            key,
            index,
            &mob,
            0,
            Some(super::MobAttacker::Player(source, &owner.name)),
            Default::default(),
        )? {
            events.packets.push(hit);
            return Ok(true);
        }
        Ok(false)
    }

    pub(in crate::world) fn reel_mob(
        &mut self,
        id: i32,
        pull: [f64; 3],
        player: Option<(&str, Vec<u8>)>,
        events: &mut MobEvents,
    ) -> Result<()> {
        let (key, index, mob) = self
            .locate_mob(id)
            .context("hooked mob missing during reel")?;
        let mut chunk = self.columns[&key].clone();
        let Value::Compound(tag) = &mut chunk.level.entities()?[index] else {
            unreachable!()
        };
        let mut v = reaction::motion(tag);
        for (axis, impulse) in v.iter_mut().zip(pull) {
            *axis += impulse;
        }
        reaction::launch(tag, v);
        self.save_transaction([&chunk], player)?;
        self.columns.insert(key, chunk);
        self.reacting_mobs.insert(mob.id, key);
        events.packets.push((key, crate::protocol::velocity(id, v)));
        Ok(())
    }
}
