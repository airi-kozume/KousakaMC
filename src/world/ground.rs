//! Numeric protocol entities backed by native Item entries in the chunk Entities list.
pub(super) mod experience;
pub(super) mod motion;

use super::{Chunk, Column, Coord, Tags, View, World};
use crate::{
    inventory::{Item, PlayerState},
    play::Pose,
};
use anyhow::{Result, ensure};
use fastnbt::Value;

pub(crate) struct Launch {
    pub item: std::sync::Arc<GroundItem>,
    pub destroyed: bool,
}

#[derive(Clone)]
enum Payload {
    Stack(Item),
    Experience(i16),
}
#[derive(Clone)]
pub struct GroundItem {
    pub id: i32,
    pub pos: [f64; 3],
    payload: Payload,
    motion: [f64; 3],
    grounded: bool,
    webbed: bool,
    lava_impulse: bool,
    index: usize,
    delay: i16,
    age: i16,
    health: i16,
    orb_fire: i16,
}
impl GroundItem {
    pub fn count(&self) -> i8 {
        match &self.payload {
            Payload::Stack(item) => item.count,
            Payload::Experience(_) => 1,
        }
    }
    pub fn is_orb(&self) -> bool {
        matches!(self.payload, Payload::Experience(_))
    }
    pub fn spawn(&self) -> Vec<u8> {
        let mut out = vec![if self.is_orb() { 0x1a } else { 0x15 }];
        out.extend(self.id.to_be_bytes());
        if let Payload::Stack(item) = &self.payload {
            out.extend(item.id.to_be_bytes());
            out.push(item.count as u8);
            out.extend(item.damage.to_be_bytes());
        }
        for n in self.fixed() {
            out.extend(n.to_be_bytes());
        }
        match self.payload {
            // A catch can outrun the signed byte fields. The reference
            // follows them with full velocity, including on a long cast.
            Payload::Stack(ref item) if item.id == 349 && self.age == 0 && self.delay == 0 => {
                out.extend(self.motion.map(|n| (n * 128.) as i32 as u8));
                out.extend(crate::protocol::velocity(self.id, self.motion));
            }
            Payload::Stack(_) => out.extend(
                self.motion
                    .map(|n| (n * 128.).clamp(-128., 127.) as i8 as u8),
            ),
            Payload::Experience(v) => out.extend(v.to_be_bytes()),
        }
        out
    }
    pub fn column(&self) -> Coord {
        column(self.pos)
    }
    fn touches(&self, p: &Pose) -> bool {
        self.delay == 0
            && (p.pos[0] - self.pos[0]).abs() < 1.3
            && (p.pos[2] - self.pos[2]).abs() < 1.3
            && self.pos[1] >= p.pos[1] - 0.5
            && self.pos[1] < p.pos[1] + 2.3
    }
}
pub(super) fn column(p: [f64; 3]) -> Coord {
    (
        (p[0].floor() as i32).div_euclid(16),
        (p[2].floor() as i32).div_euclid(16),
    )
}
fn parse(value: &Value, index: usize, id: i32) -> Result<Option<GroundItem>> {
    let Value::Compound(t) = value else {
        return Ok(None);
    };
    let payload = match t.get("id") {
        Some(Value::String(name)) if name == "XPOrb" => {
            let Some(v) = t
                .get("Value")
                .and_then(Value::as_i64)
                .and_then(|v| i16::try_from(v).ok())
                .filter(|v| *v > 0)
            else {
                return Ok(None);
            };
            Payload::Experience(v)
        }
        Some(Value::String(name)) if name == "Item" => {
            let Some(Value::Compound(stack)) = t.get("Item") else {
                return Ok(None);
            };
            Payload::Stack(Item::from_stack(stack)?)
        }
        _ => return Ok(None),
    };
    let Some(Value::List(coords)) = t.get("Pos") else {
        return Ok(None);
    };
    let [Value::Double(x), Value::Double(y), Value::Double(z)] = coords.as_slice() else {
        return Ok(None);
    };
    if ![x, y, z]
        .into_iter()
        .all(|n| n.is_finite() && n.abs() <= 30_000_001.)
    {
        return Ok(None);
    }
    let motion = match t.get("Motion") {
        Some(Value::List(v)) => match v.as_slice() {
            [Value::Double(x), Value::Double(y), Value::Double(z)] => [*x, *y, *z].map(|n| {
                if n.is_finite() {
                    n.clamp(-3.9, 3.9)
                } else {
                    0.
                }
            }),
            _ => [0.; 3],
        },
        _ => [0.; 3],
    };
    let delay = t
        .get("PickupDelay")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .clamp(0, 32767) as i16;
    let health = t.get("Health").and_then(Value::as_i64).unwrap_or(5);
    Ok(Some(GroundItem {
        id,
        index,
        pos: [*x, *y, *z],
        motion,
        webbed: false,
        lava_impulse: false,
        grounded: t.get("OnGround").and_then(Value::as_i64) == Some(1),
        delay,
        health: if matches!(payload, Payload::Experience(_)) {
            // Original XPOrb Health stores the signed low byte in a short.
            i16::from(health as u8)
        } else {
            health.clamp(0, i16::MAX as i64) as i16
        },
        orb_fire: t
            .get("Fire")
            .and_then(Value::as_i64)
            .unwrap_or(-1)
            .clamp(-1, i64::from(i16::MAX)) as i16,
        payload,
        age: t
            .get("Age")
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .clamp(-32768, 32767) as i16,
    }))
}
impl Column {
    pub(super) fn entities(&mut self) -> Result<&mut Vec<Value>> {
        match self
            .extra
            .entry("Entities".into())
            .or_insert_with(|| Value::List(vec![]))
        {
            Value::List(entities) => Ok(entities),
            _ => anyhow::bail!("invalid chunk entity list"),
        }
    }
    pub(super) fn append_drop(
        &mut self,
        pos: [f64; 3],
        item: &Item,
        delay: i16,
        motion: [f64; 3],
    ) -> Result<usize> {
        let entities = self.entities()?;
        let index = entities.len();
        let tag = Tags::from([
            ("id".into(), Value::String("Item".into())),
            ("Item".into(), Value::Compound(item.native_stack()?)),
            ("Health".into(), Value::Short(5)),
            ("Age".into(), Value::Short(0)),
            ("PickupDelay".into(), Value::Short(delay)),
            ("Pos".into(), Value::List(pos.map(Value::Double).to_vec())),
            (
                "Motion".into(),
                Value::List(motion.map(Value::Double).to_vec()),
            ),
            ("Rotation".into(), Value::List(vec![Value::Float(0.); 2])),
            ("OnGround".into(), Value::Byte(0)),
            ("FallDistance".into(), Value::Float(0.)),
            ("Fire".into(), Value::Short(-1)),
            ("Air".into(), Value::Short(300)),
        ]);
        entities.push(Value::Compound(tag));
        Ok(index)
    }
}

