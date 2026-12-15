mod action;
mod bed;
mod life;
mod melee;
mod vehicle;
pub(crate) use melee::MeleeStrike;
mod potion;
use action::{Action, action};
pub use life::Life;
pub(crate) use life::{Cause, Hit, WeaponImpact};
pub(crate) use potion::{Dose, Effect, SplashHit};
mod admin;
mod ground;
mod mob;
mod window;
use crate::{
    inventory::{Item, PlayerState, slot_packet, window_items},
    protocol::{message, put_string, send},
    world::{BlockPos, Container, Coord, Dimension, Interaction, SurvivalEdit, View, World},
};
use anyhow::{Result, ensure};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    sync::broadcast,
    time::{self, Instant},
};
use window::{ContainerUpdate, ContainerWindow};

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct Pose {
    pub pos: [f64; 3],
    pub look: [f32; 2],
}
// The 1.2.5 client subtracts its single-precision eye height when reconstructing feet.
const EYE_HEIGHT: f64 = 1.62_f32 as f64;
impl Pose {
    fn column(&self) -> Coord {
        (
            (self.pos[0].floor() as i32).div_euclid(16),
            (self.pos[2].floor() as i32).div_euclid(16),
        )
    }
    fn correction(&self) -> Vec<u8> {
        let [x, y, z] = self.pos;
        let mut out = vec![0x0d];
        for v in [x, y + EYE_HEIGHT, y, z] {
            out.extend(v.to_be_bytes());
        }
        for v in self.look {
            out.extend(v.to_be_bytes());
        }
        out.push(0);
        out
    }
    fn fixed(&self, out: &mut Vec<u8>) {
        for v in self.pos {
            out.extend(((v * 32.0).floor() as i32).to_be_bytes());
        }
        for v in self.look {
            out.push((v.rem_euclid(360.) * 256. / 360.) as u8);
        }
    }
    fn reaches(&self, p: BlockPos) -> bool {
        let [x, y, z] = self.pos;
        (x - f64::from(p.x) - 0.5).powi(2)
            + (y + 1.62 - f64::from(p.y) - 0.5).powi(2)
            + (z - f64::from(p.z) - 0.5).powi(2)
            <= 36.0
    }
}
enum Impact {
    Potion(SplashHit),
    Pearl([f64; 3]),
}
struct Avatar {
    potion_color: i32,
    flags: u8,
    air: i16,
    bed: Option<bed::Sleeper>,
    name: String,
    pose: Pose,
    moved: bool,
    last_position: Option<Instant>,
    alive: bool,
    hits: tokio::sync::mpsc::Sender<life::Hit>,
    impacts: tokio::sync::mpsc::Sender<Impact>,
    shifted: tokio::sync::watch::Sender<()>,
    riding: Option<i32>,
    kick: tokio::sync::watch::Sender<Option<String>>,
    seen: HashSet<i32>,
    equipment: Equipment,
}
impl Avatar {
    fn spawn(
        id: i32,
        name: &str,
        pose: &Pose,
        equipment: Equipment,
        air: i16,
        flags: u8,
        color: i32,
    ) -> Vec<u8> {
        let mut out = vec![0x14];
        out.extend(id.to_be_bytes());
        put_string(&mut out, name);
        pose.fixed(&mut out);
        out.extend(equipment.0[0].0.max(0).to_be_bytes());
        out.extend(equipment.packets(id, None));
        if flags != 0 {
            out.extend(crate::protocol::flags_packet(id, flags));
        }
        if color != 0 {
            out.extend(potion::color_packet(id, color));
        }
        if air != 300 {
            out.extend(life::air_packet(id, air));
        }
        out
    }
}
#[derive(Clone, Copy, PartialEq)]
struct Equipment([(i16, i16); 5]);
impl Equipment {
    fn from_inventory(inv: &PlayerState, selected: usize) -> Self {
        Self(std::array::from_fn(|slot| {
            let index = if slot == 0 { selected } else { 9 - slot };
            inv.slots[index]
                .as_ref()
                .map_or((-1, 0), |item| (item.id, item.damage))
        }))
    }
    fn packets(self, id: i32, previous: Option<Self>) -> Vec<u8> {
        let mut out = Vec::new();
        for (slot, (item, damage)) in self.0.into_iter().enumerate() {
            if previous
                .is_some_and(|old| old.0[slot].0 == item && (slot != 0 || old.0[slot].1 == damage))
            {
                continue;
            }
            out.push(5);
            out.extend(id.to_be_bytes());
            out.extend((slot as i16).to_be_bytes());
            out.extend(item.to_be_bytes());
            out.extend(damage.to_be_bytes());
        }
        out
    }
}
#[derive(Clone)]
struct Event {
    exclude: Option<i32>,
    only: Option<i32>,
    column: Option<(Coord, u64)>,
    data: Arc<[u8]>,
}
pub struct Game {
    pub(crate) dimension: Dimension,
    peers: Arc<Mutex<Vec<std::sync::Weak<Game>>>>,
    world: Arc<Mutex<World>>,
    avatars: Mutex<HashMap<i32, Avatar>>,
    events: broadcast::Sender<Event>,
    #[cfg(test)]
    pub(crate) paused_ground_viewer: std::sync::atomic::AtomicI32,
    origin: [i32; 3],
    distance: i32,
    pub spawn_animals: bool,
    pub spawn_monsters: bool,
    fire_spread: bool,
    pub(crate) access: Arc<Mutex<crate::access::Access>>,
    give_players: Vec<String>,
    spawn_protection: u32,
    pub creative: bool,
    pub(crate) difficulty: u8,
    pub level_type: &'static str,
    containers: broadcast::Sender<(ContainerUpdate, Option<i32>)>,
    age: std::sync::atomic::AtomicI64,
    ticks: std::sync::atomic::AtomicI64,
    pub stop: tokio::sync::watch::Sender<bool>,
}
impl Game {
    pub fn new(
        mut world: World,
        cfg: &crate::config::Config,
        parent: Option<&Arc<Game>>,
    ) -> Arc<Self> {
        world.difficulty = cfg.difficulty;
        world.generate_animals = cfg.spawn_animals;
        if cfg.restart_brewing_on_load {
            world.enable_brewing_restarts();
        }
        world.enderman_blocks = cfg.enderman_blocks;
        world.silverfish_blocks = cfg.silverfish_blocks;
        world.dragon_blocks = cfg.dragon_blocks;
        world.enable_sieges(cfg.village_sieges && cfg.spawn_monsters);
        let peers = parent.map(|g| g.peers.clone()).unwrap_or_default();
        let shared = Arc::new(Self {
            peers: Arc::clone(&peers),
            dimension: world.dimension,
            origin: world.spawn,
            creative: world.creative,
            level_type: world.level_type(),
            distance: cfg.view_distance,
            spawn_animals: cfg.spawn_animals,
            spawn_monsters: cfg.spawn_monsters,
            difficulty: cfg.difficulty,
            fire_spread: cfg.fire_spread,
            containers: broadcast::channel(256).0,
            age: parent
                .map_or_else(
                    || world.time(),
                    |g| g.age.load(std::sync::atomic::Ordering::Relaxed),
                )
                .into(),
            ticks: 0.into(),
            #[cfg(test)]
            paused_ground_viewer: 0.into(),
            access: parent.map_or_else(
                || Arc::new(Mutex::new(crate::access::Access::new(cfg))),
                |g| g.access.clone(),
            ),
            give_players: cfg.give_players.clone(),
            spawn_protection: cfg.spawn_protection,
            stop: parent
                .map(|g| g.stop.clone())
                .unwrap_or_else(|| tokio::sync::watch::channel(false).0),
            world: Arc::new(Mutex::new(world)),
            avatars: Mutex::default(),
            events: broadcast::channel(512).0,
        });
        peers.lock().unwrap().push(Arc::downgrade(&shared));
        shared
    }
    fn dimensions(&self) -> Vec<Arc<Game>> {
        self.peers
            .lock()
            .unwrap()
            .iter()
            .filter_map(std::sync::Weak::upgrade)
            .collect()
    }
    fn announce(&self, packet: Vec<u8>) {
        for game in self.dimensions() {
            game.publish(None, packet.clone());
        }
    }
    pub(crate) fn flush_pending(&self) -> Result<()> {
        self.world.lock().unwrap().finish_pending()
    }
    pub(crate) fn saved_dimension(&self, name: &str) -> Result<Dimension> {
        Ok(self
            .world
            .lock()
            .unwrap()
            .player(name)?
            .map(|(_, inv)| inv.dimension)
            .unwrap_or_default())
    }
    fn publish(&self, exclude: Option<i32>, data: Vec<u8>) {
        let _ = self.events.send(Event {
            exclude,
            only: None,
            column: None,
            data: data.into(),
        });
    }

    fn equip(&self, id: i32, inventory: &PlayerState, selected: usize) {
        let mut avatars = self.avatars.lock().unwrap();
        let av = avatars.get_mut(&id).unwrap();
        let value = Equipment::from_inventory(inventory, selected);
        if value == av.equipment {
            return;
        }
        let data: Arc<[u8]> = value.packets(id, Some(av.equipment)).into();
        av.equipment = value;
        if data.is_empty() {
            return;
        }
        for (&other, av) in avatars.iter() {
            if av.seen.contains(&id) {
                let _ = self.events.send(Event {
                    exclude: None,
                    only: Some(other),
                    column: None,
                    data: data.clone(),
                });
            }
        }
    }
    async fn stream_to(&self, id: i32, pose: Pose, view: &View) -> Result<Option<(View, Vec<u8>)>> {
        let world = self.world.clone();
        let old = view.clone();
        let distance = self.distance;
        tokio::task::spawn_blocking(move || {
            world
                .lock()
                .unwrap()
                .view(id, pose.column(), distance, &old)
        })
        .await?
    }

