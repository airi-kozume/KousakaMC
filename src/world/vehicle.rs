//! Placement, tracking and persistence shared by native boats and minecarts.
mod boat;
mod cargo;
mod contact;
mod engine;
mod motion;
use super::{
    BlockPos, Column, Coord, Interaction, MobEvents, MobPlayer, Tags, World,
    eye::{read_vector, vector_components},
    object::{self, MovingObject, column},
    rail,
};
use crate::{inventory::PlayerState, play::Pose};
use anyhow::{Context, Result};
use boat::Hull;
use engine::Engine;
use fastnbt::Value;
use std::collections::{BTreeSet, HashMap};

pub(crate) enum VehicleExit {
    Dismount([f64; 3]),
    HullImpact([f64; 3]),
}

#[derive(Default)]
pub(crate) struct VehicleUpdate {
    pub events: MobEvents,
    pub exits: HashMap<i32, VehicleExit>,
}

#[derive(Clone, Copy, PartialEq)]
enum VehicleBody {
    Boat(Hull),
    Passenger,
    Chest,
    Furnace(Engine),
}
impl VehicleBody {
    fn kind(self) -> u8 {
        match self {
            Self::Passenger => 10,
            Self::Chest => 11,
            Self::Furnace(_) => 12,
            Self::Boat(_) => 1,
        }
    }
    fn is_boat(self) -> bool {
        matches!(self, Self::Boat(_))
    }
    fn burning(self) -> bool {
        matches!(self, Self::Furnace(engine) if engine.fuel > 0)
            || matches!(self, Self::Boat(hull) if hull.fire > 0)
    }
}

#[derive(Clone, Copy)]
struct Passenger {
    id: i32,
    boarding: bool,
}

