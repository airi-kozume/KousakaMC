//! Vehicle contacts use the same living body dimensions as mob movement.
use super::{World, combat};
use anyhow::Result;
use fastnbt::Value;

impl World {
    pub(in crate::world) fn traffic_bodies(
        &self,
    ) -> impl Iterator<Item = (i32, [f64; 3], [f64; 3])> + '_ {
        self.loaded_mobs()
            .filter(|m| m.health > 0 && m.kind != 63)
            .map(|m| {
                let half = m.half_size();
                (m.id, [m.pos[0], m.pos[1] + half[1], m.pos[2]], half)
            })
    }

    pub(in crate::world) fn passenger_alive(&self, id: i32) -> bool {
        self.locate_mob(id)
            .is_some_and(|(_, _, mob)| mob.health > 0)
    }
    pub(in crate::world) fn move_cart_passenger(&mut self, id: i32, pos: [f64; 3]) -> Result<()> {
        let Some((key, index, mob)) = self.locate_mob(id) else {
            return Ok(());
        };
        if self.reacting_mobs.remove(&id).is_none() && mob.pos == pos {
            return Ok(());
        }
        let Value::Compound(mut tag) =
            self.columns.get_mut(&key).unwrap().level.entities()?[index].clone()
        else {
            return Ok(());
        };
        tag.insert("Pos".into(), Value::List(pos.map(Value::Double).to_vec()));
        tag.insert("Motion".into(), Value::List(vec![Value::Double(0.); 3]));
        tag.remove("KousakaRecoil");
        self.store_moved_mob(key, index, combat::column(pos), tag)
    }
}
