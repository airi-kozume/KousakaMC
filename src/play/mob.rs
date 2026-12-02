use super::{Event, Game, Pose, View, life::melee_damage};
use anyhow::Result;
use std::collections::HashMap;

struct SeenMob {
    position: [i32; 3],
    look: [u8; 2],
    head: u8,
    state: (bool, bool, u8),
}

#[derive(Default)]
pub(super) struct MobView {
    seen: HashMap<i32, SeenMob>,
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
        let eyes = game
            .avatars
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, p)| p.alive)
            .map(|(&id, p)| {
                let [x, y, z] = p.pose.pos;
                (id, [x, y + super::EYE_HEIGHT, z])
            })
            .collect();
        let mobs =
            tokio::task::spawn_blocking(move || world.lock().unwrap().mobs(&view, eyes)).await?;
        let mut next = HashMap::new();
        let mut out = Vec::new();
        for mob in mobs {
            let (position, look) = mob.fixed();
            let current = SeenMob {
                position,
                look,
                head: mob.head_angle(),
                state: mob.state(),
            };
            match self.seen.get(&mob.id) {
                None => out.extend(mob.spawn()),
                Some(old) => {
                    let moved = old.position != position;
                    if moved || old.look != look {
                        out.extend(mob.movement(moved));
                    }
                    if old.head != current.head {
                        out.extend(mob.head_look());
                    }
                    if old.state != current.state {
                        out.extend(mob.metadata());
                    }
                }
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
pub(super) async fn attack(
    game: &Game,
    pose: Pose,
    name: &str,
    id: i32,
    held: i16,
) -> Result<bool> {
    let world = game.world.clone();
    let events = game.events.clone();
    let name = name.to_owned();
    tokio::task::spawn_blocking(move || {
        let mut w = world.lock().unwrap();
        if let Some((key, out)) = w.hurt_mob(id, pose, &name, melee_damage(held))? {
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
