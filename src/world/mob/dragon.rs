//! First-pass End flight, vulnerable body parts, crystal healing and the exit fountain.
use super::{Mob, MobPlayer, Tags, World, brain::Decision, combat};
use crate::world::{
    BlockPos, MobEvents,
    interaction::{Change, Effects},
};
use anyhow::Result;
use fastnbt::Value;
use std::f64::consts::{PI, TAU};

pub(in crate::world) fn newborn() -> Value {
    let species = super::SPECIES
        .iter()
        .find(|s| s.0 == 63)
        .expect("dragon species");
    let mut data = super::tag([0., 128., 0.], 0, species);
    data.insert("OnGround".into(), Value::Byte(0));
    Value::Compound(data)
}
impl Mob {
    pub(super) fn dragon_part_in_reach(&self, part: i32, feet: [f64; 3]) -> bool {
        self.dragon_part_distance(part, [feet[0], feet[1] + 1.62, feet[2]]) < 6.
    }
    pub(super) fn dragon_part_distance(&self, part: i32, point: [f64; 3]) -> f64 {
        let yaw = f64::from(self.yaw).to_radians();
        // Offsets along the body and across its wings, with a reach check from the player's eyes.
        let (forward, side, width) = match part {
            1 => (5., 0., 1.5),
            2 => (0., 0., 3.),
            3 => (-3., 0., 1.5),
            4 => (-5.5, 0., 1.5),
            5 => (-8., 0., 1.5),
            6 => (0., 4.5, 2.),
            7 => (0., -4.5, 2.),
            _ => return f64::INFINITY,
        };
        let center = [
            self.pos[0] + yaw.sin() * forward + yaw.cos() * side,
            self.pos[1] + 1.5,
            self.pos[2] - yaw.cos() * forward + yaw.sin() * side,
        ];
        center
            .iter()
            .zip(point)
            .map(|(c, p)| ((c - p).abs() - width).max(0.).powi(2))
            .sum::<f64>()
            .sqrt()
    }
}
impl World {
    pub(super) fn dragon_flight(
        &self,
        mob: &Mob,
        players: &[MobPlayer],
        clock: i64,
        ticks: u32,
    ) -> Decision {
        let phase = clock as f64 * 0.006;
        let quarry = (!self.creative && clock.rem_euclid(200) < 110)
            .then(|| {
                players
                    .iter()
                    .filter(|p| combat::distance(mob.pos, p.pos) < 96.)
                    .min_by(|a, b| {
                        combat::distance(mob.pos, a.pos)
                            .total_cmp(&combat::distance(mob.pos, b.pos))
                    })
            })
            .flatten();
        let target = quarry.map_or(
            [
                45. * phase.cos(),
                84. + 10. * (phase * 1.7).sin(),
                39. * phase.sin(),
            ],
            |p| [p.pos[0], p.pos[1] + 2., p.pos[2]],
        );
        let mut pos = mob.pos;
        let mut yaw = f64::from(mob.yaw).to_radians();
        for _ in 0..ticks.min(20) {
            let heading = (target[0] - pos[0]).atan2(pos[2] - target[2]);
            yaw += ((heading - yaw + PI).rem_euclid(TAU) - PI).clamp(-0.11, 0.11);
            let next = [
                pos[0] + 0.64 * yaw.sin(),
                pos[1] + ((target[1] - pos[1]) * 0.08).clamp(-0.48, 0.48),
                pos[2] - 0.64 * yaw.cos(),
            ];
            if !self.columns.contains_key(&combat::column(next)) {
                break;
            }
            pos = next;
        }
        Decision {
            pos,
            yaw: yaw.to_degrees() as f32,
            action: None,
            gaze: None,
            watch: quarry.map(|p| (p.id, p.pos)),
        }
    }

    // On the wire dragon yaw zero leads toward -Z. One pass can hurt
    // several players within a single hurt interval. Let each victim's
    // own immunity timer handle repeated contacts.
    pub(super) fn dragon_bite(
        &self,
        dragon: i32,
        pos: [f64; 3],
        yaw: f32,
        players: &[MobPlayer],
        out: &mut MobEvents,
    ) {
        if self.creative {
            return;
        }
        let [x, y, z] = pos;
        let (sin, cos) = f64::from(yaw).to_radians().sin_cos();
        for p in players {
            let [px, py, pz] = p.pos;
            if (px - (x + 5. * sin)).abs() < 2.8
                && (pz - (z - 5. * cos)).abs() < 2.8
                && py + 1.8 > y - 1.
                && py < y + 4.
            {
                out.hits.push((
                    p.id,
                    crate::play::Hit {
                        receipt: None,
                        damage: crate::play::Cause::Melee.hit(10).with_attacker(dragon),
                        source: pos,
                        impulse: None,
                        weapon: Default::default(),
                    },
                ));
            }
        }
    }

