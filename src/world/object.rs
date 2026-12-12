//! Tracking and native storage shared by moving world objects.
use super::{Column, Coord, MobEvents, Tags, World};
use anyhow::{Context, Result, ensure};
use fastnbt::Value;
use std::collections::HashMap;

pub(super) fn column(p: [f64; 3]) -> Coord {
    (
        (p[0].floor() as i32).div_euclid(16),
        (p[2].floor() as i32).div_euclid(16),
    )
}

pub(super) fn record(col: &Column, id: i32) -> Option<usize> {
    let Value::List(rows) = col.extra.get("Entities")? else {
        return None;
    };
    rows.iter().position(
        |v| matches!(v,Value::Compound(t) if t.get("KousakaRuntimeId")==Some(&Value::Int(id))),
    )
}
pub(super) struct MovingObject {
    pub id: i32,
    pub kind: u8,
    pub pos: [f64; 3],
    pub motion: [f64; 3],
    pub yaw: u8,
}
pub(super) type ObjectViewers = HashMap<i32, ([i32; 3], u8)>;
impl MovingObject {
    pub fn track(
        &self,
        world: &World,
        viewers: &mut ObjectViewers,
        out: &mut MobEvents,
        minimum: Option<i32>,
        end: bool,
        initial_metadata: &[u8],
    ) {
        let (cx, cz) = column(self.pos);
        let sees = |viewer: &i32| {
            !end && world
                .subscriptions
                .get(viewer)
                .is_some_and(|&((x, z), r)| (cx - x).abs() <= r && (cz - z).abs() <= r)
        };
        viewers.retain(|viewer, _| {
            if sees(viewer) {
                return true;
            }
            let mut packet = vec![0x1d];
            packet.extend(self.id.to_be_bytes());
            out.targeted.push((*viewer, packet));
            false
        });
        let pos = self.pos.map(|n| (n * 32.).floor() as i32);
        for viewer in world.subscriptions.keys().filter(|id| sees(id)) {
            use std::collections::hash_map::Entry;
            let mut pkt = Vec::new();
            match viewers.entry(*viewer) {
                Entry::Vacant(v) => {
                    pkt.push(0x17);
                    pkt.extend(self.id.to_be_bytes());
                    pkt.push(self.kind);
                    for n in pos {
                        pkt.extend(n.to_be_bytes());
                    }
                    pkt.extend(0i32.to_be_bytes());
                    pkt.extend_from_slice(initial_metadata);
                    // Protocol 29's object spawn has no rotation field.
                    if self.yaw != 0 {
                        pkt.push(0x20);
                        pkt.extend(self.id.to_be_bytes());
                        pkt.extend([self.yaw, 0]);
                    }
                    v.insert((pos, self.yaw));
                }
                Entry::Occupied(mut v) => {
                    let Some(minimum) = minimum else {
                        continue;
                    };
                    let (last_pos, last_yaw) = v.get_mut();
                    let delta: [i32; 3] = std::array::from_fn(|i| pos[i] - last_pos[i]);
                    let moved = delta.iter().any(|n| n.abs() >= minimum);
                    // The original sends position alone while a boat's accumulated
                    // heading change stays below four protocol angle units.
                    let turned = if self.kind == 1 {
                        (self.yaw.wrapping_sub(*last_yaw) as i8).unsigned_abs() >= 4
                    } else {
                        self.yaw != *last_yaw
                    };
                    let packet = match (moved, turned) {
                        (false, false) => continue,
                        (false, true) => 0x20,
                        (true, _) if delta.iter().any(|&n| i8::try_from(n).is_err()) => 0x22,
                        (true, true) => 0x21,
                        (true, false) => 0x1f,
                    };
                    pkt.push(packet);
                    pkt.extend(self.id.to_be_bytes());
                    if packet == 0x22 {
                        for n in pos {
                            pkt.extend(n.to_be_bytes());
                        }
                    } else if moved {
                        pkt.extend(delta.map(|v| v as i8 as u8));
                    }
                    if moved {
                        *last_pos = pos;
                    }
                    if turned || packet == 0x22 {
                        pkt.extend([self.yaw, 0]);
                        *last_yaw = self.yaw;
                    }
                }
            }
            pkt.extend(crate::protocol::velocity(self.id, self.motion));
            out.targeted.push((*viewer, pkt));
        }
    }
}
impl World {
    pub(super) fn store_object(
        &mut self,
        old: Coord,
        dest: Coord,
        index: usize,
        update: impl FnOnce(&mut Tags),
    ) -> Result<()> {
        if dest == old {
            let row = self
                .columns
                .get_mut(&old)
                .context("missing object column")?
                .level
                .entities()?
                .get_mut(index);
            let Some(Value::Compound(tag)) = row else {
                anyhow::bail!("invalid object record");
            };
            update(tag);
            self.dirty_timers.insert(old);
        } else {
            ensure!(self.load(dest)?, "missing object destination");
            let mut from = self.columns[&old].clone();
            let mut to = self.columns[&dest].clone();
            let Value::Compound(mut tag) = from.level.entities()?.remove(index) else {
                anyhow::bail!("invalid object record");
            };
            update(&mut tag);
            to.level.entities()?.push(Value::Compound(tag));
            self.save_batch([&from, &to])?;
            self.entity_removed(old, index);
            self.columns.extend([(old, from), (dest, to)]);
        }
        Ok(())
    }
}
