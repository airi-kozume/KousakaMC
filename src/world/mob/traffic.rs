//! Vehicle contacts use the same living body dimensions as mob movement.
use super::World;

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
}