    /// The head leads the broad body. Limit removal to ordinary building
    /// materials so a flight cannot invalidate inventories or moving tiles.
    pub(super) fn dragon_contact(
        &mut self,
        pos: [f64; 3],
        yaw: f32,
        out: &mut MobEvents,
    ) -> Result<()> {
        let (sin, cos) = f64::from(yaw).to_radians().sin_cos();
        let mut changes = Vec::new();
        for (lead, half) in [(0.5, 2.5), (5., 1.5)] {
            let x = pos[0] + lead * sin;
            let z = pos[2] - lead * cos;
            for x in (x - half).floor() as i32..=(x + half).floor() as i32 {
                for z in (z - half).floor() as i32..=(z + half).floor() as i32 {
                    for dy in 0..=3 {
                        let Ok(y) = u8::try_from(pos[1].floor() as i32 + dy) else {
                            continue;
                        };
                        let p = BlockPos { x, y, z };
                        if self.contains(p)
                            && matches!(self.block(p).0, 1..=5 | 12..=17 | 19..=22 | 24 | 41 | 42 | 45 | 47 | 48 | 57 | 80 | 87 | 89 | 98 | 112)
                        {
                            changes.push(Change::new(p, 0, 0));
                        }
                    }
                }
            }
        }
        if !changes.is_empty() {
            changes.sort_by_key(|c| c.pos);
            changes.dedup_by_key(|c| c.pos);
            self.update_attachments(&mut changes);
            let mut effects = Effects::default();
            self.update_power(&mut changes, &mut effects)?;
            let edits = self.commit_blocks(&changes, effects)?;
            out.packets.extend(edits.changes);
            out.records.extend(edits.records);
        }
        Ok(())
    }

    pub(super) fn nearest_crystal(&self, pos: [f64; 3]) -> Option<i32> {
        self.crystals
            .values()
            .map(|c| (c.id, combat::distance(pos, c.pos)))
            .filter(|(_, d)| *d < 32.)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id)
    }

    pub(super) fn dragon_death(
        &mut self,
        index: usize,
        mob: &Mob,
        mut tag: Tags,
        age: i64,
        ticks: u32,
        events: &mut MobEvents,
    ) -> Result<()> {
        let key = combat::column(mob.pos);
        let previous = tag.get("DeathTime").and_then(Value::as_i64).unwrap_or(0);
        let mut effects = Effects::default();
        for wave in (155..=200)
            .step_by(5)
            .filter(|&wave| previous < wave && wave <= age)
        {
            let mut pos = mob.pos;
            pos[1] += (wave - previous - 1).max(0) as f64 * 0.1;
            effects.orbs.extend(
                crate::world::ground::experience::split(1000)
                    .into_iter()
                    .map(|value| (pos, value)),
            );
            if wave == 200 {
                pos[1] += 0.1;
                effects.orbs.extend(
                    crate::world::ground::experience::split(10000)
                        .into_iter()
                        .map(|value| (pos, value)),
                );
            }
        }
        if age < 200 {
            let mut pos = mob.pos;
            pos[1] = (pos[1] + 0.1 * f64::from(ticks)).min(254.);
            tag.insert("DeathTime".into(), Value::Short(age as i16));
            tag.insert("Pos".into(), Value::List(pos.map(Value::Double).to_vec()));
            let yaw = (mob.yaw + 20. * ticks as f32).rem_euclid(360.);
            tag.insert(
                "Rotation".into(),
                Value::List(vec![Value::Float(yaw), Value::Float(0.)]),
            );
            if effects.orbs.is_empty() {
                return self.store_moved_mob(key, index, key, tag);
            }
            // Commit the paid wave and its animation tick together so a restart cannot pay it twice.
            effects.replace_entity = Some((key, index, tag));
            self.commit_blocks(&[], effects)?;
            return Ok(());
        }
        let x = mob.pos[0].floor() as i32;
        let z = mob.pos[2].floor() as i32;
        let mut changes = Vec::new();
        for dx in -3..=3 {
            for dz in -3..=3 {
                let r = dx * dx + dz * dz;
                if r > 12 {
                    continue;
                }
                let mut p = BlockPos {
                    x: x + dx,
                    y: 63,
                    z: z + dz,
                };
                self.load(p.column())?;
                for y in 63..=96 {
                    p.y = y;
                    let (id, meta) = match y {
                        63 if r <= 6 => (7, 0),
                        64 if r == 0 || r > 6 => (7, 0),
                        64 => (119, 0),
                        65..=67 if r == 0 => (7, 0),
                        66 if r == 1 => (
                            50,
                            match (dx, dz) {
                                (1, 0) => 1,
                                (-1, 0) => 2,
                                (0, 1) => 3,
                                _ => 4,
                            },
                        ),
                        68 if r == 0 => (122, 0),
                        65.. => (0, 0),
                        _ => continue,
                    };
                    if self.block(p) != (u16::from(id), meta) {
                        changes.push(Change::new(p, id, meta));
                    }
                }
            }
        }
        effects.remove_entity = Some((key, index));
        let updates = self.commit_blocks(&changes, effects)?;
        self.reacting_mobs.remove(&mob.id);
        if super::mob_list(&self.columns[&key].level).next().is_none() {
            self.mob_columns.remove(&key);
        }
        events.packets.extend(updates.changes);
        events.records.extend(updates.records);
        Ok(())
    }
}
