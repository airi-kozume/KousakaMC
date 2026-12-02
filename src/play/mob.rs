use super::{Event, Game, Pose, View, life::melee_damage};
use anyhow::Result;
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct MobView {
    seen: HashMap<i32, ([i32; 3], u8)>,
}
impl MobView {
    pub async fn update(&mut self, game: &Game, view: &View) -> Result<Vec<u8>> {
        if self.seen.is_empty()
            && let Ok(world) = game.world.try_lock()
            && !world.has_mobs(view)
        {
            return Ok(vec![]);
        }
        let world = game.world.clone();
        let view = view.clone();
        let mobs = tokio::task::spawn_blocking(move || world.lock().unwrap().mobs(&view)).await?;
        let mut next = HashMap::new();
        let mut out = Vec::new();
        for mob in mobs {
            let current = mob.fixed();
            match self.seen.get(&mob.id) {
                None => out.extend(mob.spawn()),
                Some(old) if old != &current => out.extend(mob.movement()),
                _ => {}
            }
            next.insert(mob.id, current);
        }
        for id in self.seen.keys().filter(|id| !next.contains_key(id)) {
            out.push(0x1d);
            out.extend(id.to_be_bytes());
        }
        self.seen = next;
        Ok(out)
    }
}
pub(super) async fn attack(game: &Game, pose: Pose, id: i32, held: i16) -> Result<bool> {
    let world = game.world.clone();
    let events = game.events.clone();
    tokio::task::spawn_blocking(move || {
        let mut w = world.lock().unwrap();
        if let Some((key, status)) = w.hurt_mob(id, pose, melee_damage(held))? {
            let mut out = vec![0x26];
            out.extend(id.to_be_bytes());
            out.push(status);
            let _ = events.send(Event {
                exclude: None,
                only: None,
                column: Some((key, w.revision)),
                data: out.into(),
            });
            return Ok(true);
        }
        Ok(false)
    })
    .await?
}
