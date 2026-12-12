//! Protocol 29 uses distinct object types 70, 71 and 74 and one native FallingSand record.
use super::{
    BlockPos, Chunk, Column, Coord, MobEvents, Tags, World,
    eye::read_vector,
    interaction::{Change, Effects},
    object::{self, MovingObject, column},
    random,
};
use crate::inventory::Item;
use anyhow::{Context, Result};
use fastnbt::Value;
use std::collections::{BTreeMap, BTreeSet};

fn loose(id: u8) -> bool {
    matches!(id, 12 | 13 | 122)
}
fn open(id: u16) -> bool {
    matches!(id, 0 | 8..=11 | 51)
}
#[derive(Clone)]
pub(super) struct Falling {
    id: i32,
    block: u8,
    pos: [f64; 3],
    motion: [f64; 3],
    age: u32,
    webbed: bool,
    viewers: object::ObjectViewers,
}
impl Falling {
    pub(super) fn key(&self) -> Coord {
        column(self.pos)
    }
    fn write(&self, t: &mut Tags) {
        for (k, v) in [("Pos", self.pos), ("Motion", self.motion)] {
            t.insert(k.into(), Value::List(v.map(Value::Double).to_vec()));
        }
        t.insert("KousakaRuntimeId".into(), Value::Int(self.id));
        t.insert("KousakaFallTicks".into(), Value::Int(self.age as i32));
    }
    fn native(&self) -> Value {
        let mut t = Tags::from([
            ("id".into(), Value::String("FallingSand".into())),
            ("Tile".into(), Value::Byte(self.block as i8)),
            ("Rotation".into(), Value::List(vec![Value::Float(0.); 2])),
            ("Air".into(), Value::Short(300)),
            ("Fire".into(), Value::Short(-1)),
            ("FallDistance".into(), Value::Float(0.)),
            ("OnGround".into(), Value::Byte(0)),
        ]);
        self.write(&mut t);
        Value::Compound(t)
    }
    fn sync(&mut self, w: &World, out: &mut MobEvents, end: bool) {
        MovingObject {
            id: self.id,
            kind: match self.block {
                12 => 70,
                13 => 71,
                122 => 74,
                _ => unreachable!(),
            },
            pos: self.pos,
            motion: self.motion,
            yaw: 0,
        }
        .track(w, &mut self.viewers, out, None, end, &[]);
    }
}
impl World {
    pub(super) fn index_falling(&mut self, key: Coord, col: &mut Column) {
        let Some(Value::List(rows)) = col.extra.get_mut("Entities") else {
            return;
        };
        for row in rows {
            let Value::Compound(t) = row else {
                continue;
            };
            if !matches!(t.get("id"),Some(Value::String(id)) if id=="FallingSand") {
                continue;
            }
            let Some(block @ (12 | 13 | 122)) = t.get("Tile").and_then(Value::as_i64) else {
                continue;
            };
            let (Some(pos), Some(motion)) = (read_vector(t, "Pos"), read_vector(t, "Motion"))
            else {
                continue;
            };
            if column(pos) != key || motion.iter().any(|v| v.abs() > 10.) {
                continue;
            }
            let id = self.entity_id();
            let age = t
                .get("KousakaFallTicks")
                .and_then(Value::as_i64)
                .unwrap_or(0)
                .clamp(0, 600) as u32;
            let body = Falling {
                id,
                block: block as u8,
                pos,
                motion,
                age,
                webbed: false,
                viewers: Default::default(),
            };
            t.insert("KousakaRuntimeId".into(), Value::Int(id));
            self.falling.insert(id, body);
        }
    }
    pub(super) fn schedule_falls(
        &self,
        wake: &BTreeSet<BlockPos>,
        staged: &mut BTreeMap<Coord, Chunk>,
    ) {
        for &p in wake {
            let key = p.column();
            let Some(c) = staged.get(&key).or_else(|| self.columns.get(&key)) else {
                continue;
            };
            let (id, _) = c.level.read(p);
            if matches!(id, 12 | 13 | 122)
                && !c.level.has_switch_tick(p, id as u8)
                && p.adjacent(0)
                    .is_none_or(|below| open(c.level.read(below).0))
            {
                staged
                    .entry(key)
                    .or_insert_with(|| self.columns[&key].clone())
                    .level
                    .set_tick(p, Some((id as u8, if id == 122 { 5 } else { 3 })), loose);
            }
        }
    }
    fn release_block(&mut self, p: BlockPos, block: u8, out: &mut MobEvents) -> Result<()> {
        let key = p.column();
        if self.block(p).0 != u16::from(block)
            || p.adjacent(0).is_some_and(|q| !open(self.block(q).0))
        {
            self.columns
                .get_mut(&key)
                .unwrap()
                .level
                .set_tick(p, None, loose);
            self.dirty_timers.insert(key);
            return Ok(());
        }
        let id = self.entity_id();
        let mut body = Falling {
            id,
            block,
            pos: [p.x as f64 + 0.5, f64::from(p.y) + 0.5, p.z as f64 + 0.5],
            motion: [0.; 3],
            age: 0,
            webbed: false,
            viewers: Default::default(),
        };
        let mut effects = Effects::default();
        effects.falling = Some((key, body.native()));
        let mut changes = vec![Change::new(p, 0, 0)];
        self.update_attachments(&mut changes);
        self.update_power(&mut changes, &mut effects)?;
        out.packets
            .extend(self.commit_blocks(&changes, effects)?.changes);
        body.sync(self, out, false);
        self.falling.insert(id, body);
        Ok(())
    }
    fn land(
        &mut self,
        body: &Falling,
        index: usize,
        grounded: bool,
        out: &mut MobEvents,
    ) -> Result<()> {
        let [x, y, z] = body.pos;
        let key = body.key();
        let p = BlockPos {
            x: x.floor() as i32,
            y: y.floor() as u8,
            z: z.floor() as i32,
        };
        if grounded
            && (0.0..256.).contains(&y)
            && open(self.block(p).0)
            && p.adjacent(0).is_some_and(|q| !open(self.block(q).0))
        {
            let mut effects = Effects::default();
            effects.remove_entity = Some((key, index));
            let mut changes = vec![Change::new(p, body.block, 0)];
            self.update_attachments(&mut changes);
            self.update_power(&mut changes, &mut effects)?;
            out.packets
                .extend(self.commit_blocks(&changes, effects)?.changes);
        } else {
            let mut chunk = self.columns[&key].clone();
            chunk.level.entities()?.remove(index);
            let item = Item::new(body.block.into(), 1, 0);
            let motion = random::Draw(random::seed()?).item_toss();
            let i = chunk.level.append_drop(body.pos, &item, 10, motion)?;
            self.save_batch([&chunk])?;
            self.entity_removed(key, index);
            self.columns.insert(key, chunk);
            self.register_drop(key, i, body.pos, item, 10, motion);
        }
        Ok(())
    }
    pub(crate) fn step_falling(&mut self, ticks: i32) -> Result<MobEvents> {
        let mut out = MobEvents::default();
        let mut bodies = self.falling.values().cloned().collect::<Vec<_>>();
        bodies.sort_by(|a, b| a.pos[1].total_cmp(&b.pos[1]));
        for mut body in bodies {
            let old = body.key();
            let index = object::record(&self.columns[&old].level, body.id)
                .context("missing falling block")?;
            let mut landed = false;
            for _ in 0..ticks.min(40) {
                body.age += 1;
                body.motion[1] -= 0.04;
                let displacement =
                    super::ground::motion::movement_step(&mut body.motion, body.webbed);
                for axis in [1, 0, 2] {
                    let requested = displacement[axis];
                    let delta = self.clip_entity(body.pos, [0.49; 3], axis, requested)?;
                    let delta = self.clip_boats(body.pos, 0.49, axis, delta);
                    body.pos[axis] += delta;
                    if (delta - requested).abs() > 1e-8 {
                        if axis == 1 && requested < 0. {
                            landed = true;
                        }
                        body.motion[axis] = 0.;
                    }
                    body.motion[axis] *= 0.98;
                }
                body.webbed = self.contact_cells(body.pos, 0.49).any(|id| id == 30);
                if landed || body.age >= 600 {
                    break;
                }
            }
            let dest = body.key();
            self.store_object(old, dest, index, |t| body.write(t))?;
            if landed || body.age >= 600 {
                let i = object::record(&self.columns[&dest].level, body.id)
                    .context("missing landing record")?;
                self.land(&body, i, landed, &mut out)?;
                body.sync(self, &mut out, true);
                self.falling.remove(&body.id);
            } else {
                body.sync(self, &mut out, false);
                self.falling.insert(body.id, body);
            }
        }
        for (p, id) in self.due_ticks(ticks, loose).into_iter().take(64) {
            self.release_block(p, id, &mut out)?;
        }
        Ok(out)
    }
}
