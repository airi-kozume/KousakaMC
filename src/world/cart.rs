//! Native 1.2.5 minecarts and their protocol-29 object identities.
mod motion;
use super::{
    BlockPos, Column, Coord, Interaction, MobEvents, MobPlayer, Tags, World,
    eye::read_vector,
    object::{self, MovingObject, column},
    rail,
    random::{self, Draw},
};
use crate::{
    inventory::{Item, PlayerState},
    play::Pose,
};
use anyhow::{Context, Result};
use fastnbt::Value;
use std::collections::{BTreeSet, HashMap};

#[derive(Clone)]
pub(super) struct Cart {
    id: i32,
    pos: [f64; 3],
    motion: [f64; 3],
    grounded: bool,
    rider: Option<i32>,
    damage: i32,
    rocking: i32,
    direction: i32,
    ticks: u32,
    viewers: HashMap<i32, [i32; 3]>,
}
impl Cart {
    fn new(id: i32, pos: [f64; 3]) -> Self {
        Self {
            id,
            pos,
            motion: [0.; 3],
            grounded: false,
            rider: None,
            damage: 0,
            rocking: 0,
            direction: 1,
            ticks: 0,
            viewers: HashMap::new(),
        }
    }
    fn update_tag(&self, tag: &mut Tags) {
        for (key, v) in [("Pos", self.pos), ("Motion", self.motion)] {
            tag.insert(key.into(), Value::List(v.map(Value::Double).to_vec()));
        }
        tag.insert("OnGround".into(), Value::Byte(i8::from(self.grounded)));
        tag.insert("KousakaRuntimeId".into(), Value::Int(self.id));
    }
    fn native(&self) -> Value {
        let mut tag = Tags::from([
            ("id".into(), Value::String("Minecart".into())),
            ("Type".into(), Value::Int(0)),
            ("Air".into(), Value::Short(300)),
            ("Fire".into(), Value::Short(-1)),
            ("FallDistance".into(), Value::Float(0.)),
            ("Rotation".into(), Value::List(vec![Value::Float(0.); 2])),
        ]);
        self.update_tag(&mut tag);
        Value::Compound(tag)
    }
    fn sync(&mut self, world: &World, out: &mut MobEvents, end: bool) {
        MovingObject {
            id: self.id,
            kind: 10,
            pos: self.pos,
            motion: self.motion,
        }
        .track(
            world,
            &mut self.viewers,
            out,
            (self.ticks >= 3).then_some(1),
            end,
        );
        if self.ticks >= 3 {
            self.ticks = 0;
        }
    }
    fn wobble(&self) -> Vec<u8> {
        let mut pkt = vec![0x28];
        pkt.extend(self.id.to_be_bytes());
        for (n, value) in [(17, self.rocking), (18, self.direction), (19, self.damage)] {
            pkt.push(0x40 | n);
            pkt.extend(value.to_be_bytes());
        }
        pkt.push(0x7f);
        pkt
    }
}
impl World {
    pub(super) fn index_carts(&mut self, key: Coord, col: &mut Column) {
        let Some(Value::List(rows)) = col.extra.get_mut("Entities") else {
            return;
        };
        for row in rows {
            let Value::Compound(tag) = row else {
                continue;
            };
            if !matches!(tag.get("id"),Some(Value::String(s)) if s=="Minecart")
                || tag.get("Type").and_then(Value::as_i64) != Some(0)
            {
                continue;
            }
            let (Some(pos), Some(motion)) = (read_vector(tag, "Pos"), read_vector(tag, "Motion"))
            else {
                continue;
            };
            if column(pos) != key {
                continue;
            }
            let id = self.entity_id();
            let mut cart = Cart::new(id, pos);
            cart.motion = motion.map(|n| n.clamp(-3.9, 3.9));
            cart.grounded = tag.get("OnGround").and_then(Value::as_i64) == Some(1);
            tag.insert("KousakaRuntimeId".into(), Value::Int(id));
            self.carts.insert(id, cart);
        }
    }
    pub(super) fn forget_carts(&mut self, key: Coord) {
        self.carts.retain(|_, c| column(c.pos) != key);
    }
    pub fn place_cart(
        &mut self,
        action: &Interaction,
        pose: &Pose,
        name: &str,
        state: &mut PlayerState,
        slot: usize,
    ) -> Result<bool> {
        if state.slots[slot].as_ref().is_none_or(|i| i.id != 328)
            || !action.in_reach
            || action.face.is_none()
        {
            return Ok(false);
        }
        let p = action.target;
        let key = p.column();
        if !self.load(key)? || !rail::track(self.block(p).0) {
            return Ok(false);
        }
        let cart = Cart::new(
            self.entity_id(),
            [
                f64::from(p.x) + 0.5,
                f64::from(p.y) + 0.85,
                f64::from(p.z) + 0.5,
            ],
        );
        let mut chunk = self.columns[&key].clone();
        chunk.level.entities()?.push(cart.native());
        let mut edited = state.clone();
        if !self.creative {
            let stack = edited.slots[slot].as_mut().unwrap();
            stack.count -= 1;
            if stack.count == 0 {
                edited.slots[slot] = None;
            }
        }
        let player = if self.creative {
            None
        } else {
            Some((name, Self::player_bytes(pose, &edited)?))
        };
        self.save_transaction([&chunk], player)?;
        self.columns.insert(key, chunk);
        self.carts.insert(cart.id, cart);
        *state = edited;
        Ok(true)
    }
    pub(super) fn cart_detectors(&self) -> BTreeSet<BlockPos> {
        let mut occupied = BTreeSet::new();
        for cart in self.carts.values() {
            let [x, y, z] = cart.pos;
            for cx in (x - 0.49).floor() as i32..=(x + 0.49).floor() as i32 {
                for cz in (z - 0.49).floor() as i32..=(z + 0.49).floor() as i32 {
                    for cy in
                        ((y - 1.35).ceil() as i32).max(0)..=((y + 0.35).floor() as i32).min(255)
                    {
                        let p = BlockPos {
                            x: cx,
                            y: cy as u8,
                            z: cz,
                        };
                        if self.block(p).0 == 28
                            && x + 0.49 > f64::from(cx) + 0.125
                            && x - 0.49 < f64::from(cx) + 0.875
                            && z + 0.49 > f64::from(cz) + 0.125
                            && z - 0.49 < f64::from(cz) + 0.875
                        {
                            occupied.insert(p);
                        }
                    }
                }
            }
        }
        occupied
    }
    pub(crate) fn step_carts(&mut self, ticks: u32, players: &[MobPlayer]) -> Result<MobEvents> {
        let mut events = MobEvents::default();
        for id in self.carts.keys().copied().collect::<Vec<_>>() {
            let Some(mut c) = self.carts.get(&id).cloned() else {
                continue;
            };
            let before = (c.pos, c.motion, c.grounded);
            c.sync(self, &mut events, false);
            if c.viewers.is_empty() && c.rider.is_none() {
                self.carts.insert(id, c);
                continue;
            }
            for _ in 0..ticks.min(32) {
                c.move_tick(self, players)?;
                c.damage = (c.damage - 1).max(0);
                c.rocking = (c.rocking - 1).max(0);
                c.ticks += 1;
            }
            if before != (c.pos, c.motion, c.grounded) {
                let old = column(before.0);
                let index =
                    object::record(&self.columns[&old].level, id).context("missing minecart")?;
                if c.pos[1] < -64. {
                    let mut chunk = self.columns[&old].clone();
                    chunk.level.entities()?.remove(index);
                    self.save_batch([&chunk])?;
                    self.entity_removed(old, index);
                    self.columns.insert(old, chunk);
                    c.sync(self, &mut events, true);
                    self.carts.remove(&id);
                    continue;
                }
                self.store_object(old, column(c.pos), index, |tag| c.update_tag(tag))?;
            }
            c.sync(self, &mut events, false);
            self.carts.insert(id, c);
        }
        Ok(events)
    }
    pub(crate) fn strike_cart(
        &mut self,
        id: i32,
        feet: [f64; 3],
        damage: i16,
    ) -> Result<Option<MobEvents>> {
        let Some(mut cart) = self.carts.get(&id).cloned() else {
            return Ok(None);
        };
        let mut events = MobEvents::default();
        let [x, y, z] = feet;
        if (cart.pos[0] - x)
            .hypot(cart.pos[1] - y - 1.)
            .hypot(cart.pos[2] - z)
            > 5.
        {
            return Ok(Some(events));
        }
        cart.damage += i32::from(damage).max(1) * 10;
        cart.rocking = 10;
        cart.direction *= -1;
        let key = column(cart.pos);
        if cart.damage > 40 {
            let index =
                object::record(&self.columns[&key].level, id).context("missing broken cart")?;
            let item = Item::new(328, 1, 0);
            let mut draw = Draw(random::seed()?);
            let mut scatter = || f64::from(draw.next(2001) - 1000) / 10000.;
            let motion = [scatter(), 0.2, scatter()];
            let mut chunk = self.columns[&key].clone();
            chunk.level.entities()?.remove(index);
            let dropped = chunk.level.append_drop(cart.pos, &item, 10, motion)?;
            self.save_batch([&chunk])?;
            self.entity_removed(key, index);
            self.columns.insert(key, chunk);
            self.register_drop(key, dropped, cart.pos, item, 10, motion);
            cart.sync(self, &mut events, true);
            self.carts.remove(&id);
        } else {
            events.packets.push((key, cart.wobble()));
            self.carts.insert(id, cart);
        }
        Ok(Some(events))
    }
}

