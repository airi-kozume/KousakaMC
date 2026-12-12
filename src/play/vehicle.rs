//! The seated client follows its vehicle locally. Other clients track the rider as a player.
use super::{Event, Game, Pose};
use crate::inventory::PlayerState;
use crate::world::{VehicleExit, World};
use anyhow::Result;

fn attach(player: i32, vehicle: Option<i32>) -> Vec<u8> {
    let mut pkt = vec![0x27];
    pkt.extend(player.to_be_bytes());
    pkt.extend(vehicle.unwrap_or(-1).to_be_bytes());
    pkt
}

impl Game {
    pub(super) async fn tend_engine(
        &self,
        target: i32,
        pose: Pose,
        name: &str,
        inventory: &mut PlayerState,
        slot: usize,
    ) -> Result<bool> {
        let world = self.world.clone();
        let key = name.to_ascii_lowercase();
        let mut state = inventory.clone();
        let result = tokio::task::spawn_blocking(move || {
            let handled = world
                .lock()
                .unwrap()
                .tend_engine(target, pose, &key, &mut state, slot)?;
            Ok::<_, anyhow::Error>(handled.then_some(state))
        })
        .await??;
        if let Some(state) = result {
            *inventory = state;
            Ok(true)
        } else {
            Ok(false)
        }
    }
    pub(super) fn use_vehicle(&self, player: i32, target: i32) -> Vec<u8> {
        let mut world = self.world.lock().unwrap();
        let mut avatars = self.avatars.lock().unwrap();
        let Some(av) = avatars
            .get_mut(&player)
            .filter(|a| a.alive && a.bed.is_none())
        else {
            return Vec::new();
        };
        let old = av.pose;
        let seat = if let Some(current) = av.riding {
            if target != current {
                return Vec::new();
            }
            let Some(exit) = world.leave_vehicle(current, player) else {
                return Vec::new();
            };
            av.pose.pos = exit;
            None
        } else {
            let Some(seated) = world.board_vehicle(target, player, av.pose.pos) else {
                return Vec::new();
            };
            av.pose.pos = seated;
            Some(target)
        };
        av.riding = seat;
        av.moved = true;
        av.shifted.send_replace(());
        let correction = if seat.is_some() { old } else { av.pose };
        drop(avatars);
        let mut pkt = attach(player, seat);
        if let Some(flags) = self.set_flag(player, 4, seat.is_some()) {
            pkt.extend(flags);
        }
        pkt.extend(correction.correction());
        pkt
    }

    pub(super) fn advance_riders(
        &self,
        world: &mut World,
        mut exits: std::collections::HashMap<i32, VehicleExit>,
    ) {
        let mut detached = Vec::new();
        let mut avatars = self.avatars.lock().unwrap();
        for (&id, av) in avatars.iter_mut() {
            let Some(vehicle) = av.riding else {
                continue;
            };
            if av.alive
                && let Some(pos) = world.occupied_vehicle(vehicle, id)
            {
                if av.pose.pos != pos {
                    av.pose.pos = pos;
                    av.moved = true;
                    av.shifted.send_replace(());
                }
            } else {
                let exit = exits
                    .remove(&vehicle)
                    .or_else(|| world.leave_vehicle(vehicle, id).map(VehicleExit::Dismount));
                av.riding = None;
                let impact = matches!(exit, Some(VehicleExit::HullImpact(_)));
                if av.alive {
                    match exit {
                        Some(VehicleExit::Dismount(pos) | VehicleExit::HullImpact(pos)) => {
                            av.pose.pos = pos
                        }
                        None => av.pose.pos[1] += 1.15,
                    }
                    av.moved = true;
                    av.shifted.send_replace(());
                }
                detached.push((id, av.pose, av.alive, impact));
            }
        }
        drop(avatars);
        for (id, pose, alive, impact) in detached {
            // In a crash the client leaves the seat when the hull disappears.
            // Explicit dismount and correction packets accompany other exits.
            let mut data = if impact { Vec::new() } else { attach(id, None) };
            if let Some(flags) = self.set_flag(id, 4, false) {
                data.extend(flags);
            }
            if alive && !impact {
                data.extend(pose.correction());
            }
            if data.is_empty() {
                continue;
            }
            let _ = self.events.send(Event {
                exclude: None,
                only: Some(id),
                column: None,
                data: data.into(),
            });
        }
    }

    pub(super) fn leave_riding_session(&self, player: i32) {
        let mut world = self.world.lock().unwrap();
        let mut avatars = self.avatars.lock().unwrap();
        if let Some(av) = avatars.get_mut(&player)
            && let Some(vehicle) = av.riding.take()
            && let Some(pos) = world.leave_vehicle(vehicle, player)
        {
            av.pose.pos = pos;
        }
    }
    pub(super) fn rider_look(&self, id: i32, look: Option<[f32; 2]>) -> Option<(Pose, i32)> {
        let mut avatars = self.avatars.lock().unwrap();
        let av = avatars.get_mut(&id)?;
        let vehicle = av.riding?;
        if let Some(look) = look
            && look.iter().all(|n| n.is_finite())
            && look != av.pose.look
        {
            av.pose.look = look;
            av.moved = true;
        }
        Some((av.pose, vehicle))
    }
}