impl World {
    pub(super) fn entity_id(&mut self) -> i32 {
        let id = self.next_drop_id;
        self.next_drop_id = self.next_drop_id.checked_sub(1).unwrap_or(-2);
        id
    }
    pub(super) fn entity_removed(&mut self, key: Coord, index: usize) {
        if let Some(items) = self.ground.get_mut(&key) {
            for item in items.iter_mut().filter(|i| i.index > index) {
                item.index -= 1;
            }
        }
    }
    pub(super) fn index_ground(&mut self, key: Coord, col: &Column) -> Result<()> {
        if let Some(Value::List(entities)) = col.extra.get("Entities") {
            for (index, v) in entities.iter().enumerate() {
                if let Some(item) = parse(v, index, self.next_drop_id)?
                    && item.column() == key
                {
                    self.entity_id();
                    self.ground.entry(key).or_default().push(item);
                }
            }
        }
        Ok(())
    }
    pub(super) fn register_drop(
        &mut self,
        key: Coord,
        index: usize,
        pos: [f64; 3],
        item: Item,
        delay: i16,
        motion: [f64; 3],
    ) {
        let id = self.entity_id();
        let launch = GroundItem {
            id,
            index,
            pos,
            payload: Payload::Stack(item),
            delay,
            age: 0,
            health: 5,
            orb_fire: -1,
            motion,
            webbed: false,
            lava_impulse: false,
            grounded: false,
        };
        // Gravity moves even an item born with zero velocity before every subscriber polls.
        let shared = std::sync::Arc::new(launch.clone());
        for (&viewer, &((x, z), distance)) in &self.subscriptions {
            if (key.0 - x).abs() <= distance && (key.1 - z).abs() <= distance {
                let pending = self.drop_launches.entry(viewer).or_default();
                if pending.len() < 256 {
                    pending.insert(
                        id,
                        Launch {
                            item: shared.clone(),
                            destroyed: false,
                        },
                    );
                }
            }
        }
        self.ground.entry(key).or_default().push(launch);
    }
    pub(crate) fn has_drop_launches(&self, viewer: i32) -> bool {
        self.drop_launches.contains_key(&viewer)
    }
    pub(crate) fn take_drop_launches(
        &mut self,
        viewer: i32,
    ) -> std::collections::HashMap<i32, Launch> {
        self.drop_launches.remove(&viewer).unwrap_or_default()
    }
    // An item can be collected before another viewer's first ground poll.
    // Drain only pending launches for this ID while pickup holds the world lock.
    pub(crate) fn pending_pickup_spawns(
        &mut self,
        id: i32,
    ) -> impl Iterator<Item = (i32, Vec<u8>)> + '_ {
        self.drop_launches
            .iter_mut()
            .filter_map(move |(&viewer, pending)| {
                pending
                    .remove(&id)
                    .map(|launch| (viewer, launch.item.spawn()))
            })
    }

    pub fn drop_item(
        &mut self,
        pose: &Pose,
        name: &str,
        inv: &PlayerState,
        item: Item,
    ) -> Result<()> {
        self.drop_stacks(pose, Some((name, inv)), vec![item], true, 0)
    }
    pub fn release_grid(&mut self, pose: &Pose, name: &str, inv: &mut PlayerState) -> Result<()> {
        if !inv.drop_cursor_on_close
            && inv.enchant_item.is_none()
            && inv.bench.iter().all(Option::is_none)
        {
            return Ok(());
        }
        let mut edited = inv.clone();
        let mut items: Vec<_> = edited.bench.iter_mut().filter_map(Option::take).collect();
        if edited.drop_cursor_on_close {
            items.extend(edited.cursor.take());
        }
        edited.drop_cursor_on_close = false;
        items.extend(edited.enchant_item.take());
        edited.enchant_costs = [0; 3];
        if items.is_empty() {
            self.save_player(name, pose, &edited)?;
        } else {
            self.drop_stacks(pose, Some((name, &edited)), items, true, 0)?;
        }
        *inv = edited;
        Ok(())
    }
    pub fn die(&mut self, pose: &Pose, name: &str, state: &mut PlayerState) -> Result<()> {
        let mut next = state.clone();
        next.life.health = 0;
        next.effects.clear();
        let mut items: Vec<_> = next.slots[1..]
            .iter_mut()
            .filter_map(Option::take)
            .collect();
        items.extend(next.bench.iter_mut().filter_map(Option::take));
        items.extend(next.cursor.take());
        items.extend(next.enchant_item.take());
        next.drop_cursor_on_close = false;
        next.enchant_costs = [0; 3];
        next.update_result();
        let xp = next.life.xp.level.saturating_mul(7).min(100);
        next.life.xp = Default::default();
        self.drop_stacks(pose, Some((name, &next)), items, false, xp)?;
        *state = next;
        Ok(())
    }
    pub fn give_item(&mut self, pose: &Pose, item: Item) -> Result<()> {
        self.drop_stacks(pose, None, vec![item], true, 0)
    }
    fn drop_stacks(
        &mut self,
        pose: &Pose,
        player: Option<(&str, &PlayerState)>,
        items: Vec<Item>,
        thrown: bool,
        experience: i32,
    ) -> Result<()> {
        let [x, y, z] = pose.pos;
        let pos = [x, y + 1.32, z];
        let orb_origin = [x, y + 0.25, z];
        let key = column(pos);
        ensure!(self.load(key)?, "unavailable drop column");
        let mut chunk = self.columns[&key].clone();
        let mut inserted = Vec::new();
        for item in items {
            let motion = if thrown {
                motion::toss(pose.look)?
            } else {
                // Both observers saw the same outward launch and +25 Y byte.
                let angle =
                    f64::from(self.scatter_rng.next(65536)) * std::f64::consts::TAU / 65536.;
                let speed = f64::from(self.scatter_rng.next(65536)) / 131072.;
                [angle.cos() * speed, 0.2, angle.sin() * speed]
            };
            inserted.push((
                chunk.level.append_drop(pos, &item, 40, motion)?,
                item,
                motion,
            ));
        }
        let mut orbs = vec![];
        for value in experience::split(experience) {
            let motion = experience::release_motion()?;
            let index = chunk.level.append_orb(orb_origin, value, motion)?;
            orbs.push((index, value, motion));
        }
        let record = match player {
            Some((name, inv)) => Some((name, Self::player_bytes(pose, inv)?)),
            None => None,
        };
        self.save_transaction([&chunk], record)?;
        self.columns.insert(key, chunk);
        for (index, value, motion) in orbs {
            self.register_orb(index, orb_origin, value, motion);
        }
        for (index, item, motion) in inserted {
            self.register_drop(key, index, pos, item, 40, motion);
        }
        Ok(())
    }
    pub fn age_drops(&mut self, elapsed: u32) -> Result<()> {
        let ticks = i16::try_from(elapsed).unwrap_or(i16::MAX);
        let mut empty = Vec::new();
        let mut expired_columns = Vec::new();
        for (&key, items) in &mut self.ground {
            let Some(chunk) = self.columns.get_mut(&key) else {
                continue;
            };
            let entities = chunk.level.entities()?;
            let mut expired = Vec::new();
            for item in items.iter_mut() {
                item.delay = item.delay.saturating_sub(ticks).max(0);
                item.age = item.age.saturating_add(ticks);
                if item.age >= 6000 || item.health <= 0 {
                    if item.health <= 0 && !item.is_orb() {
                        // The same tick can create a drop and burn it away.
                        // Only preserve the launch for viewers yet to see it.
                        for pending in self.drop_launches.values_mut() {
                            if let Some(launch) = pending.get_mut(&item.id) {
                                launch.destroyed = true;
                            }
                        }
                    }
                    expired.push(item.index);
                } else if let Value::Compound(tag) = &mut entities[item.index] {
                    tag.insert("Age".into(), Value::Short(item.age));
                    tag.insert("PickupDelay".into(), Value::Short(item.delay));
                }
            }
            if !expired.is_empty() {
                expired.sort_unstable();
                for &i in expired.iter().rev() {
                    entities.remove(i);
                }
                items.retain_mut(|item| match expired.binary_search(&item.index) {
                    Ok(_) => false,
                    Err(n) => {
                        item.index -= n;
                        true
                    }
                });
                expired_columns.push(key);
            }
            if items.is_empty() {
                empty.push(key);
            }
            self.dirty_timers.insert(key);
        }
        for k in empty {
            self.ground.remove(&k);
        }
        if !expired_columns.is_empty() {
            self.save_batch(expired_columns.iter().map(|k| &self.columns[k]))?;
        }
        Ok(())
    }

    pub fn has_visible_drops(&self, view: &View) -> bool {
        !self.ground.is_empty() && view.keys().any(|k| self.ground.contains_key(k))
    }
    pub fn visible_drops(&self, view: &View) -> Vec<GroundItem> {
        view.keys()
            .filter_map(|k| self.ground.get(k))
            .flatten()
            .cloned()
            .collect()
    }
    pub fn pickup(
        &mut self,
        seen: &GroundItem,
        pose: &Pose,
        name: &str,
        inv: &mut PlayerState,
    ) -> Result<bool> {
        let key = seen.column();
        if !seen.touches(pose) || !self.load(key)? {
            return Ok(false);
        }
        let Some(ground) = self
            .ground
            .get(&key)
            .and_then(|v| v.iter().find(|item| item.id == seen.id))
            .cloned()
        else {
            return Ok(false);
        };
        let mut edited = inv.clone();
        let left = match &ground.payload {
            Payload::Stack(item) => {
                let count = edited.collect(item);
                if count == 0 {
                    return Ok(false);
                }
                item.count - count
            }
            Payload::Experience(value) => {
                edited.life.xp.add(*value);
                0
            }
        };
        let mut chunk: Chunk = self.columns[&key].clone();
        let entities = chunk.level.entities()?;
        if left == 0 {
            entities.remove(ground.index);
        } else if let Value::Compound(tag) = &mut entities[ground.index] {
            let Some(Value::Compound(stack)) = tag.get_mut("Item") else {
                anyhow::bail!("missing item data")
            };
            stack.insert("Count".into(), Value::Byte(left));
        }
        self.save_transaction([&chunk], Some((name, Self::player_bytes(pose, &edited)?)))?;
        self.columns.insert(key, chunk);
        let items = self.ground.get_mut(&key).unwrap();
        if left == 0 {
            items.retain(|i| i.id != ground.id);
            for i in items.iter_mut().filter(|i| i.index > ground.index) {
                i.index -= 1;
            }
        } else if let Payload::Stack(stack) = &mut items
            .iter_mut()
            .find(|i| i.id == ground.id)
            .unwrap()
            .payload
        {
            stack.count = left;
        }
        if items.is_empty() {
            self.ground.remove(&key);
        }
        *inv = edited;
        Ok(true)
    }
}