#[derive(Clone)]
pub(super) struct Vehicle {
    id: i32,
    pos: [f64; 3],
    motion: [f64; 3],
    cart_heading: Option<[f64; 2]>,
    grounded: bool,
    webbed: bool,
    rider: Option<i32>,
    passenger: Option<Passenger>,
    body: VehicleBody,
    lit: bool,
    damage: i32,
    rocking: i32,
    direction: i32,
    ticks: u32,
    viewers: object::ObjectViewers,
}
impl Vehicle {
    fn new(id: i32, pos: [f64; 3], body: VehicleBody) -> Self {
        Self {
            id,
            pos,
            motion: [0.; 3],
            cart_heading: None,
            grounded: false,
            webbed: false,
            rider: None,
            passenger: None,
            body,
            lit: body.burning(),
            damage: 0,
            rocking: 0,
            direction: 1,
            ticks: 0,
            viewers: HashMap::new(),
        }
    }
    fn occupied(&self) -> bool {
        self.rider.is_some() || self.passenger.is_some()
    }
    fn exit(&self) -> [f64; 3] {
        let [x, y, z] = self.pos;
        [x, y + if self.body.is_boat() { 0.3 } else { 0.35 }, z]
    }
    fn in_reach(&self, [x, y, z]: [f64; 3]) -> bool {
        (self.pos[0] - x)
            .hypot(self.pos[1] - y - 1.)
            .hypot(self.pos[2] - z)
            <= 5.
    }
    fn burn_flag(&self) -> [u8; 8] {
        let field = if self.body.is_boat() { 0 } else { 16 };
        let mut packet = [0x28, 0, 0, 0, 0, field, u8::from(self.body.burning()), 0x7f];
        packet[1..5].copy_from_slice(&self.id.to_be_bytes());
        packet
    }
    fn update_tag(&self, tag: &mut Tags) {
        for (key, v) in [("Pos", self.pos), ("Motion", self.motion)] {
            tag.insert(key.into(), Value::List(v.map(Value::Double).to_vec()));
        }
        tag.insert("OnGround".into(), Value::Byte(i8::from(self.grounded)));
        tag.insert("KousakaRuntimeId".into(), Value::Int(self.id));
        if let VehicleBody::Boat(hull) = self.body {
            tag.insert("Fire".into(), Value::Short(hull.fire));
            tag.insert(
                "Rotation".into(),
                Value::List(vec![Value::Float(hull.yaw), Value::Float(0.)]),
            );
        }
        if let VehicleBody::Furnace(engine) = self.body {
            engine.write(tag);
        }
    }
    fn native(&self) -> Value {
        let name = if self.body.is_boat() {
            "Boat"
        } else {
            "Minecart"
        };
        let mut tag = Tags::from([
            ("id".into(), Value::String(name.into())),
            ("Air".into(), Value::Short(300)),
            ("Fire".into(), Value::Short(-1)),
            ("FallDistance".into(), Value::Float(0.)),
            ("Rotation".into(), Value::List(vec![Value::Float(0.); 2])),
        ]);
        if !self.body.is_boat() {
            tag.insert("Type".into(), Value::Int(i32::from(self.body.kind()) - 10));
        }
        if self.body == VehicleBody::Chest {
            tag.insert("Items".into(), Value::List(Vec::new()));
        }
        self.update_tag(&mut tag);
        Value::Compound(tag)
    }
    fn sync(&mut self, world: &World, out: &mut MobEvents, end: bool) {
        let flag = self.burn_flag();
        MovingObject {
            id: self.id,
            kind: self.body.kind(),
            pos: self.pos,
            motion: self.motion,
            yaw: match self.body {
                VehicleBody::Boat(hull) => hull.angle(),
                _ => 0,
            },
        }
        .track(
            world,
            &mut self.viewers,
            out,
            (self.ticks >= 3).then_some(1),
            end,
            // Only the engine includes its lit status in a fresh spawn.
            // An already burning boat sends subsequent changes and damage.
            if self.body.burning() && !self.body.is_boat() {
                &flag
            } else {
                &[]
            },
        );
        if !end && self.lit != self.body.burning() {
            out.packets.push((column(self.pos), flag.to_vec()));
            self.lit = self.body.burning();
        }
        if self.ticks >= 3 {
            self.ticks = 0;
        }
    }
    fn impact(&mut self, damage: i32) {
        self.damage += damage.max(1) * 10;
        self.rocking = 10;
        self.direction *= -1;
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
    pub(super) fn index_vehicles(&mut self, key: Coord, col: &mut Column) {
        let Some(Value::List(rows)) = col.extra.get_mut("Entities") else {
            return;
        };
        for row in rows {
            let Value::Compound(tag) = row else {
                continue;
            };
            let Some(Value::String(name)) = tag.get("id") else {
                continue;
            };
            let body = match (name.as_str(), tag.get("Type").and_then(Value::as_i64)) {
                ("Boat", _) => VehicleBody::Boat(Hull::read(tag)),
                ("Minecart", Some(0)) => VehicleBody::Passenger,
                ("Minecart", Some(1)) => VehicleBody::Chest,
                ("Minecart", Some(2)) => VehicleBody::Furnace(Engine::read(tag)),
                _ => continue,
            };
            let (Some(pos), Some(motion)) =
                (read_vector(tag, "Pos"), vector_components(tag, "Motion"))
            else {
                continue;
            };
            if column(pos) != key {
                continue;
            }
            let id = self.entity_id();
            let mut vehicle = Vehicle::new(id, pos, body);
            vehicle.motion = motion.map(|n| if n.abs() <= 10. { n } else { 0. });
            vehicle.grounded = tag.get("OnGround").and_then(Value::as_i64) == Some(1);
            tag.insert("KousakaRuntimeId".into(), Value::Int(id));
            self.vehicles.insert(id, vehicle);
        }
    }
    pub(super) fn forget_vehicles(&mut self, key: Coord) {
        self.vehicles.retain(|_, c| column(c.pos) != key);
    }
    pub fn place_cart(
        &mut self,
        action: &Interaction,
        pose: &Pose,
        name: &str,
        state: &mut PlayerState,
        slot: usize,
    ) -> Result<bool> {
        let body = match state.slots[slot].as_ref().map(|i| i.id) {
            Some(328) => VehicleBody::Passenger,
            Some(342) => VehicleBody::Chest,
            Some(343) => VehicleBody::Furnace(Engine::default()),
            _ => return Ok(false),
        };
        if !action.in_reach || action.face.is_none() {
            return Ok(false);
        }
        let p = action.target;
        let key = p.column();
        if !self.load(key)? || !rail::track(self.block(p).0) {
            return Ok(false);
        }
        let cart = Vehicle::new(
            self.entity_id(),
            [
                f64::from(p.x) + 0.5,
                f64::from(p.y) + 0.85,
                f64::from(p.z) + 0.5,
            ],
            body,
        );
        self.launch_vehicle(cart, pose, name, state, slot)?;
        Ok(true)
    }
    fn launch_vehicle(
        &mut self,
        vehicle: Vehicle,
        pose: &Pose,
        name: &str,
        state: &mut PlayerState,
        slot: usize,
    ) -> Result<()> {
        let key = column(vehicle.pos);
        let mut chunk = self.columns[&key].clone();
        chunk.level.entities()?.push(vehicle.native());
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
        self.vehicles.insert(vehicle.id, vehicle);
        *state = edited;
        Ok(())
    }
    pub(super) fn cart_detectors(&self) -> BTreeSet<BlockPos> {
        let mut occupied = BTreeSet::new();
        for cart in self.vehicles.values().filter(|c| !c.body.is_boat()) {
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
    pub(crate) fn step_vehicles(
        &mut self,
        ticks: u32,
        players: &[MobPlayer],
    ) -> Result<VehicleUpdate> {
        let mut update = VehicleUpdate::default();
        let mut active = Vec::new();
        for mut vehicle in self.vehicles.values().cloned().collect::<Vec<_>>() {
            if let Some(passenger) = vehicle.passenger
                && !self.passenger_alive(passenger.id)
            {
                vehicle.passenger = None;
            }
            vehicle.sync(self, &mut update.events, false);
            if vehicle.viewers.is_empty() && vehicle.rider.is_none() {
                self.vehicles.insert(vehicle.id, vehicle);
            } else {
                active.push(vehicle);
            }
        }
        // Runtime IDs descend in insertion order. A later vehicle sees earlier movement.
        active.sort_unstable_by_key(|c| std::cmp::Reverse(c.id));
        let mut nearby = contact::Neighborhood::new(self, &active);
        for _ in 0..ticks.min(32) {
            for i in 0..active.len() {
                if active[i].damage > 40 {
                    continue;
                }
                let previous_damage = active[i].damage;
                active[i].damage = (active[i].damage - 1).max(0);
                active[i].rocking = (active[i].rocking - 1).max(0);
                let old = column(active[i].pos);
                if let VehicleBody::Boat(hull) = active[i].body {
                    if hull.broken {
                        continue;
                    }
                    active[i].expose_hull(self);
                    if active[i].damage > 40 {
                        continue;
                    }
                    let others = nearby.obstacles(self, &active, i);
                    let seat = Self::passenger_position(&active[i]);
                    active[i].float_tick(self, &others, players)?;
                    nearby.touch_mobs(&mut active[i], &others);
                    // Keep the seat immediately before impact, including
                    // when several motion ticks share one server update.
                    if let Some(seat) = seat
                        && matches!(active[i].body, VehicleBody::Boat(h) if h.broken)
                    {
                        update
                            .exits
                            .insert(active[i].id, VehicleExit::HullImpact(seat));
                    }
                } else {
                    let others = nearby.obstacles(self, &active, i);
                    active[i].move_tick(self, players, &others)?;
                    nearby.touch_mobs(&mut active[i], &others);
                }
                let c = &mut active[i];
                if let VehicleBody::Furnace(ref mut engine) = c.body {
                    engine.tick();
                }
                c.ticks += 1;
                let (webbed, hazard) = c.contacts(self);
                c.webbed = webbed;
                if let Some(block) = hazard {
                    c.impact(1);
                    if let VehicleBody::Boat(hull) = &mut c.body
                        && block != 81
                    {
                        hull.fire = if hull.fire <= 0 {
                            160
                        } else {
                            hull.fire.saturating_add(1)
                        };
                    }
                }
                if c.damage > 40 {
                    continue;
                }
                let settling = c.body.is_boat() && previous_damage > 0;
                if (c.ticks.is_multiple_of(3) && (c.rocking == 10 || settling))
                    || (settling && c.damage == 0)
                {
                    update.events.packets.push((column(c.pos), c.wobble()));
                }
                nearby.resolve(self, &mut active, i, old);
            }
        }
        for mut c in active {
            let id = c.id;
            let Some(saved) = self.vehicles.get(&id) else {
                continue;
            };
            let before = (saved.pos, saved.motion, saved.grounded, saved.body);
            if c.damage > 40 || matches!(c.body, VehicleBody::Boat(hull) if hull.broken) {
                self.break_vehicle(&mut c, column(before.0), &mut update)?;
                continue;
            }
            if before != (c.pos, c.motion, c.grounded, c.body) {
                let old = column(before.0);
                let index =
                    object::record(&self.columns[&old].level, id).context("missing vehicle")?;
                if c.pos[1] < -64. {
                    let mut chunk = self.columns[&old].clone();
                    chunk.level.entities()?.remove(index);
                    self.save_batch([&chunk])?;
                    self.entity_removed(old, index);
                    self.columns.insert(old, chunk);
                    c.sync(self, &mut update.events, true);
                    self.vehicles.remove(&id);
                    continue;
                }
                self.store_object(old, column(c.pos), index, |tag| c.update_tag(tag))?;
            }
            if let Some(passenger) = c.passenger
                && !passenger.boarding
            {
                let [x, y, z] = c.pos;
                self.move_cart_passenger(passenger.id, [x, y - 0.3, z])?;
            }
            c.sync(self, &mut update.events, false);
            self.vehicles.insert(id, c);
        }
        Ok(update)
    }
    pub(crate) fn push_vehicles(
        &mut self,
        contacts: &[super::piston::PistonContact],
    ) -> Result<MobEvents> {
        let mut events = MobEvents::default();
        let ids: Vec<_> = self.vehicles.keys().copied().collect();
        for id in ids {
            let vehicle = &self.vehicles[&id];
            let start = vehicle.pos;
            let half = if vehicle.body.is_boat() {
                boat::HALF
            } else {
                [0.49, 0.35, 0.49]
            };
            let pos = self.pushed_position(contacts, start, half, false)?;
            if pos == start {
                continue;
            }
            let old = column(start);
            let index =
                object::record(&self.columns[&old].level, id).context("missing pushed vehicle")?;
            let mut moved = self.vehicles[&id].clone();
            // The actuator displaces the hull or chassis without applying
            // steering, changing its heading or detaching the passenger.
            moved.pos = pos;
            self.store_object(old, column(pos), index, |tag| moved.update_tag(tag))?;
            moved.sync(self, &mut events, false);
            self.vehicles.insert(id, moved);
        }
        Ok(events)
    }

    fn break_vehicle(
        &mut self,
        vehicle: &mut Vehicle,
        key: Coord,
        update: &mut VehicleUpdate,
    ) -> Result<()> {
        self.dismantle_vehicle(vehicle, key)?;
        if vehicle.rider.is_some() {
            update
                .exits
                .entry(vehicle.id)
                .or_insert_with(|| VehicleExit::Dismount(vehicle.exit()));
        }
        vehicle.sync(self, &mut update.events, true);
        self.vehicles.remove(&vehicle.id);
        Ok(())
    }

    pub(crate) fn strike_vehicle(
        &mut self,
        id: i32,
        feet: [f64; 3],
        damage: i16,
    ) -> Result<Option<VehicleUpdate>> {
        let Some(mut vehicle) = self.vehicles.get(&id).cloned() else {
            return Ok(None);
        };
        let mut update = VehicleUpdate::default();
        if !vehicle.in_reach(feet) {
            return Ok(Some(update));
        }
        vehicle.impact(i32::from(damage));
        let key = column(vehicle.pos);
        if vehicle.damage > 40 {
            self.break_vehicle(&mut vehicle, key, &mut update)?;
        } else {
            update.events.packets.push((key, vehicle.wobble()));
            self.vehicles.insert(id, vehicle);
        }
        Ok(Some(update))
    }
}

impl World {
    pub(super) fn carries_mob(&self, id: i32) -> bool {
        self.vehicles
            .values()
            .any(|v| v.passenger.is_some_and(|seat| seat.id == id))
    }
    pub(crate) fn board_vehicle(
        &mut self,
        vehicle_id: i32,
        player: i32,
        feet: [f64; 3],
    ) -> Option<[f64; 3]> {
        let vehicle = self.vehicles.get_mut(&vehicle_id)?;
        if vehicle.rider.is_some()
            || !matches!(vehicle.body, VehicleBody::Passenger | VehicleBody::Boat(_))
            || !vehicle.in_reach(feet)
        {
            return None;
        }
        vehicle.passenger = None;
        vehicle.rider = Some(player);
        Self::passenger_position(vehicle)
    }
    fn passenger_position(vehicle: &Vehicle) -> Option<[f64; 3]> {
        let [x, y, z] = vehicle.pos;
        vehicle.rider.map(|_| {
            if let VehicleBody::Boat(hull) = vehicle.body {
                let yaw = f64::from(hull.yaw).to_radians();
                [x + 0.4 * yaw.cos(), y - 0.8, z + 0.4 * yaw.sin()]
            } else {
                [x, y - 0.8, z]
            }
        })
    }
    pub(crate) fn occupied_vehicle(&self, vehicle_id: i32, player: i32) -> Option<[f64; 3]> {
        self.vehicles
            .get(&vehicle_id)
            .filter(|c| c.rider == Some(player))
            .and_then(Self::passenger_position)
    }
    pub(crate) fn leave_vehicle(&mut self, vehicle_id: i32, player: i32) -> Option<[f64; 3]> {
        let vehicle = self
            .vehicles
            .get_mut(&vehicle_id)
            .filter(|c| c.rider == Some(player))?;
        vehicle.rider = None;
        Some(vehicle.exit())
    }
}