    fn living_players(&self) -> Vec<crate::world::MobPlayer> {
        self.avatars
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, a)| a.alive)
            .map(|(&id, a)| crate::world::MobPlayer {
                id,
                pos: a.pose.pos,
                held: a.equipment.0[0].0,
                look: a.pose.look,
                name: a.name.clone(),
            })
            .collect()
    }
    #[cfg(test)]
    pub(crate) fn replay_village_pair(&self, seed: u64) -> Result<bool> {
        let players = self.living_players();
        let mut world = self.world.lock().unwrap();
        let clock = self.ticks.load(std::sync::atomic::Ordering::Relaxed);
        let mobs = world.loaded_mobs().collect::<Vec<_>>();
        world.village_families(&mobs, &players, 1, clock, seed)?;
        Ok(world.has_village_pair())
    }
    #[cfg(test)]
    pub(crate) fn replay_guardians(&self, seed: u64) -> Result<bool> {
        let players = self.living_players();
        let mut world = self.world.lock().unwrap();
        let mobs = world.loaded_mobs().collect::<Vec<_>>();
        world.village_guardian(&mobs, &players, 1, seed)
    }
    #[cfg(test)]
    pub(crate) fn replay_aquatic(&self, seed: u64) -> Result<()> {
        let players = self.living_players();
        self.world.lock().unwrap().spawn_squid(&players, seed)
    }
    #[cfg(test)]
    pub(crate) fn replay_group(&self, seed: u64, hostile: bool) -> Result<()> {
        for game in self.dimensions() {
            let players = game.living_players();
            if !players.is_empty() {
                let mut w = game.world.lock().unwrap();
                let day = game.age.load(std::sync::atomic::Ordering::Relaxed);
                if hostile {
                    w.frequent_group(&players, day, true, seed)?;
                } else {
                    w.spawn_group(&players, day, false, seed)?;
                }
            }
        }
        Ok(())
    }
    fn sync_weather(&self, world: &mut World, clock: i64) {
        if self.dimension == Dimension::Overworld {
            world.weather.advance_to(clock, |raining| {
                self.announce(vec![0x46, if raining { 1 } else { 2 }, 0]);
            });
        }
    }

    pub fn simulate(&self, ticks: i32, furnace_ticks: u32, clock: i64) {
        let positions = self.living_players();
        let mut world = self.world.lock().unwrap();
        self.sync_weather(&mut world, clock);
        let day = self.age.load(std::sync::atomic::Ordering::Relaxed);
        if self.dimension == Dimension::Overworld {
            match world.lightning_ticks(ticks, &positions) {
                Ok(events) => self.mob_events(&mut world, events),
                Err(e) => eprintln!("Lightning tick: {e}"),
            }
        }
        let publish = |step, revision, result: Result<crate::world::Updates>| match result {
            Ok(updates) => {
                for (key, packet) in updates.changes {
                    let _ = self.events.send(Event {
                        exclude: None,
                        only: None,
                        column: Some((key, revision)),
                        data: packet.into(),
                    });
                }
            }
            Err(e) => eprintln!("{step} tick: {e}"),
        };
        if self.dimension == Dimension::Overworld {
            let winter = world.winter_ticks(
                ticks,
                &positions,
                day as u64 ^ (clock as u64).rotate_left(32),
            );
            publish("Winter", world.revision, winter);
        }
        match world.step_vehicles(ticks.max(0) as u32, &positions) {
            Ok(update) => {
                self.advance_riders(&mut world, update.exits);
                self.mob_events(&mut world, update.events);
            }
            Err(e) => eprintln!("Vehicle tick: {e}"),
        }
        let switches =
            world.switch_ticks(ticks, &positions.iter().map(|p| p.pos).collect::<Vec<_>>());
        publish("Switch", world.revision, switches);
        match world.step_falling(ticks) {
            Ok(events) => self.mob_events(&mut world, events),
            Err(e) => eprintln!("Falling block: {e}"),
        }
        match world.step_tnt(ticks.max(0) as u32, &positions) {
            Ok(events) => self.mob_events(&mut world, events),
            Err(e) => eprintln!("TNT tick: {e}"),
        }
        for pos in world.ready_dispensers(ticks) {
            match world.dispense(pos) {
                Ok(events) => {
                    if !events.packets.is_empty() {
                        let _ = self.containers.send((ContainerUpdate::Block(pos), None));
                    }
                    self.mob_events(&mut world, events);
                }
                Err(e) => eprintln!("Dispenser at {pos:?}: {e}"),
            }
        }
        #[cfg(test)]
        let piston_ticks = world.piston_tick_budget.as_mut().map_or(ticks, |budget| {
            let step = ticks.min(*budget);
            *budget -= step;
            step
        });
        #[cfg(not(test))]
        let piston_ticks = ticks;
        let contacts = world.piston_contacts(piston_ticks);
        if !contacts.is_empty() {
            if let Err(e) = world.push_ground_items(&contacts) {
                eprintln!("Piston item contact: {e}");
            }
            match world.push_vehicles(&contacts) {
                Ok(events) => self.mob_events(&mut world, events),
                Err(e) => eprintln!("Piston vehicle contact: {e}"),
            }
            self.advance_riders(&mut world, Default::default());
            if let Err(e) = world.push_mobs(&contacts) {
                eprintln!("Piston creature contact: {e}");
            }
            let mut avatars = self.avatars.lock().unwrap();
            for av in avatars
                .values_mut()
                .filter(|a| a.alive && a.bed.is_none() && a.riding.is_none())
            {
                match world.pushed_position(&contacts, av.pose.pos, [0.3, 0.9, 0.3], true) {
                    Ok(pos) if pos != av.pose.pos => {
                        av.pose.pos = pos;
                        av.moved = true;
                        av.shifted.send_replace(());
                    }
                    Err(e) => eprintln!("Piston player contact: {e}"),
                    _ => {}
                }
            }
        }
        let pistons = world.piston_ticks(piston_ticks);
        publish("Piston", world.revision, pistons);
        if let Err(e) = world.tick_paintings(ticks.max(0) as u32) {
            eprintln!("Painting tick: {e}");
        }
        let flames = world.crystal_fire();
        publish("End crystal", world.revision, flames);
        let fires = world.fire_ticks(ticks, self.fire_spread);
        publish("Fire", world.revision, fires);
        let fluids = world.fluid_ticks(ticks);
        publish("Fluid", world.revision, fluids);
        if let Err(e) = world.move_drops(ticks.max(0) as u32, &positions) {
            eprintln!("Item motion: {e}");
        }
        if !positions.is_empty() {
            match world.step_reactions(ticks.max(0) as u32, &positions) {
                Ok(events) => self.mob_events(&mut world, events),
                Err(e) => eprintln!("Mob reactions: {e}"),
            }
        }
        let fishing = world.step_fishing(ticks.max(0) as u32, &positions);
        self.mob_events(&mut world, fishing);
        match world.step_eyes(ticks.max(0) as u32) {
            Ok(events) => self.mob_events(&mut world, events),
            Err(e) => eprintln!("Eye of Ender tick: {e}"),
        }
        match world.step_projectiles(ticks.max(0) as u32, &positions) {
            Ok(events) => self.mob_events(&mut world, events),
            Err(e) => eprintln!("Projectile tick: {e}"),
        }
        if furnace_ticks > 0
            && let Err(e) = world.populate(
                &positions,
                day,
                clock,
                self.spawn_animals,
                self.spawn_monsters,
            )
        {
            eprintln!("Natural spawning: {e}");
        }
        match world.step_mobs(ticks.max(0) as u32, &positions, clock, day) {
            Ok(events) => self.mob_events(&mut world, events),
            Err(e) => eprintln!("Mob tick: {e}"),
        }
        for (p, instrument, pitch) in world.take_notes() {
            self.play_nearby(p, p.action_packet(instrument, pitch));
        }
        if furnace_ticks == 0 {
            return;
        }
        if !positions.is_empty() {
            match getrandom::u64() {
                Ok(seed) => {
                    match world.tick_spawners(
                        &positions,
                        furnace_ticks,
                        day,
                        self.spawn_animals,
                        self.spawn_monsters && self.difficulty != 0,
                        seed,
                    ) {
                        Ok(packets) if !packets.is_empty() => {
                            world.revision += 1;
                            for (key, data) in packets {
                                let _ = self.events.send(Event {
                                    exclude: None,
                                    only: None,
                                    column: Some((key, world.revision)),
                                    data: data.into(),
                                });
                            }
                        }
                        Err(e) => eprintln!("Spawner tick: {e}"),
                        _ => (),
                    }
                    if let Err(e) = self.advance_plants(&mut world, furnace_ticks, day, seed) {
                        eprintln!("Vegetation tick: {e}");
                    }
                }
                Err(e) => eprintln!("Vegetation randomness: {e}"),
            }
        }
        if let Err(e) = world.age_drops(furnace_ticks) {
            eprintln!("Dropped items: {e}");
        }
        for station in world.loaded_stations() {
            let (pos, changes) = match station {
                Container::Brewing(p) => (
                    p,
                    world
                        .brew(p, furnace_ticks)
                        .map(|changed| changed.then(crate::world::Updates::default)),
                ),
                Container::Furnace(p) => (p, world.heat_furnace(p, furnace_ticks)),
                _ => continue,
            };
            match changes {
                Ok(Some(updates)) => {
                    for (key, packet) in updates.changes {
                        let _ = self.events.send(Event {
                            exclude: None,
                            only: None,
                            column: Some((key, world.revision)),
                            data: packet.into(),
                        });
                    }
                    let _ = self.containers.send((ContainerUpdate::Block(pos), None));
                }
                Err(e) => eprintln!("Container tick at {pos:?}: {e}"),
                Ok(None) => {}
            }
        }
    }

    fn play_records(&self, records: Vec<(BlockPos, i16)>) {
        for (p, disc) in records {
            self.play_nearby(p, crate::protocol::world_effect(p, 1005, disc.into()));
        }
    }
    fn play_nearby(&self, p: BlockPos, data: Vec<u8>) {
        let packet: Arc<[u8]> = data.into();
        for (&id, player) in self.avatars.lock().unwrap().iter() {
            let [x, y, z] = player.pose.pos;
            if (x - f64::from(p.x)).powi(2)
                + (y - f64::from(p.y)).powi(2)
                + (z - f64::from(p.z)).powi(2)
                < 64. * 64.
            {
                let _ = self.events.send(Event {
                    only: Some(id),
                    exclude: None,
                    column: None,
                    data: packet.clone(),
                });
            }
        }
    }
    fn mob_events(&self, world: &mut World, events: crate::world::MobEvents) {
        if !events.packets.is_empty() {
            world.revision += 1;
            for (key, data) in events.packets {
                let _ = self.events.send(Event {
                    exclude: None,
                    only: None,
                    column: Some((key, world.revision)),
                    data: data.into(),
                });
            }
        }
        for (id, data) in events.targeted {
            let _ = self.events.send(Event {
                exclude: None,
                only: Some(id),
                column: None,
                data: data.into(),
            });
        }
        self.play_records(events.records);
        if !events.hits.is_empty() || !events.doses.is_empty() || !events.pearls.is_empty() {
            let avatars = self.avatars.lock().unwrap();
            for (id, dose) in events.doses {
                if let Some(target) = avatars.get(&id) {
                    let _ = target.impacts.try_send(Impact::Potion(dose));
                }
            }
            for (id, pos) in events.pearls {
                if let Some(target) = avatars.get(&id)
                    && target.alive
                {
                    let _ = target.impacts.try_send(Impact::Pearl(pos));
                }
            }
            for (id, hit) in events.hits {
                if let Some(target) = avatars.get(&id) {
                    let _ = target.hits.try_send(hit);
                }
            }
        }
    }
    fn advance_plants(&self, world: &mut World, ticks: u32, day: i64, seed: u64) -> Result<()> {
        let updates = world.plant_ticks(ticks, day, seed, self.fire_spread)?;
        self.publish_changes(world, updates);
        Ok(())
    }

    fn publish_changes(&self, world: &World, updates: crate::world::Updates) {
        for (key, packet) in updates.changes {
            let _ = self.events.send(Event {
                exclude: None,
                only: None,
                column: Some((key, world.revision)),
                data: packet.into(),
            });
        }
    }
    #[cfg(test)]
    pub(crate) fn replay_lava(&self, cells: &[crate::world::BlockPos]) -> Result<()> {
        let mut world = self.world.lock().unwrap();
        let updates = world.replay_lava(cells)?;
        self.publish_changes(&world, updates);
        Ok(())
    }
    #[cfg(test)]
    pub(crate) fn replay_winter(&self, ticks: i32, seed: u64) -> Result<()> {
        let players = self.living_players();
        let mut world = self.world.lock().unwrap();
        let updates = world.winter_ticks(ticks, &players, seed)?;
        self.publish_changes(&world, updates);
        Ok(())
    }
    #[cfg(test)]
    pub(crate) fn replay_lightning(&self, seed: u64) -> Result<()> {
        let players = self.living_players();
        let mut w = self.world.lock().unwrap();
        w.seed_storm(seed);
        let events = w.lightning_ticks(1, &players)?;
        self.mob_events(&mut w, events);
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn seed_lava(&self, seed: u64) {
        self.world.lock().unwrap().lava_rng = crate::world::random::Draw(seed);
    }

    #[cfg(test)]
    pub(crate) fn seed_pasture(&self, seed: u64) {
        self.world.lock().unwrap().pasture_rng = crate::world::random::Draw(seed);
    }

    #[cfg(test)]
    pub(crate) fn seed_food(&self, seed: u64) {
        self.world.lock().unwrap().food_rng = crate::world::random::Draw(seed);
    }
    #[cfg(test)]
    pub(crate) fn seed_equipment_loot(&self, seed: u64) {
        self.world.lock().unwrap().equipment_loot_rng = crate::world::random::Draw(seed);
    }
    #[cfg(test)]
    pub(crate) fn piston_tick_budget(&self, ticks: Option<i32>) {
        self.world.lock().unwrap().piston_tick_budget = ticks;
    }

    #[cfg(test)]
    pub(crate) fn seed_fishing(&self, seed: u64) {
        self.world.lock().unwrap().fishing_rng = crate::world::random::Draw(seed);
    }

    #[cfg(test)]
    pub(crate) fn seed_sieges(&self, seed: u64) {
        self.world.lock().unwrap().seed_sieges(seed);
    }

    #[cfg(test)]
    pub(crate) fn seed_roses(&self, seed: u64) {
        self.world.lock().unwrap().rose_rng = crate::world::random::Draw(seed);
    }

    #[cfg(test)]
    pub(crate) fn seed_carry(&self, seed: u64) {
        self.world.lock().unwrap().carry_rng = crate::world::random::Draw(seed);
    }

    #[cfg(test)]
    pub(crate) fn seed_colony(&self, seed: u64) {
        self.world.lock().unwrap().colony_rng = crate::world::random::Draw(seed);
    }

    #[cfg(test)]
    pub(crate) fn seed_scatter(&self, seed: u64) {
        self.world.lock().unwrap().scatter_rng = crate::world::random::Draw(seed);
    }

    #[cfg(test)]
    pub(crate) fn seed_fire(&self, seed: u64) {
        self.world.lock().unwrap().fire_rng = crate::world::random::Draw(seed);
    }

    #[cfg(test)]
    pub(crate) fn seed_pets(&self, seed: u64) {
        self.world.lock().unwrap().pet_rng = crate::world::random::Draw(seed);
    }
    #[cfg(test)]
    pub(crate) fn replay_plant_ticks(&self, seed: u64) -> Result<()> {
        for game in self.dimensions() {
            let mut w = game.world.lock().unwrap();
            game.advance_plants(
                &mut w,
                200,
                game.age.load(std::sync::atomic::Ordering::Relaxed),
                seed,
            )?;
        }
        Ok(())
    }
    pub fn tick(&self, age: i64) {
        self.ticks.store(age, std::sync::atomic::Ordering::Relaxed);
        let mut avatars = self.avatars.lock().unwrap();
        let previous = self.age.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let players: Vec<_> = avatars
            .iter()
            .map(|(&id, a)| {
                (
                    id,
                    a.pose,
                    a.moved,
                    a.name.clone(),
                    a.equipment,
                    a.alive,
                    a.bed,
                    a.air,
                    a.flags,
                    a.potion_color,
                )
            })
            .collect();
        for (&viewer, av) in avatars.iter_mut() {
            let center = av.pose.column();
            let mut packet = Vec::new();
            for (id, pose, moved, name, equipment, alive, bed, air, flags, color) in &players {
                if *id == viewer {
                    continue;
                }
                let col = pose.column();
                let visible = *alive
                    && (center.0 - col.0).abs() <= self.distance
                    && (center.1 - col.1).abs() <= self.distance;
                if visible && av.seen.insert(*id) {
                    packet.extend(Avatar::spawn(
                        *id, name, pose, *equipment, *air, *flags, *color,
                    ));
                    if let Some(sleeper) = bed {
                        packet.extend(sleeper.packet(*id));
                    }
                } else if visible && *moved {
                    packet.push(0x22);
                    packet.extend(id.to_be_bytes());
                    pose.fixed(&mut packet);
                } else if !visible && av.seen.remove(id) {
                    packet.push(0x1d);
                    packet.extend(id.to_be_bytes());
                }
            }
            if !packet.is_empty() {
                let _ = self.events.send(Event {
                    exclude: None,
                    only: Some(viewer),
                    column: None,
                    data: packet.into(),
                });
            }
            av.moved = false;
        }
        if age % 20 == 0 && !avatars.is_empty() {
            let mut packet = vec![4];
            packet.extend(previous.wrapping_add(1).to_be_bytes());
            self.publish(None, packet);
        }
    }

    fn valid_pose(&self, pose: &Pose) -> bool {
        let [x, y, z] = pose.pos;
        x.abs() < 30_000_000.
            && z.abs() < 30_000_000.
            && (-4096.0..=256.0).contains(&y)
            && pose.look.iter().all(|v| v.is_finite())
    }

    // The original checks the clicked block, including when placing across the edge.
    fn protected(&self, name: &str, p: BlockPos) -> bool {
        self.spawn_protection != 0
            && self.dimension == Dimension::Overworld
            && p.x
                .abs_diff(self.origin[0])
                .max(p.z.abs_diff(self.origin[2]))
                <= self.spawn_protection
            && !self.access.lock().unwrap().operator(Some(name))
    }

    async fn restore_block(&self, p: BlockPos, pose: Pose) -> Result<Vec<u8>> {
        Ok(match self.material(p, pose, None).await? {
            Some((block, meta)) => p.packet(block as u8, meta),
            None => Vec::new(),
        })
    }

    async fn build(
        self: &Arc<Self>,
        actor: Builder<'_>,
        p: BlockPos,
        edit: BlockEdit,
    ) -> Result<(Vec<u8>, Option<BlockPos>, Option<Container>, bool)> {
        let (face, mined) = match edit {
            BlockEdit::Use(face) => (Some(face), None),
            BlockEdit::Mine(block) => (None, block),
            BlockEdit::Bite(_) => (Some(1), None),
        };
        let world = self.world.clone();
        let Builder {
            name,
            pose,
            selected,
            inventory,
        } = actor;
        // Check again when a pending Survival dig finishes after a role change.
        if face != Some(255) && self.protected(name, p) {
            let mut correction = self.restore_block(p, pose).await?;
            if let Some(next) = face.and_then(|f| p.adjacent(f)) {
                correction.extend(self.restore_block(next, pose).await?);
                correction.extend(slot_packet(
                    selected as i16,
                    inventory.slots[selected].as_ref(),
                ));
            }
            return Ok((correction, None, None, false));
        }
        let mut inv = inventory.clone();
        let old = inv.slots[selected].clone();
        let name = name.to_ascii_lowercase();
        let creative = self.creative;
        let channel = self.events.clone();
        let containers = self.containers.clone();
        let game = self.clone();
        let (result, edited) = tokio::task::spawn_blocking(move || {
            let mut world = world.lock().unwrap();
            let held = inv.slots[selected]
                .as_ref()
                .and_then(Item::block)
                .unwrap_or((0, 0));
            // Aimed lily use also targets the cell just above source water.
            // Reuse ordinary placement so support, spending and saving agree.
            let p = if face == Some(255) && held.0 == 111 {
                let Some(source) = world.lily_source(&pose)? else {
                    return Ok(((Vec::new(), None, None, false), inv));
                };
                if game.protected(&name, source) {
                    let mut correction = slot_packet(selected as i16, inv.slots[selected].as_ref());
                    if let Some(top) = source.adjacent(1) {
                        let (id, meta) = world.block(top);
                        correction.extend(top.packet(id as u8, meta));
                    }
                    return Ok(((correction, None, None, false), inv));
                }
                source
            } else {
                p
            };
            let action = Interaction {
                target: p,
                face,
                held,
                yaw: pose.look[0],
                feet: pose.pos,
                in_reach: pose.reaches(p),
            };
            let target =
                (face.is_some_and(|f| f < 6) && action.in_reach && world.load(p.column())?)
                    .then(|| world.block(p));
            // A stale dig-start may never activate a replacement block.
            if let BlockEdit::Bite(meta) = edit
                && target != Some((92, meta))
            {
                return Ok(((Vec::new(), None, None, false), inv));
            }
            let bed = matches!(target, Some((26, _)));
            let mut updates = if matches!(target, Some((122, _)))
                || (matches!(mined, Some((122, _)))
                    && action.in_reach
                    && world.load(p.column())?
                    && Some(world.block(p)) == mined)
            {
                world.move_dragon_egg(p)?
            } else if let Some((92, meta)) = target {
                world.eat_cake(p, meta, &name, &pose, &mut inv)?
            } else if face == Some(255) && inv.slots[selected].as_ref().is_some_and(|s| s.id == 381)
            {
                world.cast_eye(&pose, &name, &mut inv, selected)?
            } else if face == Some(255) && inv.slots[selected].as_ref().is_some_and(|s| s.id == 374)
            {
                world.fill_bottle(&pose, &name, &mut inv, selected)?
            } else if face == Some(255) && inv.slots[selected].as_ref().is_some_and(|s| s.id == 333)
            {
                world.launch_boat(&pose, &name, &mut inv, selected)?;
                Default::default()
            } else if face == Some(255) && held.0 != 111 {
                world.use_bucket(&pose, &name, &mut inv, selected)?
            } else if let Some((118, level)) = target {
                world.use_cauldron(p, level, &pose, &name, &mut inv, selected)?
            } else if matches!(target, Some((25, _))) {
                world.tune_note(p)?;
                Default::default()
            } else if let Some(update) =
                world.use_jukebox(&action, &pose, &name, &mut inv, selected)?
            {
                update
            } else if bed
                || world.place_painting(&action, &pose, &name, &mut inv, selected)?
                || world.place_cart(&action, &pose, &name, &mut inv, selected)?
                || world.spawn_egg(&action, &pose, &name, &mut inv, selected)?
            {
                Default::default()
            } else if let Some(result) =
                world.insert_eye(&action, &pose, &name, &mut inv, selected)?
            {
                result
            } else if let Some(result) = world.ignite(&action, &pose, &name, &mut inv, selected)? {
                result
            } else if let Some(result) = world.tend(&action, &pose, &name, &mut inv, selected)? {
                result
            } else {
                let context = (!creative).then_some(SurvivalEdit {
                    name: &name,
                    pose: &pose,
                    selected,
                    inventory: &mut inv,
                    mined,
                });
                world.interact(action, context)?
            };
            if inv.slots[selected] != old {
                updates
                    .correction
                    .extend(slot_packet(selected as i16, inv.slots[selected].as_ref()));
            }
            if !updates.changes.is_empty() {
                let _ = containers.send((ContainerUpdate::Block(p), None));
            }
            for (key, packet) in updates.changes {
                let _ = channel.send(Event {
                    exclude: None,
                    only: None,
                    column: Some((key, world.revision)),
                    data: packet.into(),
                });
            }
            game.play_records(updates.records);
            Ok::<_, anyhow::Error>((
                (updates.correction, updates.sign, updates.container, bed),
                inv,
            ))
        })
        .await??;
        *inventory = edited;
        Ok(result)
    }
    async fn material(
        &self,
        p: BlockPos,
        pose: Pose,
        dig_face: Option<u8>,
    ) -> Result<Option<(u16, u8)>> {
        if !pose.reaches(p) {
            return Ok(None);
        }
        let world = self.world.clone();
        let events = self.events.clone();
        tokio::task::spawn_blocking(move || {
            let mut w = world.lock().unwrap();
            if !w.load(p.column())? {
                return Ok(None);
            }
            if let Some(face) = dig_face
                && let Some(updates) = w.extinguish(p, face)?
            {
                for (key, data) in updates.changes {
                    let _ = events.send(Event {
                        exclude: None,
                        only: None,
                        column: Some((key, w.revision)),
                        data: data.into(),
                    });
                }
                return Ok(None);
            }
            if dig_face.is_some() && !w.creative && w.block(p).0 == 25 {
                w.play_note(p);
            }
            Ok(Some(w.block(p)))
        })
        .await?
    }
}

