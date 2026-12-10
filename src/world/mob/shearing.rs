//! A shorn mooshroom becomes a new ordinary cow; the five mushrooms share its save commit.
use super::{Context, Coord, Item, Mob, Result, Value, World};
use crate::world::random;

impl World {
    pub(super) fn shear_mooshroom(&mut self, key: Coord, index: usize, old: &Mob) -> Result<bool> {
        if old.age < 0 {
            return Ok(false);
        }
        let mut cow = self.egg_record(92, old.pos).context("cow species")?;
        cow.insert("Health".into(), Value::Short(old.health as i16));
        cow.insert("InLove".into(), Value::Int(0));
        let mut chunk = self.columns[&key].clone();
        let Value::Compound(previous) = &mut chunk.level.entities()?[index] else {
            unreachable!()
        };
        if let Some(rotation) = previous.get("Rotation") {
            cow.insert("Rotation".into(), rotation.clone());
        }
        let newborn = Mob::from_tag(&cow).context("replacement cow")?;
        *previous = cow;
        let item = Item::new(40, 1, 0);
        let [x, y, z] = old.pos;
        let pos = [x, y + 2. * old.half_size()[1], z];
        let mut rng = random::Draw(random::seed()?);
        let mut drops = Vec::new();
        for _ in 0..5 {
            let motion = rng.item_toss();
            let index = chunk.level.append_drop(pos, &item, 10, motion)?;
            drops.push((index, motion));
        }
        self.save_batch([&chunk])?;
        self.columns.insert(key, chunk);
        self.reacting_mobs.remove(&old.id);
        self.mob_targets.remove(&old.id);
        self.mating_since.remove(&old.id);
        self.record_birth(key, newborn);
        for (index, motion) in drops {
            self.register_drop(key, index, pos, item.clone(), 10, motion);
        }
        self.revision += 1;
        Ok(true)
    }
}
