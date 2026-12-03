use super::{BTreeMap, Context, Mob, Result, Value, World, mob_list};

impl World {
    pub(in crate::world) fn strike_livestock_and_creepers(&mut self, pos: [i32; 3]) -> Result<()> {
        let [x, y, z] = pos.map(f64::from);
        let mut staged = BTreeMap::new();
        let mut replacements = Vec::new();
        for cx in (pos[0] - 4).div_euclid(16)..=(pos[0] + 4).div_euclid(16) {
            for cz in (pos[2] - 4).div_euclid(16)..=(pos[2] + 4).div_euclid(16) {
                let key = (cx, cz);
                if !self.load(key)? || !self.mob_columns.contains(&key) {
                    continue;
                }
                let targets: Vec<_> = mob_list(&self.columns[&key].level)
                    .filter(|(_, _, mob)| {
                        if mob.health <= 0 || !matches!(mob.kind, 90 | 50) {
                            return false;
                        }
                        let [w, h, d] = mob.half_size();
                        (mob.pos[0] - x).abs() < 3. + w
                            && (mob.pos[2] - z).abs() < 3. + d
                            && mob.pos[1] < y + 9.
                            && mob.pos[1] + 2. * h > y - 3.
                            && (mob.kind == 90 || mob.variant == 0)
                    })
                    .map(|(index, _, mob)| (index, mob))
                    .collect();
                if targets.is_empty() {
                    continue;
                }
                let mut chunk = self.columns[&key].clone();
                let entities = chunk.level.entities()?;
                for (index, mob) in targets {
                    let Value::Compound(entity) = &mut entities[index] else {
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
                staged.insert(key, chunk);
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
        Ok(())
    }
}