struct Builder<'a> {
    name: &'a str,
    pose: Pose,
    selected: usize,
    inventory: &'a mut PlayerState,
}
enum BlockEdit {
    Use(u8),
    Mine(Option<(u16, u8)>),
    Bite(u8),
}
struct Mining {
    pos: BlockPos,
    block: (u16, u8),
    held: Option<Item>,
    due: Instant,
    pending: bool,
}
// Explicit arm animation is separate from block damage and tool speed.
fn swing_interval(effects: &[Effect]) -> i64 {
    let haste = i64::from(Effect::potency(effects, 3));
    if haste > 0 {
        (7 - haste).max(1)
    } else {
        7 + 2 * i64::from(Effect::potency(effects, 4))
    }
}

async fn finish_dig(
    game: &Arc<Game>,
    id: i32,
    builder: Builder<'_>,
    p: BlockPos,
    material: Option<(u16, u8)>,
) -> Result<Vec<u8>> {
    let (correction, _, _, _) = game
        .build(
            Builder {
                inventory: &mut *builder.inventory,
                ..builder
            },
            p,
            BlockEdit::Mine(material),
        )
        .await?;
    game.equip(id, builder.inventory, builder.selected);
    Ok(correction)
}
struct Presence<'a> {
    game: &'a Game,
    id: i32,
}
impl Drop for Presence<'_> {
    fn drop(&mut self) {
        let mut avatars = self.game.avatars.lock().unwrap();
        avatars.remove(&self.id);
        let mut out = vec![0x1d];
        out.extend(self.id.to_be_bytes());
        let data: Arc<[u8]> = out.into();
        for (&viewer, av) in avatars.iter_mut() {
            if av.seen.remove(&self.id) {
                let _ = self.game.events.send(Event {
                    exclude: None,
                    only: Some(viewer),
                    column: None,
                    data: data.clone(),
                });
            }
        }
        drop(avatars);
        let mut world = self.game.world.lock().unwrap();
        let events = world.stop_fishing(self.id);
        self.game.mob_events(&mut world, events);
        world.leave_view(self.id);
    }
}

