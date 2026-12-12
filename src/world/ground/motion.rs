//! Toss, gravity and axis-clipped movement for loose items on solid terrain.
use super::{GroundItem, World, column};
use crate::world::BlockPos;
use anyhow::Result;
use fastnbt::Value;

const HALF: f64 = 0.125;

// Contact affects the following move. Newly loaded entities move freely
// on their first step, then lose all momentum on a damped displacement.
pub(in crate::world) fn movement_step(motion: &mut [f64; 3], webbed: bool) -> [f64; 3] {
    if webbed {
        let [x, y, z] = std::mem::take(motion);
        [x / 4., y / 20., z / 4.]
    } else {
        *motion
    }
}

pub(super) fn toss(look: [f32; 2]) -> Result<[f64; 3]> {
    let [yaw, pitch] = look.map(|a| f64::from(a).to_radians());
    let bytes = getrandom::u32()
        .map_err(|_| anyhow::anyhow!("item throw randomness unavailable"))?
        .to_le_bytes();
    let noise = bytes.map(|b| f64::from(b) / 255.);
    let angle = noise[0] * std::f64::consts::TAU;
    Ok([
        -yaw.sin() * pitch.cos() * 0.3 + angle.cos() * noise[1] * 0.02,
        -pitch.sin() * 0.3 + 0.1 + (noise[2] - noise[3]) * 0.1,
        yaw.cos() * pitch.cos() * 0.3 + angle.sin() * noise[1] * 0.02,
    ])
}

pub(in crate::world) fn extent(id: u16, meta: u8) -> Option<(f64, f64)> {
    match id {
        0
        | 6
        | 8..=11
        | 27
        | 28
        | 30
        | 31
        | 32
        | 37..=40
        | 50
        | 51
        | 55
        | 59
        | 63
        | 65
        | 66
        | 68..=70
        | 72
        | 75..=77
        | 83
        | 90
        | 104..=106
        | 115
        | 119 => None,
        92 => Some((0., 7. / 16.)),
        93 | 94 => Some((0., 0.125)),
        44 if meta & 8 != 0 => Some((0.5, 1.)),
        44 => Some((0., 0.5)),
        26 => Some((0., 0.5625)),
        81 => Some((0., 0.9375)),
        78 => Some((0., if meta & 7 < 3 { 0. } else { 0.5 })),
        88 => Some((0., 7. / 8.)),
        120 if meta & 4 == 0 => Some((0., 13. / 16.)),
        96 if meta & 4 == 0 => Some((0., 3. / 16.)),
        107 if meta & 4 != 0 => None,
        85 | 107 | 113 => Some((0., 1.5)),
        111 => Some((0., 1. / 64.)),
        116 => Some((0., 3. / 4.)),
        117 => Some((0., 7. / 8.)),
        // Includes farmland and both sizes of wooden chest.
        _ => Some((0., 1.)),
    }
}

impl World {
    // Find the first blocking face crossed by one side of the moving entity box.
    pub(in crate::world) fn clip_entity(
        &mut self,
        pos: [f64; 3],
        half: [f64; 3],
        axis: usize,
        delta: f64,
    ) -> Result<f64> {
        if delta == 0. {
            return Ok(0.);
        }
        let mut end = pos;
        end[axis] += delta;
        let lo = std::array::from_fn::<_, 3, _>(|i| {
            (pos[i].min(end[i]) - half[i] + 1e-9).floor() as i32
        });
        let hi = std::array::from_fn::<_, 3, _>(|i| {
            (pos[i].max(end[i]) + half[i] - 1e-9).floor() as i32
        });
        let mut allowed = delta;
        for x in lo[0]..=hi[0] {
            for z in lo[2]..=hi[2] {
                let key = (x.div_euclid(16), z.div_euclid(16));
                if !self.columns.contains_key(&key) && !self.load(key)? {
                    return Ok(0.);
                }
                for y in lo[1].max(0)..=hi[1].min(255) {
                    let p = BlockPos { x, y: y as u8, z };
                    if self.any_collision_box(p, |low, high| {
                        if (0..3).any(|i| {
                            i != axis && (pos[i] + half[i] <= low[i] || pos[i] - half[i] >= high[i])
                        }) {
                            return false;
                        }
                        if delta > 0. && pos[axis] + half[axis] <= low[axis] + 1e-9 {
                            allowed = allowed.min((low[axis] - pos[axis] - half[axis]).max(0.));
                        } else if delta < 0. && pos[axis] - half[axis] >= high[axis] - 1e-9 {
                            allowed = allowed.max((high[axis] - pos[axis] + half[axis]).min(0.));
                        }
                        allowed == 0.
                    }) {
                        return Ok(0.);
                    }
                }
            }
        }
        Ok(allowed)
    }

