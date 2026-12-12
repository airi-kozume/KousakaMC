//! A player hit alerts nearby zombie pigmen even behind walls.
use super::{Coord, Mob, World, mob_list};
use crate::world::Chunk;
use anyhow::Result;
use fastnbt::Value;
use std::collections::BTreeMap;

impl World {
    pub(super) fn save_pigman_hit(
        &mut self,
        key: Coord,
        hit: Chunk,
        victim: &Mob,
        player: &str,
    ) -> Result<()> {
        // Include the victim even on a lethal hit. Scan only resident
        // columns and draw in a stable order for reproducible Anger values.
        let mut staged = BTreeMap::from([(key, hit)]);
        let mut neighbors: Vec<_> = self
            .mob_columns
            .iter()
            .copied()
            .filter(|k| k.0.abs_diff(key.0) <= 3 && k.1.abs_diff(key.1) <= 3)
            .collect();
        neighbors.sort_unstable();
        for other in neighbors {
            let original = &self.columns[&other];
            for (index, _, member) in mob_list(&original.level) {
                if member.kind != 57 || member.health <= 0 || !within_call(victim, &member) {
                    continue;
                }
                let chunk = staged.entry(other).or_insert_with(|| original.clone());
                let Value::Compound(tag) = &mut chunk.level.entities()?[index] else {
                    unreachable!()
                };
                let anger = 400 + self.pasture_rng.next(400) as i16;
                tag.insert("Anger".into(), Value::Short(anger));
                tag.insert("KousakaOpponent".into(), Value::String(player.to_owned()));
            }
        }
        self.save_batch(staged.values())?;
        self.columns.extend(staged);
        Ok(())
    }
}

fn within_call(victim: &Mob, member: &Mob) -> bool {
    let a = victim.half_size();
    let b = member.half_size();
    (0..3).all(|i| (member.pos[i] - victim.pos[i]).abs() < 32. + a[i] + b[i])
}