#[derive(Default)]
pub(crate) struct Keepalive {
    pending: Option<i32>,
    counter: i32,
}
#[derive(Default)]
struct PortalContact {
    entered: Option<Instant>,
    outside: Option<Instant>,
    cooldown: bool,
}
impl PortalContact {
    fn update(&mut self, inside: bool) -> bool {
        if inside {
            self.outside = None;
            !self.cooldown
                && self.entered.get_or_insert_with(Instant::now).elapsed() >= Duration::from_secs(4)
        } else {
            self.entered = None;
            if self.cooldown
                && self.outside.get_or_insert_with(Instant::now).elapsed()
                    >= Duration::from_millis(500)
            {
                self.cooldown = false;
            }
            false
        }
    }
}
pub(crate) struct Transfer {
    pub dimension: Dimension,
    source: Dimension,
    origin: Pose,
    selected: usize,
    inventory: PlayerState,
}
pub async fn run(
    game: &Arc<Game>,
    id: i32,
    name: &str,
    input: &mut (impl AsyncRead + Unpin),
    out: &mut (impl AsyncWrite + Unpin),
    arrival: Option<Transfer>,
    keepalive: &mut Keepalive,
) -> Result<Option<Transfer>> {
    let state = game.clone();
    let transferred = arrival.is_some();
    let portal_arrival = arrival.as_ref().is_some_and(|t| {
        t.inventory.life.health > 0
            && (t.source == Dimension::Nether || t.dimension == Dimension::Nether)
    });
    let selected = arrival.as_ref().map_or(36, |t| t.selected);
    let username = name.to_owned();
    let kick = game.access.lock().unwrap().kick_signal(name);
    let (hits, mut damage) = tokio::sync::mpsc::channel(16);
    let (impacts, mut impacts_rx) = tokio::sync::mpsc::channel(32);
    let (init, mut events, mut pose, mut inventory, mut view) =
        tokio::task::spawn_blocking(move || {
            let mut world = state.world.lock().unwrap();
            let [x, y, z] = state.origin;
            let spawn = Pose {
                pos: [
                    f64::from(x) + 0.5,
                    f64::from(y) + EYE_HEIGHT,
                    f64::from(z) + 0.5,
                ],
                look: [0.; 2],
            };
            let key = username.to_ascii_lowercase();
            let (mut pose, mut inventory) = if let Some(transfer) = arrival {
                let mut inv = transfer.inventory;
                if inv.life.health == 0 {
                    let bed = inv.bed_spawn;
                    inv = PlayerState::empty();
                    inv.bed_spawn = bed;
                }
                if state.dimension == Dimension::Overworld && !portal_arrival {
                    inv.flying = false;
                }
                inv.life.fall = 0.;
                inv.dimension = state.dimension;
                let pose = if state.dimension == Dimension::End || portal_arrival {
                    let (pose, updates) = if portal_arrival {
                        world.prepare_nether_arrival(transfer.origin, &key, &inv)?
                    } else {
                        world.prepare_end_arrival(&key, &inv)?
                    };
                    for (column, data) in updates.changes {
                        let _ = state.events.send(Event {
                            exclude: None,
                            only: None,
                            column: Some((column, world.revision)),
                            data: data.into(),
                        });
                    }
                    pose
                } else {
                    let mut home = Pose {
                        pos: [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5],
                        look: [0.; 2],
                    };
                    if let Some(b) = inv.bed_spawn {
                        if world.bed_head(b)?.is_some()
                            && let Some(pos) = world.bed_exit(b)?
                        {
                            home.pos = pos;
                        } else {
                            inv.bed_spawn = None;
                        }
                    }
                    world.clear_spawn(&mut home)?;
                    world.save_player(&key, &home, &inv)?;
                    home
                };
                (pose, inv)
            } else {
                world.player(&key)?.unwrap_or_else(|| {
                    (
                        spawn,
                        if state.creative {
                            PlayerState::starter()
                        } else {
                            PlayerState::empty()
                        },
                    )
                })
            };
            let reset_pose = !state.valid_pose(&pose);
            if reset_pose || state.creative {
                inventory.life.fall = 0.;
            }
            if reset_pose {
                pose = spawn;
            }
            world.release_grid(&pose, &username.to_ascii_lowercase(), &mut inventory)?;
            let mut init = Vec::new();
            if transferred {
                if state.dimension == Dimension::Overworld && !portal_arrival {
                    crate::protocol::respawn_abilities(&mut init, state.creative);
                }
                init.push(9);
                init.extend((state.dimension as i32).to_be_bytes());
                init.extend([state.difficulty, u8::from(state.creative)]);
                init.extend(256u16.to_be_bytes());
                put_string(&mut init, state.level_type);
            }
            if !transferred {
                init.push(6);
                for v in state.origin {
                    init.extend(v.to_be_bytes());
                }
                init.extend(crate::protocol::abilities(state.creative, inventory.flying));
            }
            if !state.creative || inventory.life.health < 20 {
                init.extend(inventory.life.packet());
            }
            init.push(4);
            init.extend(
                state
                    .age
                    .load(std::sync::atomic::Ordering::Relaxed)
                    .to_be_bytes(),
            );
            if world.weather.raining() {
                init.extend([0x46, 1, 0]);
            }
            let (view, chunks) =
                match world.view(id, pose.column(), state.distance, &View::new())? {
                    Some(v) => v,
                    None => {
                        pose = spawn;
                        world
                            .view(id, spawn.column(), state.distance, &View::new())?
                            .expect("validated spawn")
                    }
                };
            world.clear_spawn(&mut pose)?;
            init.extend(chunks);
            init.extend(pose.correction());
            init.extend(inventory.packets());
            if inventory.life.xp.total > 0 || transferred {
                init.extend(inventory.life.xp.packet());
            }
            if inventory.cursor.is_some() {
                init.extend(inventory.cursor_packet());
            }
            let mut avatars = state.avatars.lock().unwrap();
            let events = state.events.subscribe();
            let mut seen = HashSet::new();
            for (other, avatar) in avatars.iter() {
                if avatar.alive && view.contains_key(&avatar.pose.column()) {
                    init.extend(Avatar::spawn(
                        *other,
                        &avatar.name,
                        &avatar.pose,
                        avatar.equipment,
                        avatar.air,
                        avatar.flags,
                        avatar.potion_color,
                    ));
                    if let Some(b) = avatar.bed {
                        init.extend(b.packet(*other));
                    }
                    seen.insert(*other);
                }
            }
            if !state.creative && inventory.life.air != 300 {
                init.extend(life::air_packet(id, inventory.life.air));
            }
            let burning = !state.creative && inventory.life.health > 0 && inventory.life.fire > 0;
            if burning {
                init.extend(crate::protocol::flags_packet(id, 1));
            }
            let color = inventory.potion_color();
            for e in &inventory.effects {
                init.extend(e.packet(id));
            }
            if color != 0 {
                init.extend(potion::color_packet(id, color));
            }
            let avatar = Avatar {
                potion_color: color,
                flags: u8::from(burning),
                air: inventory.life.air,
                bed: None,
                name: username,
                pose,
                moved: false,
                last_position: None,
                alive: inventory.life.health > 0,
                hits,
                impacts,
                shifted: tokio::sync::watch::channel(()).0,
                riding: None,
                kick,
                seen,
                equipment: Equipment::from_inventory(&inventory, selected),
            };

            avatars.insert(id, avatar);
            Ok::<_, anyhow::Error>((init, events, pose, inventory, view))
        })
        .await??;
    let _presence = Presence { game, id };
    send(out, &init).await?;
    let result = play_loop(
        game,
        id,
        name,
        input,
        out,
        &mut pose,
        &mut inventory,
        &mut events,
        &mut view,
        &mut damage,
        &mut impacts_rx,
        transferred,
        portal_arrival,
        selected,
        keepalive,
    )
    .await;
    game.leave_riding_session(id);
    if !matches!(result, Ok(Some(_))) {
        let avatars = game.avatars.lock().unwrap();
        if let Some(av) = avatars.get(&id).filter(|a| a.alive) {
            pose = av.pose;
        }
    }
    let world = game.world.clone();
    if let Some((next, anchor, _)) = game.wake(id, true).await? {
        pose = next;
        inventory.bed_spawn = anchor;
    }
    let key = name.to_ascii_lowercase();
    let inventory = tokio::task::spawn_blocking(move || {
        let mut w = world.lock().unwrap();
        w.release_grid(&pose, &key, &mut inventory)?;
        w.save_player(&key, &pose, &inventory)?;
        Ok::<_, anyhow::Error>(inventory)
    })
    .await??;
    Ok(result?.map(|(dimension, selected)| Transfer {
        dimension,
        source: game.dimension,
        origin: pose,
        selected,
        inventory,
    }))
}