    // Loose stacks occupy a quarter-block box centered on their position.
    // Count a cactus cell even when its inset collision surface stopped us.
    fn item_contact(&self, pos: [f64; 3], id: u16) -> bool {
        self.item_cells(pos).any(|v| v == id)
    }
    fn item_cells(&self, pos: [f64; 3]) -> impl Iterator<Item = u16> + '_ {
        self.contact_cells(pos, HALF)
    }
    pub(in crate::world) fn contact_cells(
        &self,
        pos: [f64; 3],
        half: f64,
    ) -> impl Iterator<Item = u16> + '_ {
        let lo = pos.map(|x| (x - half + 0.001).floor() as i32);
        let hi = pos.map(|x| (x + half - 0.001).ceil() as i32);
        (lo[0]..hi[0]).flat_map(move |x| {
            (lo[2]..hi[2]).flat_map(move |z| {
                (lo[1].max(0)..hi[1].min(256))
                    .map(move |y| self.block(BlockPos { x, y: y as u8, z }).0)
            })
        })
    }

    fn stack_drag(&self, [x, y, z]: [f64; 3], grounded: bool) -> f64 {
        let mut drag = 0.98;
        if grounded {
            let below = (y - HALF).floor() as i32 - 1;
            let ice = u8::try_from(below).is_ok_and(|y| {
                self.block(BlockPos {
                    x: x.floor() as i32,
                    y,
                    z: z.floor() as i32,
                })
                .0 == 79
            });
            drag *= if ice { 0.98 } else { 0.6 };
        }
        // A stack straddling two soul sand cells loses speed twice.
        for id in self.item_cells([x, y, z]) {
            if id == 88 {
                drag *= 0.4;
            }
        }
        drag
    }

    // A shallow splash tosses XP up again. A sample that lands well
    // inside the lava layer takes a second, larger hit before launch.
    fn orb_exposure(&self, orb: &mut GroundItem) {
        let [x, y, z] = orb.pos;
        if self.item_cells(orb.pos).any(|id| matches!(id, 8 | 9)) {
            orb.orb_fire = -1;
        }
        if orb.orb_fire > 0 {
            if orb.orb_fire % 20 == 0 {
                orb.health -= 1;
            }
            orb.orb_fire -= 1;
        }
        if u8::try_from(y.floor() as i32).is_ok_and(|h| {
            matches!(
                self.block(BlockPos {
                    x: x.floor() as i32,
                    y: h,
                    z: z.floor() as i32
                })
                .0,
                10 | 11
            )
        }) {
            if (0.275..0.725).contains(&y.fract()) {
                orb.health -= 4;
            }
            orb.lava_impulse = orb.health > 0;
        }
    }

    pub fn move_drops(&mut self, ticks: u32, players: &[crate::world::MobPlayer]) -> Result<()> {
        if self.ground.is_empty() || ticks == 0 {
            return Ok(());
        }
        let mut destroyed = false;
        let active: Vec<_> = self
            .ground
            .iter()
            .flat_map(|(&key, items)| items.iter().map(move |i| (key, i.id)))
            .collect();
        for (key, id) in active {
            let Some(original) = self
                .ground
                .get(&key)
                .and_then(|items| items.iter().find(|i| i.id == id))
                .cloned()
            else {
                continue;
            };
            // The destination and its collision neighbors may belong to other regions.
            self.load(key)?;
            let mut next = original.clone();
            for _ in 0..ticks.min(20) {
                next.lava_impulse = false;
                if next.is_orb() {
                    self.orb_exposure(&mut next);
                    let nearest = players
                        .iter()
                        .map(|p| {
                            let delta = [
                                p.pos[0] - next.pos[0],
                                p.pos[1] + 0.8 - next.pos[1],
                                p.pos[2] - next.pos[2],
                            ];
                            let d = delta[0].hypot(delta[1]).hypot(delta[2]);
                            (d, delta)
                        })
                        .filter(|(d, _)| *d > 0.001 && *d < 8.)
                        .min_by(|a, b| a.0.total_cmp(&b.0));
                    if let Some((d, delta)) = nearest {
                        let force = 0.1 * (1. - d / 8.).powi(2) / d;
                        for (v, delta) in next.motion.iter_mut().zip(delta) {
                            *v += delta * force;
                        }
                    }
                } else {
                    // A stack entering lava takes contact damage on entry,
                    // then a larger hit if still immersed on the next tick.
                    if self.item_cells(next.pos).any(|v| matches!(v, 10 | 11)) {
                        next.health -= 4;
                        let [x, y, z] = next.pos.map(|v| v.floor() as i32);
                        next.lava_impulse = next.health > 0
                            && u8::try_from(y).is_ok_and(|y| {
                                matches!(self.block(BlockPos { x, y, z }).0, 10 | 11)
                            });
                    }
                }
                let [x, y, z] = next.pos;
                let current = self.channel_current([x, y - HALF, z], HALF);
                for (v, impulse) in next.motion.iter_mut().zip(current) {
                    *v += impulse;
                }
                next.motion[1] =
                    (next.motion[1] - if next.is_orb() { 0.03 } else { 0.04 }).max(-3.9);
                if next.lava_impulse {
                    // The observed vertical impulse is 1568/8000 after drag.
                    // Horizontal samples vary independently on successive ticks.
                    let mut lateral = || {
                        let rng = &mut self.scatter_rng;
                        f64::from(rng.next(65536) - rng.next(65536)) * 0.2 / 65536.
                    };
                    next.motion = [lateral(), 0.2, lateral()];
                }
                let displacement = movement_step(&mut next.motion, next.webbed);
                if next.is_orb() && !next.grounded && displacement[1] <= 0. {
                    // Some drops start with their center at the mob's feet.
                    // Resolve a floor inside the lower half before descending.
                    let [x, y, z] = next.pos;
                    let down = self.clip_entity([x, y + HALF, z], [HALF; 3], 1, -HALF)?;
                    next.pos[1] += HALF + down;
                }
                for axis in [1, 0, 2] {
                    let v = displacement[axis];
                    let traveled = self.clip_entity(next.pos, [HALF; 3], axis, v)?;
                    let traveled = if next.is_orb() {
                        traveled
                    } else {
                        self.clip_boats(next.pos, HALF, axis, traveled)
                    };
                    next.pos[axis] += traveled;
                    if axis == 1 {
                        next.grounded = traveled != v && v < 0.;
                    }
                    if traveled != v {
                        next.motion[axis] = 0.;
                    }
                }
                next.webbed = self.item_contact(next.pos, 30);
                if self.item_contact(next.pos, 81) {
                    next.health -= 1;
                }
                let heat = self
                    .item_cells(next.pos)
                    .map(|id| match id {
                        51 => 2,
                        10 | 11 => 1,
                        _ => 0,
                    })
                    .max()
                    .unwrap_or(0);
                if next.is_orb() {
                    // First contact ignites for eight seconds. Repeated contact
                    // holds the timer at the same damage phase.
                    if heat > 0 {
                        next.health -= 1;
                        next.orb_fire = if next.orb_fire < 0 {
                            160
                        } else {
                            next.orb_fire.saturating_add(1)
                        };
                    } else if next.orb_fire == 0 {
                        next.orb_fire = -1;
                    }
                } else {
                    next.health -= heat;
                }
                if next.health <= 0 {
                    destroyed = true;
                    break;
                }
                let drag = if next.is_orb() {
                    if next.grounded { 0.588 } else { 0.98 }
                } else {
                    self.stack_drag(next.pos, next.grounded)
                };
                for (axis, v) in next.motion.iter_mut().enumerate() {
                    *v *= if axis == 1 { 0.98 } else { drag };
                    let cutoff = if axis != 1 && drag > 0.9 && next.grounded {
                        0.0001
                    } else {
                        0.001
                    };
                    if v.abs() < cutoff {
                        *v = 0.;
                    }
                }
                if next.pos[1] < -64. {
                    next.age = 6000;
                    break;
                }
            }
            if original.pos == next.pos
                && original.motion == next.motion
                && original.grounded == next.grounded
                && original.webbed == next.webbed
                && original.lava_impulse == next.lava_impulse
                && original.health == next.health
                && original.orb_fire == next.orb_fire
            {
                continue;
            }
            self.store_ground_motion(key, &original, next)?;
        }
        if destroyed {
            // Reuse the native expiry path before any player can collect a
            // destroyed stack, without advancing pickup delays a second time.
            self.age_drops(0)?;
        }
        Ok(())
    }

    pub(crate) fn push_ground_items(
        &mut self,
        contacts: &[crate::world::piston::PistonContact],
    ) -> Result<()> {
        let ids: Vec<_> = self
            .ground
            .iter()
            .flat_map(|(&key, items)| items.iter().map(move |i| (key, i.id)))
            .collect();
        for (key, id) in ids {
            let Some(original) = self
                .ground
                .get(&key)
                .and_then(|items| items.iter().find(|i| i.id == id))
                .cloned()
            else {
                continue;
            };
            let pos = self.pushed_position(contacts, original.pos, [HALF; 3], false)?;
            if pos != original.pos {
                let mut next = original.clone();
                next.pos = pos;
                self.store_ground_motion(key, &original, next)?;
            }
        }
        Ok(())
    }

    fn store_ground_motion(
        &mut self,
        key: crate::world::Coord,
        original: &GroundItem,
        mut next: GroundItem,
    ) -> Result<()> {
        let id = next.id;
        let dest = column(next.pos);
        let mut native = match &self.columns[&key].level.extra["Entities"] {
            Value::List(es) => es[original.index].clone(),
            _ => anyhow::bail!("invalid entity list"),
        };
        let Value::Compound(tag) = &mut native else {
            anyhow::bail!("invalid dropped item")
        };
        tag.insert(
            "Pos".into(),
            Value::List(next.pos.map(Value::Double).to_vec()),
        );
        tag.insert(
            "Motion".into(),
            Value::List(next.motion.map(Value::Double).to_vec()),
        );
        if next.health != original.health {
            let health = if next.is_orb() {
                i16::from(next.health.max(0) as i8)
            } else {
                next.health.max(0)
            };
            tag.insert("Health".into(), Value::Short(health));
        }
        if next.orb_fire != original.orb_fire {
            tag.insert("Fire".into(), Value::Short(next.orb_fire));
        }
        tag.insert("OnGround".into(), Value::Byte(i8::from(next.grounded)));
        if key == dest {
            self.columns.get_mut(&key).unwrap().level.entities()?[original.index] = native;
            self.dirty_timers.insert(key);
            *self
                .ground
                .get_mut(&key)
                .unwrap()
                .iter_mut()
                .find(|i| i.id == id)
                .unwrap() = next;
        } else {
            let mut src = self.columns[&key].clone();
            let mut dst = self.columns[&dest].clone();
            src.level.entities()?.remove(original.index);
            let entities = dst.level.entities()?;
            next.index = entities.len();
            entities.push(native);
            self.save_batch([&src, &dst])?;
            self.columns.extend([(key, src), (dest, dst)]);
            let items = self.ground.get_mut(&key).unwrap();
            items.retain(|item| item.id != id);
            if items.is_empty() {
                self.ground.remove(&key);
            }
            self.entity_removed(key, original.index);
            self.ground.entry(dest).or_default().push(next);
        }
        Ok(())
    }
}

impl GroundItem {
    pub fn fixed(&self) -> [i32; 3] {
        self.pos.map(|p| (p * 32.).floor() as i32)
    }
    pub fn movement(&self) -> Vec<u8> {
        let mut b = if self.lava_impulse {
            crate::protocol::velocity(self.id, self.motion)
        } else {
            Vec::new()
        };
        b.push(0x22);
        b.extend(self.id.to_be_bytes());
        for p in self.fixed() {
            b.extend(p.to_be_bytes());
        }
        b.extend([0, 0]);
        b
    }
}