impl World {
    pub(crate) fn board_cart(
        &mut self,
        cart_id: i32,
        player: i32,
        feet: [f64; 3],
    ) -> Option<[f64; 3]> {
        let cart = self.carts.get_mut(&cart_id)?;
        let [x, y, z] = feet;
        if cart.rider.is_some()
            || (cart.pos[0] - x)
                .hypot(cart.pos[1] - y - 1.)
                .hypot(cart.pos[2] - z)
                > 5.
        {
            return None;
        }
        cart.rider = Some(player);
        Self::passenger_position(cart)
    }
    fn passenger_position(cart: &Cart) -> Option<[f64; 3]> {
        let [x, y, z] = cart.pos;
        cart.rider.map(|_| [x, y - 0.8, z])
    }
    pub(crate) fn occupied_cart(&self, cart_id: i32, player: i32) -> Option<[f64; 3]> {
        self.carts
            .get(&cart_id)
            .filter(|c| c.rider == Some(player))
            .and_then(Self::passenger_position)
    }
    pub(crate) fn leave_cart(&mut self, cart_id: i32, player: i32) -> Option<[f64; 3]> {
        let cart = self
            .carts
            .get_mut(&cart_id)
            .filter(|c| c.rider == Some(player))?;
        cart.rider = None;
        let [x, y, z] = cart.pos;
        Some([x, y + 0.35, z])
    }
}
