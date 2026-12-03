use super::{BTreeMap, Context, Mob, MobEvents, MobPlayer, Result, Value, World, mob_list};
use crate::play::{Cause, Hit};

fn reaches([x, y, z]: [i32; 3], feet: [f64; 3], [w, h, d]: [f64; 3]) -> bool {
    (feet[0] - f64::from(x)).abs() < 3. + w
        && (feet[2] - f64::from(z)).abs() < 3. + d
        && feet[1] < f64::from(y) + 9.
        && feet[1] + 2. * h > f64::from(y) - 3.
}

impl World {
    pub(in crate::world) fn lightning_contact(
        &mut self,
        pos: [i32; 3],
        players: &[MobPlayer],
        events: &mut MobEvents,
    ) -> Result<()> {
        if !self.creative {
            for player in players
                .iter()
                .filter(|p| reaches(pos, p.pos, [0.3, 0.9, 0.3]))
            {
                events.hits.push((
                    player.id,
                    Hit {
                        receipt: None,
                        damage: Cause::FireContact.hit(5),
                        source: pos.map(f64::from),
                        impulse: Some([0., -0.0784, 0.]),
                        weapon: Default::default(),
                    },
                ));
            }
        }
        let mut staged = BTreeMap::new();
        let mut replacements = Vec::new();
        let mut victims = Vec::new();
        for cx in (pos[0] - 4).div_euclid(16)..=(pos[0] + 4).div_euclid(16) {
            for cz in (pos[2] - 4).div_euclid(16)..=(pos[2] + 4).div_euclid(16) {
                let key = (cx, cz);
                if !self.load(key)? || !self.mob_columns.contains(&key) {
                    continue;
                }
                let targets: Vec<_> = mob_list(&self.columns[&key].level)
                    .filter(|(_, _, mob)| mob.health > 0 && reaches(pos, mob.pos, mob.half_size()))
                    .map(|(index, entity, mob)| {
                        let hurt = entity.get("HurtTime").and_then(Value::as_i64).unwrap_or(0);
                        (index, mob, hurt)
                    })
                    .collect();
                for (index, mob, hurt) in targets {
                    if mob.kind != 90
                        && hurt <= 0
                        && !matches!(mob.kind, 56 | 57 | 61 | 62)
                        && mob.potency(12) == 0
                    {
                        victims.push(mob.id);
                    }
                    if mob.kind != 90 && (mob.kind != 50 || mob.variant != 0) {
                        continue;
                    }
                    let chunk = staged
                        .entry(key)
                        .or_insert_with(|| self.columns[&key].clone());
                    let Value::Compound(entity) = &mut chunk.level.entities()?[index] else {
                        unreachable!()
                    };
                    if mob.kind == 50 {
                        entity.insert("powered".into(), Value::Byte(1));
                    } else {
                        let mut pigman = self.egg_record(57, mob.pos).context("pigman species")?;
                        if let Some(rotation) = entity.get("Rotation") {
                            pigman.insert("Rotation".into(), rotation.clone());
                        }
                        pigman.insert("Anger".into(), Value::Short(0));
                        let birth = Mob::from_tag(&pigman).context("new pigman")?;
                        *entity = pigman;
                        replacements.push((key, mob.id, birth));
                    }
                }
            }
        }
        if !staged.is_empty() {
            self.save_batch(staged.values())?;
            self.columns.extend(staged);
            for (key, old, birth) in replacements {
                self.reacting_mobs.remove(&old);
                self.mob_targets.remove(&old);
                self.record_birth(key, birth);
            }
            self.revision += 1;
        }
        for id in victims {
            if let Some((key, index, mob)) = self.locate_mob(id)
                && let Some(packet) =
                    self.damage_mob(key, index, &mob, 5, None, Default::default())?
            {
                events.packets.push(packet);
            }
        }
        Ok(())
    }
}
