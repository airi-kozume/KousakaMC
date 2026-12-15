use super::{Event, Game, Item, PlayerState, Pose, View};
use anyhow::Result;
use std::collections::HashMap;

pub(super) async fn drop_item(
    game: &Game,
    pose: Pose,
    name: &str,
    inv: &PlayerState,
    item: Item,
) -> Result<()> {
    let world = game.world.clone();
    let key = name.to_ascii_lowercase();
    let edited = inv.clone();
    tokio::task::spawn_blocking(move || world.lock().unwrap().drop_item(&pose, &key, &edited, item))
        .await?
}

pub(super) async fn release_grid(
    game: &Game,
    pose: Pose,
    name: &str,
    inventory: &mut PlayerState,
) -> Result<()> {
    if !inventory.drop_cursor_on_close
        && inventory.enchant_item.is_none()
        && inventory.bench.iter().all(Option::is_none)
    {
        return Ok(());
    }
    let world = game.world.clone();
    let key = name.to_ascii_lowercase();
    let mut state = inventory.clone();
    *inventory = tokio::task::spawn_blocking(move || {
        world
            .lock()
            .unwrap()
            .release_grid(&pose, &key, &mut state)?;
        Ok::<_, anyhow::Error>(state)
    })
    .await??;
    Ok(())
}

#[derive(Default)]
pub(super) struct GroundView {
    seen: HashMap<i32, (i8, [i32; 3])>,
}

impl GroundView {
    pub async fn update(
        &mut self,
        game: &Game,
        name: &str,
        actor: i32,
        pose: Pose,
        view: &View,
        inventory: &mut PlayerState,
    ) -> Result<Option<(Vec<u8>, bool)>> {
        // Reproduce a subscriber missing a polling interval while the
        // collector continues receiving normal ground updates.
        #[cfg(test)]
        if game
            .paused_ground_viewer
            .load(std::sync::atomic::Ordering::Relaxed)
            == actor
        {
            return Ok(None);
        }
        // A dead player still sees the launch of the dropped inventory.
        // Neither items, loose XP nor arrows can be reclaimed until respawn.
        let alive = inventory.life.health > 0;
        if self.seen.is_empty()
            && let Ok(world) = game.world.try_lock()
            && !world.has_drop_launches(actor)
            && !world.has_visible_drops(view)
            && (!alive || !world.has_lodged_arrow(&pose))
        {
            return Ok(None);
        }
        let world = game.world.clone();
        let events = game.events.clone();
        let key = name.to_ascii_lowercase();
        let view = view.clone();
        let previous = self.seen.clone();
        let mut inv = inventory.clone();
        let (seen, packet, changed, inv) = tokio::task::spawn_blocking(move || {
            let mut w = world.lock().unwrap();
            let mut packet = Vec::new();
            let mut changed = false;
            let mut seen = HashMap::new();
            if alive {
                for (col, data) in w.collect_arrows(actor, &key, &pose, &mut inv)? {
                    changed = true;
                    w.revision += 1;
                    let _ = events.send(Event {
                        exclude: Some(actor),
                        only: None,
                        column: Some((col, w.revision)),
                        data: data.clone().into(),
                    });
                    packet.extend(data);
                }
            }
            let launches = w.take_drop_launches(actor);
            let mut collected_xp = false;
            for item in w.visible_drops(&view) {
                let old = previous.get(&item.id);
                if alive
                    && old.is_some()
                    && (!item.is_orb() || !collected_xp)
                    && w.pickup(&item, &pose, &key, &mut inv)?
                {
                    changed = true;
                    if item.is_orb() {
                        collected_xp = true;
                        packet.extend(inv.life.xp.packet());
                    }
                    w.revision += 1;
                    // Send a pending spawn only to observers who have not
                    // polled yet, ahead of the shared collection animation.
                    let column = Some((item.column(), w.revision));
                    for (viewer, spawn) in w.pending_pickup_spawns(item.id) {
                        let _ = events.send(Event {
                            exclude: None,
                            only: Some(viewer),
                            column,
                            data: spawn.into(),
                        });
                    }
                    let mut collect = vec![0x16];
                    collect.extend(item.id.to_be_bytes());
                    collect.extend(actor.to_be_bytes());
                    let _ = events.send(Event {
                        exclude: Some(actor),
                        only: None,
                        column,
                        data: collect.clone().into(),
                    });
                    packet.extend(collect);
                    continue;
                }
                if old.map(|v| v.0) != Some(item.count()) {
                    if old.is_some() {
                        packet.push(0x1d);
                        packet.extend(item.id.to_be_bytes());
                    }
                    if let Some(launch) =
                        launches.get(&item.id).map(|entry| &entry.item).filter(|l| {
                            old.is_none()
                                && view.contains_key(&l.column())
                                && l.count() == item.count()
                        })
                    {
                        packet.extend(launch.spawn());
                        if launch.fixed() != item.fixed() {
                            packet.extend(item.movement());
                        }
                    } else {
                        packet.extend(item.spawn());
                    }
                } else if old.map(|v| v.1) != Some(item.fixed()) {
                    packet.extend(item.movement());
                }
                seen.insert(item.id, (item.count(), item.fixed()));
            }
            for (id, launch) in launches {
                if launch.destroyed && view.contains_key(&launch.item.column()) {
                    packet.extend(launch.item.spawn());
                    packet.push(0x1d);
                    packet.extend(id.to_be_bytes());
                }
            }
            for &id in previous.keys().filter(|id| !seen.contains_key(id)) {
                packet.push(0x1d);
                packet.extend(id.to_be_bytes());
            }
            Ok::<_, anyhow::Error>((seen, packet, changed, inv))
        })
        .await??;
        self.seen = seen;
        if changed {
            *inventory = inv;
        }
        Ok(Some((packet, changed)))
    }
}