#[allow(clippy::too_many_arguments)]
async fn play_loop(
    game: &Arc<Game>,
    id: i32,
    name: &str,
    input: &mut (impl AsyncRead + Unpin),
    out: &mut (impl AsyncWrite + Unpin),
    pose: &mut Pose,
    inventory: &mut PlayerState,
    events: &mut broadcast::Receiver<Event>,
    view: &mut View,
    damage: &mut tokio::sync::mpsc::Receiver<life::Hit>,
    impacts_rx: &mut tokio::sync::mpsc::Receiver<Impact>,
    mut awaiting_respawn_position: bool,
    portal_arrival: bool,
    mut selected: usize,
    keepalive: &mut Keepalive,
) -> Result<Option<(Dimension, usize)>> {
    let mut stop = game.stop.subscribe();
    let (mut kicked, mut displaced) = {
        let avatars = game.avatars.lock().unwrap();
        (
            avatars[&id].kick.subscribe(),
            avatars[&id].shifted.subscribe(),
        )
    };
    let mut survival = life::Survival::default();
    let mut ground = ground::GroundView::default();
    let mut mobs = mob::MobView::default();
    let mut portal = PortalContact {
        cooldown: portal_arrival,
        ..Default::default()
    };
    let mut sleeping = false;
    let mut credits = false;
    let mut maps = crate::world::MapView::default();
    let mut map_ticks = time::interval(Duration::from_millis(50));
    map_ticks.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
    let mut pickups = time::interval(Duration::from_millis(150));
    pickups.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
    let mut window: Option<ContainerWindow> = None;
    let mut window_id = 0u8;
    let mut containers = game.containers.subscribe();
    let mut pending_sign = None;
    let mut rejected = None;
    let mut next_swing = 0;
    let mut last_click = None;
    let mut mining: Option<Mining> = None;
    let mut pending_strike: Option<(i32, tokio::sync::oneshot::Receiver<bool>)> = None;
    let mut timer = time::interval_at(
        Instant::now() + Duration::from_secs(10),
        Duration::from_secs(10),
    );
    timer.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
    let gate_transfer = awaiting_respawn_position;
    let mut rate_window = Instant::now();
    let mut count = 0;
    loop {
        // Retain the same read future across outbound events, even in the middle of a string.
        let read = action(input);
        tokio::pin!(read);
        let incoming = loop {
            let awaiting_hit = pending_strike.is_some();
            tokio::select! {
                _=async {let _=stop.wait_for(|done|*done).await;} => {send(out,&message(0xff,"Server shutting down")).await?;return Ok(None);}
                reason = async { kicked.wait_for(|v|v.is_some()).await.map(|r|r.as_ref().unwrap().clone()) } => {
                    send(out,&message(0xff,&reason?)).await?; return Ok(None);
                }
                v=&mut read, if !awaiting_hit => break v?,
                accepted=async {(&mut pending_strike.as_mut().unwrap().1).await.unwrap_or(false)}, if awaiting_hit => {
                    let (target,_) = pending_strike.take().unwrap();
                    if accepted {
                        let players = game.living_players();
                        let world = game.world.clone();
                        tokio::task::spawn_blocking(move || {
                            world.lock().unwrap().alert_wolves(&players,id,target);
                        }).await?;
                        let packet = game.finish_melee(id, inventory, selected);
                        if !packet.is_empty() { send(out, &packet).await?; }
                    }
                }
                Ok(())=displaced.changed()=>{
                    let shifted=game.avatars.lock().unwrap()[&id].pose;
                    if shifted.column() != pose.column()
                        && let Some((next, packets)) = game.stream_to(id, shifted, view).await?
                    {
                        send(out, &packets).await?;
                        *view = next;
                    }
                    // The client follows the visible piston or vehicle locally.
                    *pose=shifted;
                }
                _=async {
                    if let Some(m) = mining.as_ref().filter(|m| m.pending) {time::sleep_until(m.due).await;}
                    else {std::future::pending::<()>().await;}
                } => {
                    let m = mining.take().unwrap();
                    if inventory.life.health>0 && !sleeping && !credits && !awaiting_respawn_position
                        && inventory.slots[selected] == m.held && pose.reaches(m.pos) {
                        let changes=finish_dig(game,id,Builder{name,pose:*pose,selected,inventory},m.pos,Some(m.block)).await?;
                        if !changes.is_empty(){send(out,&changes).await?;}
                    }
                }
                event=containers.recv()=>{
                    if let Some(w)=&window{
                        let relevant=match event{Ok((change,except))=>except!=Some(id) && w.affected(change),Err(_)=>true};
                        if relevant{
                            if let Some(state)=w.snapshot(game,inventory).await?{send(out,&state).await?;}
                            else{send(out,&[0x65,w.id]).await?;ground::release_grid(game,*pose,name,inventory).await?;window=None;rejected=None;}
                        }
                    }
                }
                Some(impact)=impacts_rx.recv()=>{
                    if credits || inventory.life.health==0 {continue;}
                    let packet=match impact {
                        Impact::Potion(dose)=>survival.receive_splash(game,inventory,id,name,*pose,dose).await?,
                        Impact::Pearl(pos)=>{
                            let dest=Pose{pos,look:pose.look};
                            if sleeping || !game.valid_pose(&dest) {continue;}
                            if dest.column()!=pose.column(){
                                let Some((next, packets))=game.stream_to(id,dest,view).await? else {continue;};
                                send(out,&packets).await?;
                                *view=next;
                            }
                            if let Some(w)=&window && !w.usable(game,&dest){
                                send(out,&[0x65,w.id]).await?;
                                ground::release_grid(game,dest,name,inventory).await?;
                                window=None;
                                rejected=None;
                            }
                            *pose=dest;
                            inventory.life.fall=0.;
                            mining=None;
                            {
                                let mut avatars=game.avatars.lock().unwrap();
                                let avatar=avatars.get_mut(&id).unwrap();
                                avatar.pose=dest;
                                avatar.moved=true;
                            }
                            awaiting_respawn_position=true;
                            send(out,&dest.correction()).await?;
                            survival.damage(game,id,name,dest,inventory,Cause::Fall.hit(5)).await?
                        }
                    };
                    if !packet.is_empty(){send(out,&packet).await?;}
                }
                Some(mut hit)=damage.recv()=>{
                    if credits {continue;}
                    let Some(damage)=hit.damage.after_resistance(inventory) else {continue;};
                    hit.damage=damage;
                    if sleeping && survival.can_take_damage(game, inventory) && let Some((next,anchor,packet))=game.wake(id,true).await? {
                        *pose=next;inventory.bed_spawn=anchor;sleeping=false;send(out,&packet).await?;
                    }
                    let new_impact = survival.can_take_damage(game,inventory);
                    let ignite = hit.weapon.fire>0 && new_impact;
                    let fresh = ignite && inventory.life.fire<=0;
                    if ignite {inventory.life.fire=inventory.life.fire.max(hit.weapon.fire);}
                    let mut packet=survival.damage(game,id,name,*pose,inventory,hit.damage).await?;
                    if let Some(receipt)=hit.receipt.take() { let _=receipt.send(!packet.is_empty()); }
                    if !packet.is_empty() {
                        let effect=hit.weapon.particles(id);
                        if !effect.is_empty() { game.player_event(id,effect.clone());packet.extend(effect); }
                    }
                    if fresh && inventory.life.health>0 && let Some(flags)=game.set_flag(id,1,true){packet.extend(flags);}
                    if new_impact && !packet.is_empty() && inventory.life.health>0 {
                        let velocity=hit.velocity(*pose);
                        game.player_event(id,crate::protocol::velocity(id,velocity));
                        packet.extend(crate::protocol::velocity(id,velocity));
                    }
                    if !packet.is_empty(){send(out,&packet).await?;game.equip(id, inventory, selected);}
                }
                _=map_ticks.tick(), if maps.active() || inventory.slots.iter().flatten().any(|s|s.id==358)=>{
                    let mut ids=Vec::new();
                    let held=inventory.slots[selected].as_ref().filter(|s|s.id==358).map(|s|s.damage);
                    for item in inventory.slots.iter().flatten().filter(|s|s.id==358){
                        let k=(item.damage,Some(item.damage)==held);
                        if !ids.contains(&k){ids.push(k);}
                    }
                    let current=*pose;
                    let world=game.world.clone();
                    let (next,data)=tokio::task::spawn_blocking(move||{
                        let data=maps.update(&mut world.lock().unwrap(),id,current,&ids);
                        (maps,data)
                    }).await?;
                    maps=next;
                    let packet=data?;
                    if !packet.is_empty(){send(out,&packet).await?;}
                }
                _=pickups.tick()=>{
                    if credits {continue;}
                    if let Some(w)=&window && matches!(w.container, Container::Cart(_)) && !w.usable(game,pose) {
                        send(out,&[0x65,w.id]).await?;
                        ground::release_grid(game,*pose,name,inventory).await?;
                        window=None;
                        rejected=None;
                    }
                    if sleeping && let Some((next,anchor,packet))=game.wake(id,false).await? {
                        *pose=next;inventory.bed_spawn=anchor;sleeping=false;send(out,&packet).await?;
                    }
                    if game.dimension != Dimension::End && inventory.life.health > 0 && !awaiting_respawn_position {
                        let inside=game.world.lock().unwrap().touches_nether_portal(pose.pos);
                        // Riding through a frame does not count toward the four
                        // seconds of contact needed after dismounting.
                        let on_foot=inside && game.avatars.lock().unwrap()[&id].riding.is_none();
                        if portal.update(on_foot) {
                            let dest = if game.dimension == Dimension::Nether {Dimension::Overworld} else {Dimension::Nether};
                            return Ok(Some((dest,selected)));
                        }
                    }
                    let entities=mobs.update(game,view,id).await?;
                    if !entities.is_empty(){send(out,&entities).await?;}
                    if pose.pos[1]< -64. || !game.creative || survival.meal.is_some() || !inventory.effects.is_empty() {
                        let packet=if pose.pos[1]< -64. {
                            survival.apply_damage(game,id,name,*pose,inventory,Cause::Void.hit(4)).await?
                        } else {survival.tick(game,inventory,selected,id,name,*pose).await?};
                        if !packet.is_empty(){send(out,&packet).await?;game.equip(id, inventory, selected);}
                    }
                    if let Some((mut packet, changed))=ground.update(game, name, id, *pose, view, inventory).await? {
                        if changed {
                            game.equip(id, inventory, selected);
                            if let Some(w)=&window {
                                if let Some(contents)=w.snapshot(game,inventory).await? {packet.extend(contents);}
                            } else {packet.extend(window_items(0,&inventory.slots));}
                        }
                        if !packet.is_empty(){send(out,&packet).await?;}
                    }
                }
                e=events.recv()=>{
                    let event=e?;
                    if event.exclude!=Some(id) && event.only.is_none_or(|target|target==id) && event.column.is_none_or(|(col,rev)|view.get(&col).is_some_and(|&floor|rev>floor)){send(out,&event.data).await?;}
                }
                _=timer.tick()=>{
                    ensure!(keepalive.pending.is_none(),"Keepalive timed out");
                    keepalive.counter=keepalive.counter.wrapping_add(1);keepalive.pending=Some(keepalive.counter);
                    let mut packet=vec![0];packet.extend(keepalive.counter.to_be_bytes());send(out,&packet).await?;
                }
            }
        };
        if rate_window.elapsed() >= Duration::from_secs(1) {
            count = 0;
            rate_window = Instant::now();
        }
        count += 1;
        ensure!(count <= 200, "Too many packets");
        if (credits || inventory.life.health == 0)
            && !matches!(
                incoming,
                Action::Respawn | Action::Exit | Action::Chat(_) | Action::Echo(_)
            )
        {
            continue;
        }
        if sleeping
            && !matches!(
                incoming,
                Action::Exit | Action::Echo(_) | Action::Chat(_) | Action::LeaveBed
            )
        {
            continue;
        }
        if gate_transfer
            && awaiting_respawn_position
            && !matches!(
                incoming,
                Action::Move(..) | Action::Echo(_) | Action::Chat(_) | Action::Exit
            )
        {
            continue;
        }
        let cancel_use = match &incoming {
            Action::Select(slot) => i32::from(*slot) + 36 != selected as i32,
            Action::Creative(slot, _) => i32::from(*slot) == selected as i32,
            Action::InventoryClick(_) | Action::Dig(4, _, _) | Action::Place(_, 0..=5) => true,
            _ => false,
        };
        if cancel_use {
            let using_item = survival.bow.is_some() || survival.meal.is_some();
            survival.bow = None;
            survival.meal = None;
            if using_item && let Some(flags) = game.set_flag(id, 16, false) {
                send(out, &flags).await?;
            }
        }
        if !awaiting_respawn_position && let Action::Move(_, look, grounded) = &incoming {
            if let Some((seated, _)) = game.rider_look(id, *look) {
                pose.look = seated.look;
                inventory.life.fall = 0.;
                survival.grounded = false;
                continue;
            }
            survival.grounded = *grounded;
        }
        match incoming {
            Action::Steer([dx, dz], look) => {
                // Steering can still arrive after a crash or during respawn.
                // With no active seat this has no position to correct.
                if !awaiting_respawn_position
                    && let Some((seated, vehicle)) = game.rider_look(id, look)
                {
                    pose.look = seated.look;
                    inventory.life.fall = 0.;
                    survival.grounded = false;
                    game.world.lock().unwrap().steer_boat(vehicle, id, dx, dz);
                }
            }
            // The client echoes the new feet in a position/look packet. Movement
            // already on the wire belongs to the old avatar until that echo.
            Action::Move(pos, look, _) if awaiting_respawn_position => {
                if look.is_some()
                    && pos
                        .is_some_and(|p| p.iter().zip(pose.pos).all(|(a, b)| (a - b).abs() < 1e-7))
                {
                    awaiting_respawn_position = false;
                }
            }
            Action::LeaveBed if sleeping => {
                if let Some((next, anchor, packet)) = game.wake(id, true).await? {
                    *pose = next;
                    inventory.bed_spawn = anchor;
                    sleeping = false;
                    send(out, &packet).await?;
                }
            }
            Action::Exit => break,
            Action::Echo(v) => {
                ensure!(keepalive.pending == Some(v), "Unexpected keepalive");
                keepalive.pending = None;
            }
            Action::Chat(s) if s.eq_ignore_ascii_case("/kill") => {
                if !credits && survival.can_take_damage(game, inventory) {
                    if sleeping && let Some((next, anchor, packet)) = game.wake(id, true).await? {
                        *pose = next;
                        inventory.bed_spawn = anchor;
                        sleeping = false;
                        send(out, &packet).await?;
                    }
                    let packet = survival
                        .damage(game, id, name, *pose, inventory, Cause::Command.hit(1000))
                        .await?;
                    if !packet.is_empty() {
                        send(out, &packet).await?;
                        game.equip(id, inventory, selected);
                        if inventory.life.health == 0 {
                            game.announce(message(3, &format!("{name} died")));
                        }
                    }
                }
            }
            Action::Chat(s) => {
                if !s.is_empty() && !s.chars().any(char::is_control) {
                    if let Some(command) = s.strip_prefix('/') {
                        let state = game.clone();
                        let sender = name.to_owned();
                        let command = command.to_owned();
                        let replies = tokio::task::spawn_blocking(move || {
                            state.command(Some(&sender), &command)
                        })
                        .await?;
                        for line in replies {
                            send(out, &message(3, &line)).await?;
                        }
                    } else {
                        game.announce(message(3, &format!("<{name}> {s}")));
                    }
                }
            }
            Action::UseEntity(target) if target < 0 && window.is_none() => {
                let cargo = game
                    .world
                    .lock()
                    .unwrap()
                    .cargo_in_reach(target, pose.pos, true);
                if cargo {
                    ground::release_grid(game, *pose, name, inventory).await?;
                    window_id = window_id % 100 + 1;
                    if let Some((w, packets)) =
                        ContainerWindow::open(window_id, Container::Cart(target), game, inventory)
                            .await?
                    {
                        inventory.drop_cursor_on_close = true;
                        send(out, &packets).await?;
                        window = Some(w);
                        rejected = None;
                        last_click = None;
                    }
                    continue;
                }
                let packet = game.use_vehicle(id, target);
                if !packet.is_empty() {
                    send(out, &packet).await?;
                } else if game
                    .tend_engine(target, *pose, name, inventory, selected)
                    .await?
                {
                    game.equip(id, inventory, selected);
                    send(
                        out,
                        &slot_packet(selected as i16, inventory.slots[selected].as_ref()),
                    )
                    .await?;
                }
            }
            Action::UseEntity(target) if window.is_none() => {
                if target >= 1 << 30 {
                    let world = game.world.clone();
                    let state = game.clone();
                    let owner = name.to_owned();
                    let key = name.to_ascii_lowercase();
                    let mut inv = inventory.clone();
                    let pos = *pose;
                    let changed = tokio::task::spawn_blocking(move || {
                        let mut w = world.lock().unwrap();
                        let changed = if let Some(events) =
                            w.use_on_pet((id, target), pos, &owner, &mut inv, selected)?
                        {
                            state.mob_events(&mut w, events);
                            true
                        } else {
                            w.use_on_livestock(target, pos, &key, &mut inv, selected)?
                        };
                        Ok::<_, anyhow::Error>(changed.then_some(inv))
                    })
                    .await??;
                    if let Some(next) = changed {
                        *inventory = next;
                        game.equip(id, inventory, selected);
                        send(out, &window_items(0, &inventory.slots)).await?;
                    }
                }
            }
            Action::Swing => {
                let tick = game.ticks.load(std::sync::atomic::Ordering::Relaxed);
                if tick >= next_swing {
                    next_swing = tick + swing_interval(&inventory.effects);
                    game.player_event(id, crate::protocol::animation(id, 1));
                }
            }
            Action::Flight(flying) => inventory.flying = game.creative && flying,
            Action::MovementFlag(mask, on) => {
                if let Some(flags) = game.set_flag(id, mask, on) {
                    send(out, &flags).await?;
                }
            }
            Action::Attack(target) => {
                let (sprinting, riding) = {
                    let avatars = game.avatars.lock().unwrap();
                    let a = &avatars[&id];
                    (a.flags & 8 != 0, a.riding.is_some())
                };
                let critical = if target >= 0
                    && inventory.life.fall > 0.
                    && !survival.grounded
                    && !riding
                    && inventory.potency(15) == 0
                {
                    let contact = game.contact(*pose).await?;
                    !contact.wet && !contact.climbing
                } else {
                    false
                };
                let strike =
                    MeleeStrike::from_hand(inventory, selected, *pose, sprinting, critical);
                let hit = if target < 0 {
                    let state = game.clone();
                    let from = *pose;
                    let pos = from.pos;
                    tokio::task::spawn_blocking(move || {
                        let mut w = state.world.lock().unwrap();
                        if w.hit_painting(target, pos)? {
                            return Ok(());
                        }
                        if let Some(events) = w.deflect_fireball(target, id, from) {
                            state.mob_events(&mut w, events);
                        } else if let Some(update) =
                            w.strike_vehicle(target, pos, strike.damage_against(0)?)?
                        {
                            if !update.exits.is_empty() {
                                state.advance_riders(&mut w, update.exits);
                            }
                            state.mob_events(&mut w, update.events);
                        } else if let Some(events) =
                            w.strike_crystal(target, pos, &state.living_players())?
                        {
                            state.mob_events(&mut w, events);
                        }
                        Ok::<(), anyhow::Error>(())
                    })
                    .await??;
                    false
                } else if target >= (1 << 30) {
                    mob::attack(game, *pose, name, target, strike).await?
                } else {
                    pending_strike = game
                        .attack(
                            id,
                            target,
                            strike.damage_against(0)?,
                            strike.impact_against(0),
                        )
                        .map(|receipt| (target, receipt));
                    false
                };
                if hit {
                    let packet = game.finish_melee(id, inventory, selected);
                    if !packet.is_empty() {
                        send(out, &packet).await?;
                    }
                }
            }
            Action::Move(pos, look, grounded)
                if pos.is_some() || look.is_some() || (grounded && inventory.life.fall > 0.) =>
            {
                let candidate = Pose {
                    pos: pos.unwrap_or(pose.pos),
                    look: look.unwrap_or(pose.look),
                };
                if game.valid_pose(&candidate)
                    && candidate
                        .pos
                        .iter()
                        .zip(pose.pos)
                        .all(|(a, b)| (a - b).abs() <= 16.)
                    && (candidate.pos == pose.pos
                        || !game
                            .world
                            .lock()
                            .unwrap()
                            .enters_obstacle(pose.pos, candidate.pos))
                {
                    if candidate.column() != pose.column() {
                        let updated = game.stream_to(id, candidate, view).await?;
                        let Some((next, packets)) = updated else {
                            send(out, &pose.correction()).await?;
                            continue;
                        };
                        send(out, &packets).await?;
                        *view = next;
                    }
                    if pos.is_some() {
                        game.avatars
                            .lock()
                            .unwrap()
                            .get_mut(&id)
                            .unwrap()
                            .last_position = Some(Instant::now());
                    }
                    if !grounded {
                        inventory.life.fall += (pose.pos[1] - candidate.pos[1]).max(0.) as f32;
                    }
                    if inventory.life.fall > 0. {
                        let safe = if grounded && game.creative {
                            true
                        } else {
                            let contact = game.contact(candidate).await?;
                            contact.wet || contact.climbing || contact.webbed
                        };
                        if safe {
                            inventory.life.fall = 0.;
                        }
                    }
                    if !game.creative
                        && grounded
                        && inventory.life.fall > 0.0
                        && candidate.pos[1] >= 1.
                        && candidate.pos[1] <= 256.
                    {
                        let floor = BlockPos {
                            x: candidate.pos[0].floor() as i32,
                            y: (candidate.pos[1] - 0.01).floor() as u8,
                            z: candidate.pos[2].floor() as i32,
                        };
                        let floor_id = game.material(floor, candidate, None).await?.map(|v| v.0);
                        if matches!(floor_id, Some(8 | 9)) {
                            inventory.life.fall = 0.;
                        } else if floor_id.is_some_and(|id| {
                            !matches!(id, 0 | 6 | 31 | 32 | 50 | 55 | 59 | 69 | 75..=77)
                        }) {
                            let hit = (inventory.life.fall - 3.).ceil() as i16;
                            inventory.life.fall = 0.;
                            if hit > 0 {
                                let packet = survival
                                    .damage(
                                        game,
                                        id,
                                        name,
                                        candidate,
                                        inventory,
                                        Cause::Fall.hit(hit),
                                    )
                                    .await?;
                                if !packet.is_empty() {
                                    send(out, &packet).await?;
                                }
                            }
                        }
                    }
                    if pos.is_some() && game.world.lock().unwrap().touches_end_portal(candidate.pos)
                    {
                        if inventory.life.health == 0 {
                            continue;
                        }
                        if game.dimension == Dimension::Overworld {
                            return Ok(Some((Dimension::End, selected)));
                        }
                        *pose = candidate;
                        game.avatars.lock().unwrap().get_mut(&id).unwrap().alive = false;
                        credits = true;
                        send(out, &[0x46, 4, 0]).await?;
                        continue;
                    }
                    if pos.is_some()
                        && (portal.entered.is_some() || portal.cooldown)
                        && !game
                            .world
                            .lock()
                            .unwrap()
                            .touches_nether_portal(candidate.pos)
                    {
                        portal.update(false);
                    }
                    if candidate.pos != pose.pos || candidate.look != pose.look {
                        if let Some(w) = &window
                            && !w.usable(game, &candidate)
                        {
                            send(out, &[0x65, w.id]).await?;
                            ground::release_grid(game, candidate, name, inventory).await?;
                            window = None;
                            rejected = None;
                        }
                        if !game.creative {
                            let dx = candidate.pos[0] - pose.pos[0];
                            let dz = candidate.pos[2] - pose.pos[2];
                            inventory.life.exert((dx.hypot(dz) * 0.01) as f32);
                        }
                        *pose = candidate;
                        let mut avatars = game.avatars.lock().unwrap();
                        let avatar = avatars.get_mut(&id).unwrap();
                        avatar.pose = candidate;
                        avatar.moved = true;
                    }
                } else {
                    send(out, &pose.correction()).await?;
                }
            }
            Action::Select(s) => {
                ensure!((0..9).contains(&s), "Invalid hotbar slot");
                if selected != 36 + s as usize {
                    mining = None;
                    survival.meal = None;
                }
                selected = 36 + s as usize;
                game.equip(id, inventory, selected);
            }
            Action::Creative(s, item)
                if game.creative && window.is_none() && (1..45).contains(&s) =>
            {
                if item.as_ref().is_some_and(|i| !(1..=64).contains(&i.count)) {
                    continue;
                }
                inventory.slots[s as usize] = item;
                inventory.update_result();
                game.equip(id, inventory, selected);
                send(out, &slot_packet(s, inventory.slots[s as usize].as_ref())).await?;
            }
            Action::Creative(s, _) if !game.creative && (1..45).contains(&s) => {
                send(out, &slot_packet(s, inventory.slots[s as usize].as_ref())).await?;
            }
            Action::Acknowledge(w, seq, true) if rejected == Some((w, seq)) => {
                rejected = None;
            }
            Action::Close(w) if window.as_ref().is_some_and(|v| v.id == w) => {
                ground::release_grid(game, *pose, name, inventory).await?;
                window = None;
                rejected = None;
                last_click = None;
            }
            Action::Enchant(w, choice) => {
                if let Some(window) = &window
                    && rejected.is_none()
                    && window.id == w
                    && window.usable(game, pose)
                    && let Container::Enchant(table) = window.container
                {
                    let world = game.world.clone();
                    let mut edited = inventory.clone();
                    let key = name.to_ascii_lowercase();
                    let current = *pose;
                    let creative = game.creative;
                    if let Some(edited) = tokio::task::spawn_blocking(move || {
                        world
                            .lock()
                            .unwrap()
                            .enchant(table, &key, &current, &mut edited, choice, creative)
                            .map(|changed| changed.then_some(edited))
                    })
                    .await??
                    {
                        *inventory = edited;
                        let mut packet = inventory.life.xp.packet();
                        if let Some(contents) = window.snapshot(game, inventory).await? {
                            packet.extend(contents);
                        }
                        send(out, &packet).await?;
                    }
                }
            }
            Action::InventoryClick(click) => {
                if rejected.is_some() {
                    continue;
                }
                let transaction = (click.window, click.seq);
                let (accepted, contents) = if let Some(w) = &window {
                    if click.window != w.id {
                        continue;
                    }
                    if last_click == Some(transaction) {
                        (
                            false,
                            w.snapshot(game, inventory).await?.unwrap_or_default(),
                        )
                    } else if let Some(result) =
                        w.click(game, name, *pose, inventory, click, id).await?
                    {
                        result
                    } else {
                        send(out, &[0x65, w.id]).await?;
                        ground::release_grid(game, *pose, name, inventory).await?;
                        window = None;
                        continue;
                    }
                } else {
                    if click.window != 0 {
                        continue;
                    }
                    let accepted = last_click != Some(transaction) && inventory.click(&click);
                    (accepted, window_items(0, &inventory.slots))
                };
                game.equip(id, inventory, selected);
                last_click = Some(transaction);
                if !accepted {
                    rejected = last_click;
                }
                let mut packet = vec![0x6a, transaction.0];
                packet.extend(transaction.1.to_be_bytes());
                packet.push(u8::from(accepted));
                packet.extend(contents);
                packet.extend(inventory.cursor_packet());
                send(out, &packet).await?;
            }
            Action::Dig(5, _, _) => {
                if survival.meal.take().is_some()
                    && let Some(flags) = game.set_flag(id, 16, false)
                {
                    send(out, &flags).await?;
                }
                if let Some((start, slot)) = survival.bow.take()
                    && slot == selected
                    && window.is_none()
                {
                    if let Some(flags) = game.set_flag(id, 16, false) {
                        send(out, &flags).await?;
                    }
                    let state = game.clone();
                    let mut inv = inventory.clone();
                    let owner = name.to_ascii_lowercase();
                    let aim = *pose;
                    let ticks = (start.elapsed().as_millis() / 50).min(20) as u32;
                    *inventory = tokio::task::spawn_blocking(move || {
                        let mut w = state.world.lock().unwrap();
                        let events = w.discharge_bow(id, &owner, aim, &mut inv, selected, ticks)?;
                        state.mob_events(&mut w, events);
                        Ok::<_, anyhow::Error>(inv)
                    })
                    .await??;
                    game.equip(id, inventory, selected);
                    send(out, &window_items(0, &inventory.slots)).await?;
                }
            }
            Action::Dig(4, _, _) if window.is_none() => {
                if let Some(mut item) = inventory.slots[selected].clone() {
                    let mut edited = inventory.clone();
                    if item.count == 1 {
                        edited.slots[selected] = None;
                    } else {
                        edited.slots[selected].as_mut().unwrap().count -= 1;
                    }
                    item.count = 1;
                    ground::drop_item(game, *pose, name, &edited, item).await?;
                    *inventory = edited;
                    game.equip(id, inventory, selected);
                    send(
                        out,
                        &slot_packet(selected as i16, inventory.slots[selected].as_ref()),
                    )
                    .await?;
                }
            }
            Action::Creative(-1, Some(item))
                if game.creative && window.is_none() && (1..=64).contains(&item.count) =>
            {
                ground::drop_item(game, *pose, name, inventory, item).await?;
            }
            Action::Dig(1, _, _) => {
                // The reference still completes a finish packet it already accepted.
                if !mining.as_ref().is_some_and(|m| m.pending) {
                    mining = None;
                }
            }
            Action::Dig(status @ (0 | 2), p, face) => {
                if game.protected(name, p) {
                    mining = None;
                    send(out, &game.restore_block(p, *pose).await?).await?;
                    continue;
                }
                let mut mined = None;
                if status == 0 {
                    let received = Instant::now();
                    mining = None;
                    let Some(mut block) = game.material(p, *pose, Some(face)).await? else {
                        continue;
                    };
                    // A hungry player's initial left click takes a slice.
                    // Continued digging targets the partially eaten block.
                    if block.0 == 92 && !game.creative && inventory.life.food < 20 {
                        let (packet, _, _, _) = game
                            .build(
                                Builder {
                                    name,
                                    pose: *pose,
                                    selected,
                                    inventory,
                                },
                                p,
                                BlockEdit::Bite(block.1),
                            )
                            .await?;
                        if packet.is_empty() {
                            continue;
                        }
                        send(out, &packet).await?;
                        if block.1 >= 5 {
                            continue;
                        }
                        block.1 += 1;
                    }
                    let ticks = if game.creative {
                        None
                    } else if block.0 == 122 {
                        // The initial Survival click relocates the egg.
                        Some(0)
                    } else {
                        let wet = game.contact(*pose).await?.submerged;
                        let affinity = inventory.slots[5]
                            .as_ref()
                            .is_some_and(|i| i.enchantment(6) > 0);
                        let penalty = if wet && !affinity { 5 } else { 1 }
                            * if survival.grounded { 1 } else { 5 };
                        crate::world::mining_ticks(
                            block.0,
                            inventory.slots[selected].as_ref(),
                            penalty,
                        )
                    };
                    if let Some(ticks) = ticks {
                        if ticks > 1 {
                            mining = Some(Mining {
                                pos: p,
                                block,
                                held: inventory.slots[selected].clone(),
                                due: received + Duration::from_millis(u64::from(ticks - 1) * 50),
                                pending: false,
                            });
                            continue;
                        }
                        mined = Some(block);
                    }
                } else if !game.creative
                    && let Some(mut start) = mining.take()
                    && start.pos == p
                    && start.held == inventory.slots[selected]
                {
                    if Instant::now() + Duration::from_millis(20) < start.due {
                        if let Some((id, meta)) = game.material(p, *pose, None).await? {
                            send(out, &p.packet(id as u8, meta)).await?;
                        }
                        start.pending = true;
                        mining = Some(start);
                        continue;
                    }
                    mined = Some(start.block);
                }
                let correction = finish_dig(
                    game,
                    id,
                    Builder {
                        name,
                        pose: *pose,
                        selected,
                        inventory,
                    },
                    p,
                    mined,
                )
                .await?;
                if !correction.is_empty() {
                    send(out, &correction).await?;
                }
            }
            Action::Place(_, 255)
                if window.is_none()
                    && inventory.slots[selected]
                        .as_ref()
                        .is_some_and(|s| s.id == 346) =>
            {
                let game_state = game.clone();
                let mut inv = inventory.clone();
                let owner = name.to_ascii_lowercase();
                let aim = *pose;
                *inventory = tokio::task::spawn_blocking(move || {
                    let mut w = game_state.world.lock().unwrap();
                    let events = w.use_rod(id, &owner, aim, &mut inv, selected)?;
                    game_state.mob_events(&mut w, events);
                    Ok::<_, anyhow::Error>(inv)
                })
                .await??;
                game.equip(id, inventory, selected);
                send(
                    out,
                    &slot_packet(selected as i16, inventory.slots[selected].as_ref()),
                )
                .await?;
            }
            Action::Place(p, face) if face < 6 || face == 255 => {
                if face == 255
                    && window.is_none()
                    && inventory.slots[selected]
                        .as_ref()
                        .is_some_and(|s| s.throw_kind().is_some())
                {
                    let state = game.clone();
                    let mut inv = inventory.clone();
                    let key = name.to_ascii_lowercase();
                    let aim = *pose;
                    *inventory = tokio::task::spawn_blocking(move || {
                        let mut w = state.world.lock().unwrap();
                        let events = w.throw_item(id, &key, aim, &mut inv, selected)?;
                        state.mob_events(&mut w, events);
                        Ok::<_, anyhow::Error>(inv)
                    })
                    .await??;
                    game.equip(id, inventory, selected);
                    send(out, &window_items(0, &inventory.slots)).await?;
                    continue;
                }
                if face == 255
                    && window.is_none()
                    && inventory.slots[selected]
                        .as_ref()
                        .is_some_and(|i| i.id == 261)
                {
                    if game.creative || inventory.slots[9..].iter().flatten().any(|i| i.id == 262) {
                        survival.bow.get_or_insert((Instant::now(), selected));
                        if let Some(flags) = game.set_flag(id, 16, true) {
                            send(out, &flags).await?;
                        }
                    }
                    continue;
                }
                if face == 255
                    && !inventory.slots[selected]
                        .as_ref()
                        .is_some_and(|i| matches!(i.id, 111 | 325..=327 | 333 | 374 | 381))
                {
                    if window.is_none()
                        && survival.start_consuming(inventory, selected, game.creative)
                        && let Some(flags) = game.set_flag(id, 16, true)
                    {
                        send(out, &flags).await?;
                    }
                    continue;
                }
                let (correction, sign, chest, bed) = game
                    .build(
                        Builder {
                            name,
                            pose: *pose,
                            selected,
                            inventory,
                        },
                        p,
                        BlockEdit::Use(face),
                    )
                    .await?;
                game.equip(id, inventory, selected);
                if bed {
                    let (next, packet) = game.use_bed(id, p, *pose).await?;
                    if let Some(next) = next {
                        *pose = next;
                        sleeping = true;
                    }
                    send(out, &packet).await?;
                }
                if let Some(container) = chest {
                    ground::release_grid(game, *pose, name, inventory).await?;
                    inventory.drop_cursor_on_close = matches!(container, Container::Enchant(_));
                    window_id = window_id % 100 + 1;
                    if let Some((w, packets)) =
                        ContainerWindow::open(window_id, container, game, inventory).await?
                    {
                        send(out, &packets).await?;
                        window = Some(w);
                        rejected = None;
                        last_click = None;
                    }
                }
                pending_sign = sign;
                if !correction.is_empty() {
                    send(out, &correction).await?;
                }
            }
            Action::Sign(p, lines) if pending_sign.take() == Some(p) && pose.reaches(p) => {
                let world = game.world.clone();
                let events = game.events.clone();
                tokio::task::spawn_blocking(move || {
                    let mut w = world.lock().unwrap();
                    if let Some(packet) = w.write_sign(p, lines)? {
                        let _ = events.send(Event {
                            exclude: None,
                            only: None,
                            column: Some((p.column(), w.revision)),
                            data: packet.into(),
                        });
                    }
                    Ok::<_, anyhow::Error>(())
                })
                .await??;
            }
            Action::Respawn if credits => return Ok(Some((Dimension::Overworld, selected))),
            Action::Respawn => {
                if inventory.life.health == 0 {
                    if game.dimension != Dimension::Overworld {
                        // Keep the dead dimension record until the Overworld arrival has been committed.
                        return Ok(Some((Dimension::Overworld, 36)));
                    }
                    let (next, world_view, packet) =
                        game.respawn(id, name, inventory, view).await?;
                    *pose = next;
                    *view = world_view;
                    selected = 36;
                    survival = Default::default();
                    mining = None;
                    window = None;
                    rejected = None;
                    ground = Default::default();
                    mobs = Default::default();
                    awaiting_respawn_position = true;
                    send(out, &packet).await?;
                } else if !awaiting_respawn_position {
                    send(out, &pose.correction()).await?;
                }
            }
            _ => {}
        }
    }
    Ok(None)
}
