use super::{Event, Game, Pose, View};
use crate::world::Mob;
use anyhow::Result;
use std::collections::{HashMap, HashSet, hash_map::Entry};

struct SeenMob {
    position: [i32; 3],
    look: [u8; 2],
    head: u8,
    state: (bool, bool, u8, i32, i32, i32),
    motion: Option<[f64; 3]>,
}

impl From<&Mob> for SeenMob {
    fn from(mob: &Mob) -> Self {
        let (position, look) = mob.fixed();
        Self {
            position,
            look,
            head: mob.head_angle(),
            state: mob.state(),
            motion: mob.tracked_motion,
        }
    }
}

impl SeenMob {
    fn write_movement(&self, id: i32, old: &Self, out: &mut Vec<u8>) {
        let moved = self.position != old.position;
        let turned = self.look != old.look;
        if !moved && !turned {
            return;
        }
        let delta: [i32; 3] =
            std::array::from_fn(|i| self.position[i].saturating_sub(old.position[i]));
        let packet = if !moved {
            0x20
        } else if delta.iter().any(|&n| i8::try_from(n).is_err()) {
            0x22
        } else if turned {
            0x21
        } else {
            0x1f
        };
        out.push(packet);
        out.extend(id.to_be_bytes());
        match packet {
            0x22 => {
                for n in self.position {
                    out.extend(n.to_be_bytes());
                }
            }
            0x1f | 0x21 => out.extend(delta.map(|n| n as i8 as u8)),
            _ => {}
        }
        if packet != 0x1f {
            out.extend(self.look);
        }
    }
}

#[derive(Default)]
pub(super) struct MobView {
    seen: HashMap<i32, SeenMob>,
    stationary: HashSet<i32>,
}
impl MobView {
    pub async fn update(&mut self, game: &Game, view: &View, viewer: i32) -> Result<Vec<u8>> {
        if self.seen.is_empty()
            && self.stationary.is_empty()
            && let Ok(mut world) = game.world.try_lock()
            && game.difficulty != 0
            && !world.has_mobs(view)
            && world.visible_crystals(view).next().is_none()
            && world.visible_paintings(view).next().is_none()
        {
            world.take_mob_births(viewer);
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
        let (mobs, births, crystals, paintings) = tokio::task::spawn_blocking(move || {
            let mut world = world.lock().unwrap();
            (
                world.mobs(&view, eyes),
                world.take_mob_births(viewer),
                world.visible_crystals(&view).collect::<Vec<_>>(),
                world.visible_paintings(&view).collect::<Vec<_>>(),
            )
        })
        .await?;
        let mut next = HashMap::new();
        let mut out = Vec::new();
        let present = crystals
            .iter()
            .map(|c| c.id)
            .chain(paintings.iter().map(|p| p.id))
            .collect();
        for id in self.stationary.difference(&present) {
            out.push(0x1d);
            out.extend(id.to_be_bytes());
        }
        for c in crystals {
            if !self.stationary.contains(&c.id) {
                out.extend(c.packet());
            }
        }
        for p in paintings {
            if !self.stationary.contains(&p.id) {
                out.extend(p.packet());
            }
        }
        self.stationary = present;
        for mob in mobs {
            if let Entry::Vacant(entry) = self.seen.entry(mob.id)
                && let Some(birth) = births.get(&mob.id)
            {
                out.extend(birth.spawn());
                entry.insert(SeenMob::from(birth));
            }
            let current = SeenMob::from(&mob);
            match self.seen.get(&mob.id) {
                None => {
                    out.extend(mob.spawn());
                    if let Some(motion) = current.motion {
                        out.extend(crate::protocol::velocity(mob.id, motion));
                    }
                }
                Some(old) => {
                    // Launch sets Motion before the first physics step. At the same position
                    // the client is still interpolating to its last grounded sample.
                    let awaiting_takeoff = old.position[1] == current.position[1]
                        && current.motion.is_some_and(|v| v[1] > 0.)
                        && old.motion.is_none_or(|v| v[1] <= 0.);
                    if old.motion != current.motion && !awaiting_takeoff {
                        out.extend(crate::protocol::velocity(
                            mob.id,
                            current.motion.unwrap_or([0.; 3]),
                        ));
                    }
                    current.write_movement(mob.id, old, &mut out);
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
        // Peaceful may discard a hostile egg spawn before either player's
        // next snapshot. Both packets are still visible on the original.
        if game.difficulty == 0 {
            for (id, birth) in births {
                if matches!(birth.kind, 50..=62)
                    && !next.contains_key(&id)
                    && !self.seen.contains_key(&id)
                {
                    out.extend(birth.spawn());
                    out.push(0x1d);
                    out.extend(id.to_be_bytes());
                }
            }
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
    strike: super::MeleeStrike,
) -> Result<bool> {
    let world = game.world.clone();
    let events = game.events.clone();
    let name = name.to_owned();
    tokio::task::spawn_blocking(move || {
        let mut w = world.lock().unwrap();
        if let Some((key, out)) = w.hurt_mob(id, pose, &name, strike)? {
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

#[cfg(test)]
mod tests {
    use super::SeenMob;

    #[test]
    fn relative_steps_use_signed_bytes_and_teleports_establish_the_next_baseline() {
        let seen = |position, look| SeenMob {
            position,
            look,
            head: 0,
            state: (false, false, 0, 0, 0, 0),
            motion: None,
        };
        let mut old = seen([-32, 128, 0], [0; 2]);
        for (pos, look, opcode, body) in [
            ([-160, 128, 127], [0, 0], 0x1f, vec![128, 0, 127]),
            ([-33, 128, -1], [6, 7], 0x21, vec![127, 0, 128, 6, 7]),
            ([-33, 128, -1], [8, 9], 0x20, vec![8, 9]),
            ([95, 128, -1], [8, 9], 0x22, vec![]),
            ([96, 128, -1], [8, 9], 0x1f, vec![1, 0, 0]),
            ([-33, 128, -1], [8, 9], 0x22, vec![]),
        ] {
            let next = seen(pos, look);
            let mut packet = vec![];
            next.write_movement(42, &old, &mut packet);
            assert_eq!(&packet[..5], &[opcode, 0, 0, 0, 42]);
            if opcode == 0x22 {
                let mut absolute: Vec<_> = pos.into_iter().flat_map(i32::to_be_bytes).collect();
                absolute.extend(look);
                assert_eq!(packet[5..], absolute);
            } else {
                assert_eq!(packet[5..], body);
            }
            old = next;
        }
        let mut idle = vec![];
        old.write_movement(42, &old, &mut idle);
        assert!(idle.is_empty());
    }
}
