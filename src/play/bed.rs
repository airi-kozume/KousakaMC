//! Sleeping is shared by the Overworld. Its occupancy and morning clock are visible to peers.
use super::{BlockPos, Event, Game, Pose, World, message};
use anyhow::Result;
use std::sync::{Arc, atomic::Ordering};

#[derive(Clone, Copy)]
pub(super) struct Sleeper {
    head: BlockPos,
    tick: i64,
    previous: Pose,
}
impl Sleeper {
    pub(super) fn packet(self, id: i32) -> Vec<u8> {
        let mut data = vec![0x11];
        data.extend(id.to_be_bytes());
        data.push(0);
        data.extend(self.head.x.to_be_bytes());
        data.push(self.head.y);
        data.extend(self.head.z.to_be_bytes());
        data
    }
}
fn night(time: i64) -> bool {
    (12542..23460).contains(&time.rem_euclid(24000))
}
impl Game {
    fn occupy(&self, world: &mut World, head: BlockPos, occupied: bool) -> Result<()> {
        for (key, data) in world.occupy_bed(head, occupied)?.changes {
            let _ = self.events.send(Event {
                exclude: None,
                only: None,
                column: Some((key, world.revision)),
                data: data.into(),
            });
        }
        Ok(())
    }
    pub(super) async fn use_bed(
        self: &Arc<Self>,
        id: i32,
        p: BlockPos,
        pose: Pose,
    ) -> Result<(Option<Pose>, Vec<u8>)> {
        let game = self.clone();
        tokio::task::spawn_blocking(move || {
            let mut world = game.world.lock().unwrap();
            let Some((head, dir)) = world.bed_head(p)? else {
                return Ok((None, vec![]));
            };
            if world.dimension != crate::world::Dimension::Overworld {
                let blast = head
                    .adjacent([3, 4, 2, 5][usize::from(dir)])
                    .unwrap_or(head);
                let center = [
                    f64::from(blast.x) + 0.5,
                    f64::from(blast.y) + 0.5,
                    f64::from(blast.z) + 0.5,
                ];
                let mut effects = crate::world::MobEvents::default();
                world.explode(center, 5., None, &game.living_players(), &mut effects)?;
                game.mob_events(&mut world, effects);
                return Ok((None, Vec::new()));
            }
            let mut avatars = game.avatars.lock().unwrap();
            let why = if avatars
                .values()
                .any(|a| a.bed.is_some_and(|b| b.head == head))
            {
                Some("This bed is occupied")
            } else if !night(game.age.load(Ordering::Relaxed)) && !world.weather.storm() {
                Some("You can only sleep at night")
            } else if (pose.pos[0] - head.x as f64).abs() > 3.
                || (pose.pos[2] - head.z as f64).abs() > 3.
                || (pose.pos[1] - f64::from(head.y)).abs() > 2.
            {
                Some("You may not rest now, the bed is too far away")
            } else if world.loaded_mobs().any(|m| {
                m.kind < 90
                    && (m.pos[0] - head.x as f64).abs() < 8.
                    && (m.pos[2] - head.z as f64).abs() < 8.
                    && (m.pos[1] - f64::from(head.y)).abs() < 5.
            }) {
                Some("You may not rest now, there are monsters nearby")
            } else {
                None
            };
            if let Some(reason) = why {
                return Ok((None, message(3, reason)));
            }
            let sleeper = Sleeper {
                head,
                tick: game.ticks.load(Ordering::Relaxed),
                previous: pose,
            };
            let (x, z) = [(0.5, 0.9), (0.1, 0.5), (0.5, 0.1), (0.9, 0.5)][dir as usize];
            let next = Pose {
                pos: [
                    head.x as f64 + x,
                    f64::from(head.y) + 0.9375,
                    head.z as f64 + z,
                ],
                ..pose
            };
            game.occupy(&mut world, head, true)?;
            let a = avatars.get_mut(&id).unwrap();
            a.bed = Some(sleeper);
            a.moved = false;
            a.pose = next;
            drop(avatars);
            let mut packet = sleeper.packet(id);
            game.player_event(id, packet.clone());
            packet.extend(next.correction());
            Ok((Some(next), packet))
        })
        .await?
    }
    pub(super) async fn wake(
        self: &Arc<Self>,
        id: i32,
        forced: bool,
    ) -> Result<Option<(Pose, Option<BlockPos>, Vec<u8>)>> {
        if self
            .avatars
            .lock()
            .unwrap()
            .get(&id)
            .is_none_or(|a| a.bed.is_none())
        {
            return Ok(None);
        }
        let game = self.clone();
        tokio::task::spawn_blocking(move || {
            let mut world = game.world.lock().unwrap();
            let mut avatars = game.avatars.lock().unwrap();
            let Some(bed) = avatars.get(&id).and_then(|a| a.bed) else {
                return Ok(None);
            };
            let time = game.age.load(Ordering::Relaxed);
            let intact = world.bed_head(bed.head)?.is_some();
            if !forced && (night(time) || world.weather.storm()) && intact {
                let tick = game.ticks.load(Ordering::Relaxed);
                if !avatars
                    .values()
                    .filter(|a| a.alive)
                    .all(|a| a.bed.is_some_and(|b| tick - b.tick >= 100))
                {
                    return Ok(None);
                }
                let dawn = (time.div_euclid(24000) + 1) * 24000;
                game.age.store(dawn, Ordering::Relaxed);
                game.sync_weather(&mut world, tick);
                world.weather.clear();
                let mut packet = vec![4];
                packet.extend(dawn.to_be_bytes());
                game.publish(None, packet);
            }
            game.occupy(&mut world, bed.head, false)?;
            let mut next = bed.previous;
            if let Some(pos) = world.bed_exit(bed.head)? {
                next.pos = pos;
            }
            world.clear_spawn(&mut next)?;
            let a = avatars.get_mut(&id).unwrap();
            a.bed = None;
            a.pose = next;
            a.moved = true;
            drop(avatars);
            let mut packet = crate::protocol::animation(id, 3);
            game.player_event(id, packet.clone());
            packet.extend(next.correction());
            Ok(Some((next, intact.then_some(bed.head), packet)))
        })
        .await?
    }
}
