//! Protocol-29 creatures backed by the Anvil Entities list.
mod brain;
mod breeding;
mod carry;
mod combat;
pub(super) mod dragon;
mod ecology;
mod fleece;
mod following;
mod hook;
mod lightning;
mod loot;
mod packs;
mod pets;
mod pigmen;
mod potion;
mod reaction;
mod shearing;
mod siege;
mod silverfish;
mod snow;
pub(super) mod spawner;
mod squid;
mod traffic;
mod village;
use super::{BlockPos, Column, Coord, Interaction, Tags, View, World, light::opacity};
use crate::{
    inventory::{Item, PlayerState},
    play::Pose,
};
use anyhow::{Context, Result};
pub(crate) use combat::MobEvents;
pub(super) use combat::Projectile;
use fastnbt::Value;
pub(super) use following::{PetPath, YoungPath};
pub(super) use pets::{Lure, WolfOrder};
pub(super) use siege::Chase;
use std::collections::{BTreeMap, HashMap};
pub(super) use village::{Passage, Rose, Sieges, resident};

#[derive(Clone, Copy)]
enum MobAttacker<'a> {
    Player(Pose, &'a str),
    PlayerMelee(Pose, &'a str),
    Entity(i32, Pose),
    IronGolem(i32, Pose),
}

pub(crate) struct MobPlayer {
    pub id: i32,
    pub pos: [f64; 3],
    pub held: i16,
    pub look: [f32; 2],
    pub name: String,
}

// Protocol entity type, native Anvil name and initial health. Golems and the dragon have no eggs.
const SPECIES: &[(u8, &str, i16)] = &[
    (50, "Creeper", 20),
    (51, "Skeleton", 20),
    (52, "Spider", 16),
    (54, "Zombie", 20),
    (55, "Slime", 1),
    (56, "Ghast", 10),
    (57, "PigZombie", 20),
    (58, "Enderman", 40),
    (59, "CaveSpider", 12),
    (60, "Silverfish", 8),
    (61, "Blaze", 20),
    (62, "LavaSlime", 1),
    (63, "EnderDragon", 200),
    (97, "SnowMan", 4),
    (99, "VillagerGolem", 100),
    (90, "Pig", 10),
    (91, "Sheep", 8),
    (92, "Cow", 10),
    (93, "Chicken", 4),
    (94, "Squid", 10),
    (95, "Wolf", 8),
    (96, "MushroomCow", 10),
    (98, "Ozelot", 10),
    (120, "Villager", 20),
];
#[derive(Clone)]
pub struct Mob {
    pub id: i32,
    pub kind: u8,
    effects: Vec<crate::play::Effect>,
    variant: u8,
    flags: u8,
    owner: String,
    health: i32,
    pub pos: [f64; 3],
    yaw: f32,
    pitch: f32,
    head_yaw: f32,
    pub tracked_motion: Option<[f64; 3]>,
    age: i32,
    love: i32,
    saddle: bool,
    riding: bool,
    fire: bool,
    swelling: bool,
    carried_data: u8,
    aggro: bool,
    opponent: String,
}
impl Mob {
    pub(super) fn from_tag(tag: &Tags) -> Option<Self> {
        let Value::String(name) = tag.get("id")? else {
            return None;
        };
        let &(kind, _, hp) = SPECIES.iter().find(|s| s.1 == name)?;
        let num = |k: &str| tag.get(k).and_then(Value::as_i64).unwrap_or(0);
        let owner = match tag.get("Owner") {
            Some(Value::String(s)) => s.clone(),
            _ => String::new(),
        };
        let variant = match kind {
            50 => u8::from(num("powered") != 0),
            58 => num("carried") as u8,
            56 => u8::from((11..20).contains(&num("KousakaGhastAim"))),
            61 => u8::from(matches!(num("KousakaBurst"), -1 | 1..=3)),
            55 | 62 => (num("Size") + 1).clamp(1, 127) as u8,
            91 => num("Color") as u8 & 15 | if num("Sheared") != 0 { 16 } else { 0 },
            98 => num("CatType") as u8,
            99 => u8::from(num("PlayerCreated") != 0),
            120 => num("Profession") as u8,
            _ => 0,
        };
        let id = tag.get("KousakaRuntimeId")?.as_i64()? as i32;
        let Some(Value::List(coords)) = tag.get("Pos") else {
            return None;
        };
        let [Value::Double(x), Value::Double(y), Value::Double(z)] = coords.as_slice() else {
            return None;
        };
        if ![x, y, z].iter().all(|c| c.is_finite())
            || x.abs() > 30_000_000.
            || z.abs() > 30_000_000.
        {
            return None;
        }
        let rotation = |i: usize| match tag.get("Rotation") {
            Some(Value::List(list)) => match list.get(i) {
                Some(Value::Float(v)) if v.is_finite() => *v,
                _ => 0.,
            },
            _ => 0.,
        };
        let yaw = rotation(0);
        Some(Self {
            id,
            kind,
            variant,
            effects: potion::read(tag),
            flags: u8::from(num("Sitting") != 0)
                | (u8::from(num("Angry") != 0) * 2)
                | (u8::from(!owner.is_empty()) * 4),
            owner,
            health: tag
                .get("Health")
                .and_then(Value::as_i64)
                .unwrap_or(i64::from(hp)) as i32,
            pos: [*x, *y, *z],
            yaw,
            head_yaw: yaw,
            tracked_motion: ((matches!(kind, 52 | 59) || tag.contains_key("KousakaLiftPeak"))
                && num("KousakaRecoil") != 0
                && num("KousakaLiftStart") == 0)
                .then(|| reaction::motion(tag)),
            pitch: rotation(1),
            age: tag.get("Age").and_then(Value::as_i64).unwrap_or(0) as i32,
            love: num("InLove").clamp(0, 600) as i32,
            fire: num("Fire") > 0,
            carried_data: (num("carriedData") as u8) & 15,
            swelling: num("KousakaSwelling") != 0,
            aggro: num("Anger") > 0 || num("Angry") != 0,
            opponent: match tag.get("KousakaOpponent") {
                Some(Value::String(s)) => s.clone(),
                _ => String::new(),
            },
            riding: false,
            saddle: tag.get("Saddle").and_then(Value::as_i64) == Some(1),
        })
    }
    fn angle(degrees: f32) -> u8 {
        (degrees.rem_euclid(360.) * 256. / 360.) as u8
    }
    pub fn head_angle(&self) -> u8 {
        Self::angle(self.head_yaw)
    }
    fn eyes(&self) -> [f64; 3] {
        [
            self.pos[0],
            self.pos[1] + 1.7 * self.half_size()[1],
            self.pos[2],
        ]
    }
    fn look_at(&mut self, point: [f64; 3]) {
        let [x, y, z] = self.eyes();
        let dx = point[0] - x;
        let dz = point[2] - z;
        let horizontal = dx.hypot(dz);
        if horizontal > 0.001 {
            self.head_yaw = (-dx.atan2(dz)).to_degrees() as f32;
        }
        self.pitch = (-(point[1] - y).atan2(horizontal)).to_degrees() as f32;
    }
    pub fn fixed(&self) -> ([i32; 3], [u8; 2]) {
        (
            self.pos.map(|n| (n * 32.).floor() as i32),
            [Self::angle(self.yaw), Self::angle(self.pitch)],
        )
    }
    pub fn head_look(&self) -> Vec<u8> {
        let mut packet = vec![0x23];
        packet.extend(self.id.to_be_bytes());
        packet.push(self.head_angle());
        packet
    }
    fn entity_flags(&self) -> u8 {
        u8::from(self.fire) | if self.riding { 4 } else { 0 }
    }
    pub fn spawn(&self) -> Vec<u8> {
        let mut out = vec![0x18];
        out.extend(self.id.to_be_bytes());
        out.push(self.kind);
        let (pos, angles) = self.fixed();
        for n in pos {
            out.extend(n.to_be_bytes());
        }
        out.extend(angles);
        out.push(self.head_angle());
        out.extend([0, self.entity_flags(), 33]);
        out.extend(300i16.to_be_bytes());
        out.push(72);
        out.extend(crate::play::Effect::color(&self.effects).to_be_bytes());
        if matches!(self.kind, 90..=93 | 95 | 96 | 98 | 120) {
            out.push(76);
            out.extend(self.age.to_be_bytes());
        }
        match self.kind {
            50 => out.extend([16, if self.swelling { 1 } else { 255 }, 17, self.variant]),
            99 => out.extend([16, self.variant]),
            63 => {
                out.push(80);
                out.extend(self.health.to_be_bytes());
            }
            52 | 59 => out.extend([16, 0]),
            55 | 56 | 61 | 62 | 91 => out.extend([16, self.variant]),
            58 => out.extend([16, self.variant, 17, self.carried_data]),
            90 => out.extend([16, u8::from(self.saddle)]),
            95 | 98 => {
                out.extend([16, self.flags, 145]);
                crate::protocol::put_string(&mut out, &self.owner);
                if self.kind == 95 {
                    out.push(82);
                    out.extend(self.health.to_be_bytes());
                } else {
                    out.extend([18, self.variant]);
                }
            }
            120 => {
                out.push(80);
                out.extend(i32::from(self.variant).to_be_bytes());
            }
            _ => {}
        }
        out.push(127);
        out
    }
    pub fn state(&self) -> (u8, bool, u8, i32, i32, i32) {
        (
            self.entity_flags(),
            self.swelling,
            if matches!(self.kind, 50 | 56 | 58 | 61 | 91) {
                self.variant
            } else {
                self.flags
            },
            if self.kind == 63 {
                self.health
            } else {
                self.age
            },
            crate::play::Effect::color(&self.effects),
            if self.kind == 58 {
                i32::from(self.carried_data)
            } else if self.kind == 95 {
                self.health
            } else {
                0
            },
        )
    }
    pub fn metadata(&self) -> Vec<u8> {
        let mut p = vec![0x28];
        p.extend(self.id.to_be_bytes());
        p.extend([0, self.entity_flags(), 72]);
        p.extend(crate::play::Effect::color(&self.effects).to_be_bytes());
        if matches!(self.kind, 90..=93 | 95 | 96 | 98 | 120) {
            p.push(76);
            p.extend(self.age.to_be_bytes());
        }
        if self.kind == 63 {
            p.push(80);
            p.extend(self.health.to_be_bytes());
        }
        if self.kind == 50 {
            p.extend([16, if self.swelling { 1 } else { 255 }, 17, self.variant]);
        }
        if self.kind == 58 {
            p.extend([16, self.variant, 17, self.carried_data]);
        }
        if matches!(self.kind, 56 | 61 | 91) {
            p.extend([16, self.variant]);
        }
        if self.kind == 98 {
            p.extend([16, self.flags, 145]);
            crate::protocol::put_string(&mut p, &self.owner);
            p.extend([18, self.variant]);
        }
        if self.kind == 95 {
            p.extend([16, self.flags, 145]);
            crate::protocol::put_string(&mut p, &self.owner);
            p.push(82);
            p.extend(self.health.to_be_bytes());
        }
        p.push(127);
        p
    }
}
fn mob_list(col: &Column) -> impl Iterator<Item = (usize, &Tags, Mob)> {
    let values = match col.extra.get("Entities") {
        Some(Value::List(items)) => items.as_slice(),
        _ => &[],
    };
    values.iter().enumerate().filter_map(|(i, v)| {
        let Value::Compound(t) = v else { return None };
        Some((i, t, Mob::from_tag(t)?))
    })
}
fn tag(pos: [f64; 3], id: i32, species: &(u8, &str, i16)) -> Tags {
    let mut t = Tags::from([
        ("id".into(), Value::String(species.1.into())),
        ("KousakaRuntimeId".into(), Value::Int(id)),
        ("Pos".into(), Value::List(pos.map(Value::Double).to_vec())),
        ("Rotation".into(), Value::List(vec![Value::Float(0.); 2])),
        ("Motion".into(), Value::List(vec![Value::Double(0.); 3])),
        ("Health".into(), Value::Short(species.2)),
        ("Age".into(), Value::Int(0)),
        ("Saddle".into(), Value::Byte(0)),
        ("HurtTime".into(), Value::Short(0)),
        ("DeathTime".into(), Value::Short(0)),
        ("AttackTime".into(), Value::Short(0)),
        ("OnGround".into(), Value::Byte(1)),
        ("FallDistance".into(), Value::Float(0.)),
        ("Fire".into(), Value::Short(-1)),
        ("Air".into(), Value::Short(300)),
    ]);
    if matches!(species.0, 55 | 62) {
        let size = 1i8 << (getrandom::u32().unwrap_or(0) % 3);
        t.insert("Size".into(), Value::Int(i32::from(size) - 1));
        t.insert("Health".into(), Value::Short(i16::from(size).pow(2)));
    }
    t
}
pub(super) fn mooshroom(pos: [f64; 3]) -> Tags {
    // New columns receive their runtime IDs in index_mobs.
    tag(pos, 0, SPECIES.iter().find(|s| s.0 == 96).unwrap())
}
impl World {
    fn mob_id(&mut self, kind: u8) -> i32 {
        // Object spawn transmits a velocity only when the owner ID is positive.
        let id = self.next_mob_id;
        self.next_mob_id = id
            .checked_add(if kind == 63 { 8 } else { 1 })
            .unwrap_or(1 << 30);
        id
    }
    pub(super) fn index_mobs(&mut self, key: Coord, col: &mut Column) -> Result<()> {
        if let Some(Value::List(entities)) = col.extra.get_mut("Entities") {
            for value in entities {
                if let Value::Compound(t) = value
                    && let Some(Value::String(name)) = t.get("id")
                    && let Some(species) = SPECIES.iter().find(|s| s.1 == name)
                {
                    t.remove("KousakaMotionTicks");
                    if species.0 == 57 {
                        // Native Anger survives a save. The prior target does not.
                        t.remove("KousakaOpponent");
                    }
                    let id = self.mob_id(species.0);
                    t.insert("KousakaRuntimeId".into(), Value::Int(id));
                    if t.contains_key("KousakaRecoil") {
                        self.reacting_mobs.insert(id, key);
                    }
                    self.mob_columns.insert(key);
                }
            }
        }
        Ok(())
    }
    pub(super) fn egg_record(&mut self, damage: i16, pos: [f64; 3]) -> Option<Tags> {
        let species = SPECIES
            .iter()
            .find(|s| i16::from(s.0) == damage && !matches!(s.0, 63 | 97 | 99))?;
        Some(tag(pos, self.mob_id(species.0), species))
    }
    pub fn spawn_egg(
        &mut self,
        action: &Interaction,
        pose: &Pose,
        name: &str,
        state: &mut PlayerState,
        slot: usize,
    ) -> Result<bool> {
        let Some(item) = state.slots[slot].as_ref() else {
            return Ok(false);
        };
        if item.id != 383 || !action.in_reach {
            return Ok(false);
        }
        let Some(p) = action.face.and_then(|f| action.target.adjacent(f)) else {
            return Ok(false);
        };
        if !self.load(action.target.column())?
            || matches!(
                self.block(action.target).0,
                0 | 23 | 54 | 58 | 61 | 62 | 64 | 69 | 71 | 77
            )
            || !self.load(p.column())?
            || !matches!(self.block(p).0, 0 | 8 | 9)
        {
            return Ok(false);
        }
        let key = p.column();
        let mut chunk = self.columns[&key].clone();
        let pos = [p.x as f64 + 0.5, p.y as f64, p.z as f64 + 0.5];
        let Some(entity) = self.egg_record(item.damage, pos) else {
            return Ok(false);
        };
        let mut newborn = Mob::from_tag(&entity).context("new egg creature")?;
        // The original egg spawn packet precedes the first wolf health
        // update. Only the pending network snapshot starts at zero.
        if newborn.kind == 95 {
            newborn.health = 0;
        }
        chunk.level.entities()?.push(Value::Compound(entity));
        let mut edited = state.clone();
        if !self.creative {
            let egg = edited.slots[slot].as_mut().unwrap();
            egg.count -= 1;
            if egg.count == 0 {
                edited.slots[slot] = None;
            }
        }
        self.save_transaction(
            [&chunk],
            if self.creative {
                None
            } else {
                Some((name, Self::player_bytes(pose, &edited)?))
            },
        )?;
        self.columns.insert(key, chunk);
        self.record_birth(key, newborn);
        *state = edited;
        Ok(true)
    }
    pub(crate) fn loaded_mobs(&self) -> impl Iterator<Item = Mob> + '_ {
        self.mob_columns
            .iter()
            .flat_map(|k| mob_list(&self.columns[k].level).map(|(_, _, p)| p))
    }
    pub fn has_mobs(&self, view: &View) -> bool {
        self.mob_columns.iter().any(|k| view.contains_key(k))
    }
    pub(super) fn record_birth(&mut self, key: Coord, mob: Mob) {
        self.mob_columns.insert(key);
        for (&viewer, &((x, z), radius)) in &self.subscriptions {
            if (key.0 - x).abs() <= radius && (key.1 - z).abs() <= radius {
                let pending = self.mob_births.entry(viewer).or_default();
                // A stalled viewer can always initialize additional entities from the current snapshot.
                if pending.len() < 256 {
                    pending.insert(mob.id, mob.clone());
                }
            }
        }
    }
    pub fn take_mob_births(&mut self, viewer: i32) -> HashMap<i32, Mob> {
        self.mob_births.remove(&viewer).unwrap_or_default()
    }
    pub fn mobs(&self, view: &View, mut eyes: HashMap<i32, [f64; 3]>) -> Vec<Mob> {
        let mut visible: Vec<Mob> = self
            .mob_columns
            .iter()
            .filter(|k| view.contains_key(k))
            .flat_map(|key| mob_list(&self.columns[key].level).map(|(_, _, p)| p))
            .collect();
        eyes.extend(
            visible
                .iter()
                .filter(|m| m.health > 0)
                .map(|m| (m.id, m.eyes())),
        );
        for mob in &mut visible {
            mob.riding = mob.health > 0 && self.carries_mob(mob.id);
            if let Some(order) = self.wolf_orders.get(&mob.id) {
                order.apply(mob);
            }
            if mob.health > 0
                && let Some(target) = self.mob_targets.get(&mob.id)
                && let Some(point) = eyes.get(target).copied().or_else(|| {
                    if *target < 1 << 30 {
                        return None;
                    }
                    self.locate_mob(*target)
                        .filter(|(_, _, m)| m.health > 0)
                        .map(|(_, _, m)| m.eyes())
                })
            {
                mob.look_at(point);
            }
        }
        visible
    }
    fn locate_mob(&self, id: i32) -> Option<(Coord, usize, Mob)> {
        self.mob_columns.iter().find_map(|key| {
            mob_list(&self.columns[key].level)
                .find(|(_, _, p)| p.id == id)
                .map(|(index, _, mob)| (*key, index, mob))
        })
    }
    pub(crate) fn use_on_livestock(
        &mut self,
        target: i32,
        pose: Pose,
        name: &str,
        inv: &mut PlayerState,
        slot: usize,
    ) -> Result<bool> {
        let Some(held) = inv.slots[slot]
            .as_ref()
            .filter(|s| matches!(s.id, 281 | 296 | 325 | 351 | 359))
        else {
            return Ok(false);
        };
        let Some((key, index, animal)) = self.locate_mob(target) else {
            return Ok(false);
        };
        if animal.health <= 0 || combat::distance(animal.pos, pose.pos) >= 6. {
            return Ok(false);
        }
        if held.id == 296 {
            return self.feed_animal((key, index, animal), pose, name, inv, slot);
        }
        if animal.kind == 91 {
            return self.change_fleece((key, index, animal), pose, name, inv, slot);
        }
        if animal.kind == 96 && held.id == 359 {
            return self.shear_mooshroom(key, index, &animal);
        }
        let mut next = inv.clone();
        match (animal.kind, held.id) {
            (92 | 96, 325) => next.slots[slot] = Some(Item::new(335, 1, 0)),
            (96, 281) if animal.age < 0 => return Ok(false),
            (96, 281) if held.count == 1 => next.slots[slot] = Some(Item::new(282, 1, 0)),
            (96, 281) => {
                if next.collect(&Item::new(282, 1, 0)) == 0 {
                    return Ok(false);
                }
                if !self.creative {
                    next.slots[slot].as_mut().unwrap().count -= 1;
                }
            }
            _ => return Ok(false),
        }
        self.save_player(name, &pose, &next)?;
        *inv = next;
        Ok(true)
    }

    pub fn hurt_mob(
        &mut self,
        id: i32,
        pose: Pose,
        name: &str,
        strike: crate::play::MeleeStrike,
    ) -> Result<Option<(Coord, Vec<u8>)>> {
        let Some((key, index, mob)) = self.locate_mob(id) else {
            let parent = self
                .loaded_mobs()
                .find(|m| m.kind == 63 && (1..=7).contains(&(id - m.id)));
            if let Some(dragon) = parent
                && dragon.dragon_part_in_reach(id - dragon.id, pose.pos)
                && let Some((key, index, mob)) = self.locate_mob(dragon.id)
            {
                let damage = strike.damage_against(63)?;
                if damage == 0 {
                    return Ok(None);
                }
                let amount = if id == dragon.id + 1 {
                    damage
                } else {
                    1 + damage / 4
                };
                return self.damage_mob(
                    key,
                    index,
                    &mob,
                    amount,
                    Some(MobAttacker::Player(pose, name)),
                    Default::default(),
                );
            }
            return Ok(None);
        };
        if mob.kind == 63 {
            return Ok(None);
        }
        if mob
            .pos
            .iter()
            .zip(pose.pos)
            .map(|(a, b)| (a - b).powi(2))
            .sum::<f64>()
            >= 36.
        {
            return Ok(None);
        }
        let damage = strike.damage_against(mob.kind)?;
        if damage == 0 {
            return Ok(None);
        }
        let result = self.damage_mob(
            key,
            index,
            &mob,
            damage,
            Some(MobAttacker::PlayerMelee(pose, name)),
            strike.impact_against(mob.kind),
        )?;
        // Only a direct hit calls the owner's wolves. Arrow damage also
        // carries a player name for loot credit, but does not start a hunt.
        if result.is_some()
            && let Some((_, _, prey)) = self.locate_mob(id)
        {
            self.direct_wolves(name, &prey, false);
        }
        Ok(result)
    }
    fn damage_mob(
        &mut self,
        key: Coord,
        index: usize,
        mob: &Mob,
        damage: i16,
        attacker: Option<MobAttacker<'_>>,
        weapon: crate::play::WeaponImpact,
    ) -> Result<Option<(Coord, Vec<u8>)>> {
        let id = mob.id;
        if mob.health <= 0 {
            return Ok(None);
        }
        let mut chunk = self.columns[&key].clone();
        let entities = chunk.level.entities()?;
        let Value::Compound(tag) = &mut entities[index] else {
            unreachable!()
        };
        if attacker.is_some() && tag.get("HurtTime").and_then(Value::as_i64).unwrap_or(0) > 0 {
            return Ok(None);
        }
        if matches!(mob.kind, 90..=93 | 95 | 96 | 98) {
            tag.insert("InLove".into(), Value::Int(0));
            self.mating_since.remove(&mob.id);
        }
        let player = match attacker {
            Some(MobAttacker::Player(_, name) | MobAttacker::PlayerMelee(_, name)) => Some(name),
            _ => None,
        };
        if player.is_some() && mob.kind != 63 {
            tag.insert("KousakaPlayerHitTicks".into(), Value::Short(100));
        }
        let credited = tag
            .get("KousakaPlayerHitTicks")
            .and_then(Value::as_i64)
            .unwrap_or(0)
            > 0;
        let mut burning = mob.fire;
        if weapon.fire > 0 && !matches!(mob.kind, 56 | 57 | 61 | 62) {
            let fire = tag.get("Fire").and_then(Value::as_i64).unwrap_or(-1);
            tag.insert("Fire".into(), Value::Short((fire as i16).max(weapon.fire)));
            burning = true;
        }
        let damage = if weapon.physical && matches!(mob.kind, 54 | 57) {
            let carry = tag
                .get("KousakaArmorRemainder")
                .and_then(Value::as_i64)
                .unwrap_or(0)
                .clamp(0, 24);
            let points = i64::from(damage) * 23 + carry;
            tag.insert(
                "KousakaArmorRemainder".into(),
                Value::Byte((points % 25) as i8),
            );
            points / 25
        } else {
            i64::from(damage)
        };
        let hp = i64::from(mob.health) - damage;
        let mut drops = Vec::new();
        let mut packet = vec![0x26];
        packet.extend(id.to_be_bytes());
        // Both a lethal and a nonlethal swing launch the target.
        let lifted = if let Some(MobAttacker::IronGolem(_, pose)) = attacker {
            reaction::hit(tag, mob, pose, [0., 0.4, 0.]);
            tag.insert("KousakaLiftPeak".into(), Value::Double(mob.pos[1]));
            tag.insert("KousakaLiftStart".into(), Value::Byte(1));
            true
        } else {
            false
        };
        let status = if hp > 0 {
            packet.push(2);
            if mob.kind == 60 && self.silverfish_blocks && attacker.is_some() {
                tag.entry("KousakaAlarm".into()).or_insert(Value::Short(20));
            }
            if mob.kind == 95 {
                tag.insert("Sitting".into(), Value::Byte(0));
            }
            if let Some(source) = attacker
                && !lifted
                && mob.kind != 63
            {
                let pose = match source {
                    MobAttacker::Player(pose, _)
                    | MobAttacker::PlayerMelee(pose, _)
                    | MobAttacker::IronGolem(_, pose) => pose,
                    MobAttacker::Entity(id, fallback) => {
                        self.locate_mob(id).map_or(fallback, |(_, _, source)| Pose {
                            pos: source.pos,
                            look: [source.yaw, source.pitch],
                        })
                    }
                };
                let impulse = reaction::hit(tag, mob, pose, weapon.push);
                packet.extend(crate::protocol::velocity(id, impulse));
                if let Some(name) = player
                    && (matches!(mob.kind, 52 | 58 | 59)
                        || mob.kind == 95 && !mob.owner.eq_ignore_ascii_case(name))
                {
                    tag.insert("KousakaOpponent".into(), Value::String(name.to_owned()));
                    tag.insert("Anger".into(), Value::Short(600));
                    if mob.kind == 95 {
                        tag.insert("Angry".into(), Value::Byte(1));
                    }
                }
            }
            tag.insert("Health".into(), Value::Short(hp as i16));
            tag.insert("HurtTime".into(), Value::Short(10));
            2
        } else {
            // Lethal direct hits show hurt before death. Decide only after
            // armor, which can let an apparently lethal blow be survived.
            if lifted || matches!(attacker, Some(MobAttacker::PlayerMelee(..))) {
                packet.extend([2, 0x26]);
                packet.extend(id.to_be_bytes());
            }
            packet.push(3);
            tag.insert("Health".into(), Value::Short(0));
            tag.insert("DeathTime".into(), Value::Short(1));
            if !lifted {
                tag.remove("KousakaRecoil");
            }
            let mut pos = mob.pos;
            pos[1] += 0.25;
            if credited {
                let xp = loot::experience(mob)?;
                if xp > 0 {
                    tag.insert("KousakaDeathExperience".into(), Value::Short(xp));
                }
            }
            for item in loot::loot(
                mob,
                credited || player.is_some(),
                burning,
                weapon.looting,
                &mut self.equipment_loot_rng,
            )? {
                let i = chunk.level.append_drop(pos, &item, 10, [0.; 3])?;
                drops.push((i, pos, item, [0.; 3]));
            }
            if mob.kind == 50 && weapon.skeleton_arrow {
                let mut draw = super::random::Draw(super::random::seed()?);
                let disc = Item::new(2256 + draw.next(10) as i16, 1, 0);
                let motion = draw.item_toss();
                let i = chunk.level.append_drop(mob.pos, &disc, 10, motion)?;
                drops.push((i, mob.pos, disc, motion));
            }
            3
        };
        packet.extend(weapon.particles(id));
        if status == 3 && matches!(mob.kind, 55 | 62) && mob.variant > 1 {
            self.split_slime(mob, key, chunk)?;
        } else if mob.kind == 57
            && let Some(name) = player
        {
            self.save_pigman_hit(key, chunk, mob, name)?;
        } else if status == 2
            && mob.kind == 95
            && let Some(name) = player
            && !mob.owner.eq_ignore_ascii_case(name)
        {
            self.save_wolf_hit(key, chunk, mob, name)?;
        } else {
            self.save_batch([&chunk])?;
            self.columns.insert(key, chunk);
        }
        if status == 2
            && mob.kind == 99
            && mob.variant == 0
            && let Some(name) = player
        {
            self.iron_opponents.insert(id, name.to_owned());
        } else if mob.kind == 120
            && !self.creative
            && let Some(name) = player
        {
            self.defend_villager(mob, name);
        }
        if player.is_some() || status == 3 {
            self.golem_targets.remove(&id);
        }
        if status == 2
            && let Some(MobAttacker::IronGolem(owner, _)) = attacker
            && matches!(mob.kind, 51 | 52 | 57..=61)
        {
            self.golem_targets.insert(id, owner);
        }
        if lifted || status == 2 && attacker.is_some() && mob.kind != 63 {
            self.reacting_mobs.insert(id, key);
        }
        if status == 3 {
            if !lifted {
                self.reacting_mobs.remove(&id);
            }
            for (i, pos, item, velocity) in drops {
                self.register_drop(key, i, pos, item, 10, velocity);
            }
        }
        self.revision += 1;
        Ok(Some((key, packet)))
    }
    // Normal base damage for the observed attackers. This adjustment applies to
    // hits on players only, so a zombie fighting a villager keeps its own damage.
    fn hostile_damage(&self, amount: i16) -> i16 {
        match self.difficulty {
            0 => 0,
            1 => amount / 2 + 1,
            3 => amount + amount / 2,
            _ => amount,
        }
    }

    pub fn step_mobs(
        &mut self,
        ticks: u32,
        players: &[MobPlayer],
        clock: i64,
        day: i64,
    ) -> Result<MobEvents> {
        use brain::Action;
        let mut out = MobEvents::default();
        self.close_passages(clock, &mut out)?;
        if players.is_empty() {
            self.zombie_chases.clear();
            self.villager_pairs.clear();
            self.guard_routes.clear();
            self.sieges.cancel();
            self.village_shelter.clear();
            self.roses.clear();
            return Ok(out);
        }
        self.guard_routes.retain(|_, (_, until)| clock < *until);
        self.village_shelter
            .retain(|_, (_, _, expires)| clock < *expires);
        self.grazing_since
            .retain(|_, start| clock - *start < 40 + i64::from(ticks));
        self.mob_targets.clear();
        let mobs: Vec<_> = self.loaded_mobs().collect();
        if ticks > 0 && self.dimension == super::Dimension::Overworld {
            if self.sieges.enabled {
                self.midnight_siege(&mobs, players, clock, day)?;
            }
            let residents = mobs
                .iter()
                .filter(|m| m.kind == 120 && m.health > 0)
                .count();
            if residents >= 16 {
                self.village_guardian(&mobs, players, ticks, super::random::seed()?)?;
            }
            if residents >= 2 || !self.villager_pairs.is_empty() {
                self.village_families(&mobs, players, ticks, clock, super::random::seed()?)?;
            }
        }
        self.roses.retain(|id, offer| {
            offer.live(clock, ticks)
                && mobs
                    .iter()
                    .any(|m| m.id == *id && m.kind == 99 && m.health > 0)
        });
        // Like other AI targets, retaliation belongs only to these live entity IDs.
        self.iron_opponents.retain(|id, name| {
            mobs.iter().any(|m| {
                m.id == *id
                    && m.kind == 99
                    && m.health > 0
                    && players.iter().any(|p| {
                        p.name.eq_ignore_ascii_case(name) && combat::distance(p.pos, m.pos) < 16.
                    })
            })
        });
        self.golem_targets.retain(|id, target| {
            mobs.iter().any(|m| {
                m.id == *id
                    && m.health > 0
                    && mobs.iter().any(|n| {
                        n.id == *target
                            && matches!(n.kind, 97 | 99)
                            && n.health > 0
                            && combat::distance(m.pos, n.pos) < 16.
                    })
            })
        });
        self.wolf_orders.retain(|id, order| {
            mobs.iter().any(|m| {
                m.id == *id
                    && m.health > 0
                    && if order.target >= 1 << 30 {
                        mobs.iter().any(|n| {
                            n.id == order.target
                                && n.health > 0
                                && combat::distance(m.pos, n.pos) < 16.
                        })
                    } else {
                        players
                            .iter()
                            .any(|p| p.id == order.target && combat::distance(m.pos, p.pos) < 16.)
                    }
            })
        });
        self.ocelot_lures.retain(|id, _| {
            mobs.iter()
                .any(|m| m.id == *id && m.kind == 98 && m.owner.is_empty() && m.health > 0)
        });
        self.pet_paths.retain(|id, _| {
            mobs.iter()
                .any(|m| m.id == *id && !m.owner.is_empty() && m.health > 0)
        });
        self.young_paths.retain(|id, _| {
            mobs.iter()
                .any(|m| m.id == *id && m.age < 0 && m.health > 0)
        });
        enum Strike {
            Damage(i16),
            Melee(i16, i32, Pose),
            Swing(i16, i32, Pose),
            Exposure,
        }
        let mut strikes = Vec::new();
        let mut snowmen = Vec::new();
        let mut approaches = HashMap::new();
        let occupied = mobs.iter().any(|m| m.kind == 120 && m.health > 0);
        for snapshot in &mobs {
            let key = combat::column(snapshot.pos);
            let active_radius = match snapshot.kind {
                63 => 160.,
                99 if occupied => 64.,
                _ => 56.,
            };
            if !players
                .iter()
                .any(|p| combat::distance(p.pos, snapshot.pos) < active_radius)
            {
                continue;
            }
            if self.enderman_blocks && snapshot.kind == 58 && snapshot.health > 0 {
                self.carry_tick(snapshot, ticks, &mut out)?;
            }
            let Some((index, mut t, mut mob)) = self
                .columns
                .get(&key)
                .and_then(|c| mob_list(&c.level).find(|(_, _, m)| m.id == snapshot.id))
                .map(|(i, t, m)| (i, t.clone(), m))
            else {
                continue;
            };
            let number = |name: &str| t.get(name).and_then(Value::as_i64).unwrap_or(0);
            let dt = i64::from(ticks);
            let peaceful = self.difficulty == 0 && matches!(mob.kind, 50..=62);
            if peaceful || mob.health <= 0 {
                let age = number("DeathTime") + dt;
                if mob.kind == 63 && self.dimension == super::Dimension::End {
                    self.dragon_death(index, &mob, t, age, ticks, &mut out)?;
                } else if peaceful || age >= 20 {
                    let xp = if peaceful {
                        0
                    } else {
                        number("KousakaDeathExperience").clamp(0, i64::from(i16::MAX)) as i32
                    };
                    if xp > 0 {
                        let mut effects = super::interaction::Effects::default();
                        effects.remove_entity = Some((key, index));
                        effects.orbs = super::ground::experience::split(xp)
                            .into_iter()
                            .map(|v| (mob.pos, v))
                            .collect();
                        self.commit_blocks(&[], effects)?;
                    } else {
                        self.columns
                            .get_mut(&key)
                            .unwrap()
                            .level
                            .entities()?
                            .remove(index);
                        self.entity_removed(key, index);
                    }
                    if mob_list(&self.columns[&key].level).next().is_none() {
                        self.mob_columns.remove(&key);
                    }
                    self.dirty_timers.insert(key);
                } else {
                    t.insert("DeathTime".into(), Value::Short(age as i16));
                    self.store_moved_mob(key, index, key, t)?;
                }
                continue;
            }
            let old_fire = number("Fire");
            let old_fuse = number("KousakaFuse");
            let mut cooldown = number("AttackTime");
            let hurt = number("HurtTime");
            let anger = number("Anger");
            let old_burn = number("KousakaFireTicks");
            let credit = number("KousakaPlayerHitTicks");
            // Motion ticks have already advanced both combat timers during this AI interval.
            let timer_ticks = dt - number("KousakaMotionTicks").clamp(0, dt);
            let tracked_motion = t.remove("KousakaMotionTicks").is_some();
            let feet = BlockPos {
                x: mob.pos[0].floor() as i32,
                y: mob.pos[1].floor() as u8,
                z: mob.pos[2].floor() as i32,
            };
            let in_water = matches!(self.block(feet).0, 8 | 9);
            let wet = in_water || self.rained_on(feet);
            let vulnerable_to_fire = mob.potency(12) == 0 && !matches!(mob.kind, 56 | 57 | 61 | 62);
            let flame = vulnerable_to_fire && self.mob_in_flame(&mob);
            let sunny = matches!(mob.kind, 51 | 54) && !wet && self.in_sun(&mob, day);
            let fire = if wet {
                -1
            } else if sunny || flame {
                160
            } else {
                (old_fire - dt).max(-1)
            };
            let burn = if fire > 0 && !flame { old_burn + dt } else { 0 };
            let burning_damage = if flame {
                i64::from(hurt <= timer_ticks)
            } else {
                burn / 20
            };
            if fire != old_fire || old_burn != burn % 20 {
                t.insert("Fire".into(), Value::Short(fire as i16));
                t.insert("KousakaFireTicks".into(), Value::Short((burn % 20) as i16));
            }
            let mut changed = tracked_motion || fire != old_fire || old_burn != burn % 20;
            if mob.kind == 60 && self.silverfish_blocks {
                if let Some(Value::Short(left)) = t.remove("KousakaAlarm") {
                    if i64::from(left) <= dt {
                        self.call_colony(feet, &mut out)?;
                    } else {
                        t.insert(
                            "KousakaAlarm".into(),
                            Value::Short((i64::from(left) - dt) as i16),
                        );
                    }
                    changed = true;
                } else if !self.reacting_mobs.contains_key(&mob.id)
                    && (self.creative
                        || !players.iter().any(|p| {
                            combat::distance(p.pos, mob.pos) < 16. && self.sees(&mob, p.pos)
                        }))
                    && self.hide_silverfish(feet, index, ticks, &mut out)?
                {
                    continue;
                }
            }
            if mob.age != 0 && matches!(mob.kind, 90..=93 | 95 | 96 | 98 | 120) {
                let age = i64::from(mob.age);
                mob.age = (age - age.signum() * dt.min(age.abs())) as i32;
                t.insert("Age".into(), Value::Int(mob.age));
                changed = true;
            }
            if mob.love > 0 && matches!(mob.kind, 90..=93 | 95 | 96 | 98) {
                mob.love = if mob.age == 0 {
                    (i64::from(mob.love) - dt).max(0) as i32
                } else {
                    0
                };
                t.insert("InLove".into(), Value::Int(mob.love));
                changed = true;
            }
            if !mob.effects.is_empty() {
                let amount = mob.tick_effects(&mut t, ticks);
                if amount > 0 {
                    strikes.push((mob.id, Strike::Damage(amount)));
                }
                changed = true;
            }
            if credit > 0 {
                if credit <= dt {
                    t.remove("KousakaPlayerHitTicks");
                } else {
                    t.insert(
                        "KousakaPlayerHitTicks".into(),
                        Value::Short((credit - dt) as i16),
                    );
                }
                changed = true;
            }
            if mob.kind == 63 && mob.health < 200 && self.nearest_crystal(mob.pos).is_some() {
                let heals = clock.div_euclid(10) - (clock - dt).div_euclid(10);
                if heals > 0 {
                    t.insert(
                        "Health".into(),
                        Value::Short((i64::from(mob.health) + heals).min(200) as i16),
                    );
                    changed = true;
                }
            }
            if mob.kind == 57 {
                if !mob.opponent.is_empty()
                    && !players
                        .iter()
                        .any(|p| p.name.eq_ignore_ascii_case(&mob.opponent))
                {
                    mob.opponent.clear();
                    t.remove("KousakaOpponent");
                    changed = true;
                }
            } else if anger > 0 {
                t.insert("Anger".into(), Value::Short((anger - dt).max(0) as i16));
                if anger <= dt {
                    t.remove("Angry");
                    t.remove("KousakaOpponent");
                }
                changed = true;
            }
            if mob.kind == 93 && mob.age >= 0 {
                self.tick_chicken(key, index, &mob, &mut t, ticks)?;
                changed = true;
            }
            let reacting = self.reacting_mobs.contains_key(&mob.id);
            let mut dest = key;
            if let Some(order) = self.wolf_orders.get(&mob.id) {
                order.apply(&mut mob);
            }
            let mut decision = self.decide(
                &mob,
                players,
                &mobs,
                day,
                clock,
                if reacting { 0 } else { ticks },
            );
            if mob.kind == 99 {
                if reacting || decision.watch.is_some() || flame {
                    self.roses.remove(&mob.id);
                } else if let Some(recipient) =
                    self.offer_rose(&mob, &mobs, day, clock, ticks, &mut out)
                {
                    decision.pos = mob.pos;
                    decision.yaw = mob.yaw;
                    decision.watch = Some(recipient);
                }
            }
            if mob.kind == 91 {
                if reacting
                    || decision.watch.is_some()
                    || t.contains_key("KousakaPanic")
                    || in_water
                    || flame
                {
                    self.grazing_since.remove(&mob.id);
                } else if self.graze(&mob, &mut t, index, (clock, ticks), &mut out)? {
                    decision.pos = mob.pos;
                    decision.yaw = mob.yaw;
                }
            }
            if !t.contains_key("KousakaPanic")
                && let Some((id, _)) = decision.watch
            {
                self.mob_targets.insert(mob.id, id);
                if mob.kind == 54 {
                    self.zombie_chase(&mob, id, &decision, ticks, &mut out)?;
                }
                if mob.kind == 97 {
                    let start = self
                        .snowman_approach
                        .get(&mob.id)
                        .filter(|(target, _)| *target == id)
                        .map_or(clock, |(_, start)| *start);
                    approaches.insert(mob.id, (id, start));
                }
            }
            let retaliating = decision
                .watch
                .is_some_and(|(id, _)| self.golem_targets.get(&mob.id) == Some(&id));
            // Ranged replies can begin in mid-recoil. Motion already advanced the timers.
            let provoked = mob.kind == 99 && self.iron_opponents.contains_key(&mob.id);
            if !reacting || provoked || retaliating && matches!(mob.kind, 51 | 61) {
                let impulse = match mob.kind {
                    52 | 59
                        if cooldown <= timer_ticks
                            && t.get("OnGround").and_then(Value::as_i64).unwrap_or(1) != 0 =>
                    {
                        decision.watch.and_then(|(_, p)| self.spider_leap(&mob, p))
                    }
                    55 | 62 if clock / 10 % 2 == 0 => {
                        let angle = f64::from(decision.yaw).to_radians();
                        let rise = if mob.kind == 62 {
                            0.42 + 0.07 * f64::from(mob.variant)
                        } else {
                            0.42
                        };
                        Some([-0.3 * angle.sin(), rise, 0.3 * angle.cos()])
                    }
                    _ => None,
                };
                if let Some(impulse) = impulse {
                    if matches!(mob.kind, 52 | 59) {
                        t.insert("KousakaSpiderLeap".into(), Value::Byte(1));
                        decision.action = None;
                    }
                    reaction::launch(&mut t, impulse);
                    self.reacting_mobs.insert(mob.id, key);
                    decision.pos = mob.pos;
                    changed = true;
                }
                if mob.kind == 58
                    && wet
                    && let Some(safe) = self.teleport_destination(&mob)
                {
                    decision.pos = safe;
                    decision.action = None;
                }
                if mob.kind == 58
                    && let Some(name) = decision.gaze
                {
                    t.insert("KousakaOpponent".into(), Value::String(name));
                    t.insert("Anger".into(), Value::Short(600));
                    changed = true;
                }
                let swelling = matches!(decision.action, Some(Action::Swell));
                let fuse = if swelling {
                    if old_fuse == 0 {
                        1
                    } else {
                        (old_fuse + dt).min(30)
                    }
                } else {
                    (old_fuse - dt).max(0)
                };
                if fuse >= 30 {
                    let strength = if mob.variant == 0 { 3. } else { 6. };
                    self.explode(
                        mob.pos,
                        strength,
                        Some((key, index, mob.id)),
                        players,
                        &mut out,
                    )?;
                    continue;
                }
                if fuse != old_fuse || mob.swelling != swelling {
                    t.insert("KousakaFuse".into(), Value::Short(fuse as i16));
                    t.insert("KousakaSwelling".into(), Value::Byte(i8::from(swelling)));
                    changed = true;
                }
                if mob.kind == 56 && !matches!(decision.action, Some(Action::Shoot(_, 63))) {
                    changed |= t.remove("KousakaGhastAim").is_some();
                }
                let previous = cooldown;
                cooldown = (cooldown - timer_ticks).max(0);
                if cooldown == 0 {
                    if mob.kind == 99
                        && let Some(Action::Melee(_, amount) | Action::StrikeMob(_, amount)) =
                            &mut decision.action
                    {
                        let mut swing = vec![0x26];
                        swing.extend(mob.id.to_be_bytes());
                        swing.push(4);
                        out.packets.push((dest, swing));
                        *amount += self.pasture_rng.next(15) as i16;
                    }
                    match decision.action {
                        Some(Action::Melee(..)) if self.creative => cooldown = 20,
                        Some(Action::Melee(id, amount)) => {
                            let amount = match mob.kind {
                                52 | 54 | 57 | 59 | 61 => self.hostile_damage(amount),
                                _ => amount,
                            };
                            let damage =
                                crate::play::Cause::Melee.hit(amount).with_attacker(mob.id);
                            let damage = match (mob.kind, self.difficulty) {
                                (59, 2) => damage.with_poison(140),
                                (59, 3) => damage.with_poison(300),
                                _ => damage,
                            };
                            out.hits.push((
                                id,
                                crate::play::Hit {
                                    receipt: None,
                                    damage,
                                    source: decision.pos,
                                    impulse: None,
                                    weapon: crate::play::WeaponImpact {
                                        push: [0., if mob.kind == 99 { 0.4 } else { 0. }, 0.],
                                        ..Default::default()
                                    },
                                },
                            ));
                            cooldown = 20;
                        }
                        Some(Action::Shoot(target, 63)) => {
                            cooldown = self.aim_ghast(
                                &mob,
                                &mut t,
                                target,
                                timer_ticks - previous,
                                &mut out,
                            );
                            changed = true;
                        }
                        Some(Action::Shoot(target, 64)) => {
                            // Melee shares AttackTime but leaves the charge and
                            // any remaining shots intact until the target retreats.
                            // Older saves already count shots fired (0, 1, 2).
                            // -1 means charging and 3 means just fired the last shot.
                            let step = t.get("KousakaBurst").and_then(Value::as_i64).unwrap_or(0);
                            cooldown = match step {
                                -1 | 1 | 2 => {
                                    self.shoot(&mob, target, 64, &mut out);
                                    t.insert(
                                        "KousakaBurst".into(),
                                        Value::Byte(step.max(0) as i8 + 1),
                                    );
                                    6
                                }
                                3 => {
                                    t.remove("KousakaBurst");
                                    100
                                }
                                _ => {
                                    t.insert("KousakaBurst".into(), Value::Byte(-1));
                                    60
                                }
                            };
                            changed = true;
                        }
                        Some(Action::Shoot(target, kind)) => {
                            self.shoot(&mob, target, kind, &mut out);
                            cooldown = match kind {
                                60 => 60,
                                61 => 20,
                                _ => 50,
                            };
                        }
                        Some(Action::StrikeMob(id, damage)) => {
                            let source = Pose {
                                pos: decision.pos,
                                look: [decision.yaw, 0.],
                            };
                            let strike = if mob.kind == 99 {
                                Strike::Swing(damage, mob.id, source)
                            } else if retaliating || mob.kind == 54 {
                                Strike::Melee(damage, mob.id, source)
                            } else {
                                Strike::Damage(damage)
                            };
                            strikes.push((id, strike));
                            cooldown = 20;
                        }
                        _ => {}
                    }
                }
                if previous != cooldown {
                    t.insert("AttackTime".into(), Value::Short(cooldown as i16));
                    changed = true;
                }
                if hurt > 0 {
                    t.insert(
                        "HurtTime".into(),
                        Value::Short((hurt - timer_ticks).max(0) as i16),
                    );
                    changed = true;
                }
                if self.carries_mob(mob.id) {
                    decision.pos = mob.pos;
                }
                if decision.pos != mob.pos || decision.yaw != mob.yaw {
                    dest = combat::column(decision.pos);
                    t.insert(
                        "Pos".into(),
                        Value::List(decision.pos.map(Value::Double).to_vec()),
                    );
                    t.insert(
                        "Rotation".into(),
                        Value::List(vec![Value::Float(decision.yaw), Value::Float(0.)]),
                    );
                    changed = true;
                }
            }
            if changed {
                self.store_moved_mob(key, index, dest, t)?;
            }
            if mob.kind == 63 && self.dimension == super::Dimension::End {
                self.dragon_bite(mob.id, decision.pos, decision.yaw, players, &mut out);
                if self.dragon_blocks {
                    self.dragon_contact(decision.pos, decision.yaw, &mut out)?;
                }
            }
            if let Some(Action::Pass(door)) = decision.action {
                self.begin_passage(mob.id, door, &mut out)?;
            }
            if mob.kind == 97 {
                snowmen.push(mob.pos);
            }
            // Even an enderman with no valid escape takes the initial hit.
            if hurt <= timer_ticks
                && ((wet && matches!(mob.kind, 58 | 61 | 97))
                    || (mob.kind == 97 && self.hot_for_snowman(feet)))
            {
                strikes.push((mob.id, Strike::Exposure));
            }
            if burning_damage > 0 && vulnerable_to_fire {
                strikes.push((mob.id, Strike::Damage(burning_damage.min(20) as i16)));
            }
        }
        self.zombie_chases
            .retain(|id, _| self.mob_targets.contains_key(id));
        self.snowman_approach = approaches;
        self.snow_trails(snowmen, &mut out)?;
        for (id, strike) in strikes {
            let (amount, attacker) = match strike {
                Strike::Exposure => (1, None),
                Strike::Damage(n) => (n, None),
                Strike::Melee(n, id, pose) => (n, Some(MobAttacker::Entity(id, pose))),
                Strike::Swing(n, id, pose) => (n, Some(MobAttacker::IronGolem(id, pose))),
            };
            if let Some((k, i, m)) = self.locate_mob(id)
                && let Some(packet) = self.damage_mob(
                    k,
                    i,
                    &m,
                    amount,
                    attacker,
                    crate::play::WeaponImpact {
                        physical: matches!(strike, Strike::Swing(..)),
                        ..Default::default()
                    },
                )?
            {
                if matches!(strike, Strike::Exposure | Strike::Melee(..))
                    && m.health <= i32::from(amount)
                {
                    let mut hurt = vec![0x26];
                    hurt.extend(id.to_be_bytes());
                    hurt.push(2);
                    out.packets.push((k, hurt));
                }
                out.packets.push(packet);
            }
        }
        self.breed_livestock(players, clock)?;
        Ok(out)
    }
    pub(crate) fn push_mobs(&mut self, contacts: &[super::piston::PistonContact]) -> Result<()> {
        let mobs: Vec<_> = self.loaded_mobs().collect();
        for mob in mobs {
            let pos = self.pushed_position(contacts, mob.pos, mob.half_size(), true)?;
            if pos == mob.pos {
                continue;
            }
            let Some((key, index, _)) = self.locate_mob(mob.id) else {
                continue;
            };
            let Value::Compound(mut tag) =
                self.columns.get_mut(&key).unwrap().level.entities()?[index].clone()
            else {
                continue;
            };
            tag.insert("Pos".into(), Value::List(pos.map(Value::Double).to_vec()));
            let dest = combat::column(pos);
            self.store_moved_mob(key, index, dest, tag)?;
            if let Some(column) = self.reacting_mobs.get_mut(&mob.id) {
                *column = dest;
            }
        }
        Ok(())
    }

    fn store_moved_mob(&mut self, key: Coord, index: usize, dest: Coord, t: Tags) -> Result<()> {
        if dest == key {
            self.columns.get_mut(&key).unwrap().level.entities()?[index] = Value::Compound(t);
            self.dirty_timers.insert(key);
        } else {
            let mut staged = BTreeMap::from([
                (key, self.columns[&key].clone()),
                (dest, self.columns[&dest].clone()),
            ]);
            let src = &mut staged.get_mut(&key).unwrap().level;
            src.entities()?.remove(index);
            let empty = mob_list(src).next().is_none();
            staged
                .get_mut(&dest)
                .context("destination column")?
                .level
                .entities()?
                .push(Value::Compound(t));
            self.save_batch(staged.values())?;
            self.columns.extend(staged);
            self.entity_removed(key, index);
            if empty {
                self.mob_columns.remove(&key);
            }
            self.mob_columns.insert(dest);
        }
        Ok(())
    }
}

impl World {
    /// Surface groups in eligible loaded Overworld biomes, outside the player and world spawn exclusions.
    pub fn populate(
        &mut self,
        players: &[MobPlayer],
        day: i64,
        clock: i64,
        animals: bool,
        monsters: bool,
    ) -> Result<()> {
        let water_pass = self.aquatic_due(day, animals);
        if players.is_empty() {
            return Ok(());
        }
        if self.dimension == super::Dimension::Overworld && animals && clock >= self.next_passive {
            self.next_passive = clock + 400;
            self.spawn_group(players, day, false, super::random::seed()?)?;
        }
        if water_pass {
            self.spawn_squid(players, super::random::seed()?)?;
        }
        if monsters && clock >= self.next_hostile {
            self.next_hostile = clock + 20;
            self.frequent_group(players, day, animals, super::random::seed()?)?;
        }
        Ok(())
    }
    pub(crate) fn spawn_group(
        &mut self,
        players: &[MobPlayer],
        day: i64,
        hostile: bool,
        seed: u64,
    ) -> Result<()> {
        let end = self.dimension == super::Dimension::End;
        let nether = self.dimension == super::Dimension::Nether;
        let (limit, pool): (usize, &[u8]) = if end {
            if !hostile {
                return Ok(());
            }
            (32, &[58])
        } else if nether {
            if !hostile {
                return Ok(());
            }
            (24, &[57, 57, 57, 56, 62])
        } else if hostile {
            (32, &[50, 51, 52, 54])
        } else {
            (10, &[90, 91, 92, 93])
        };
        let count = self
            .loaded_mobs()
            .filter(|m| m.kind != 94 && (m.kind < 90) == hostile)
            .count();
        let budget = (limit * players.len()).saturating_sub(count).min(4);
        if budget == 0 {
            return Ok(());
        }
        if !hostile && self.spawn_forest_pack(players, day, seed, budget)? {
            return Ok(());
        }
        let mut random = [0u8; 64];
        let mut rng = super::random::Draw(seed);
        for b in &mut random {
            *b = rng.next(256) as u8;
        }
        let anchor = players[usize::from(random[0]) % players.len()].pos;
        // Shared nighttime censuses found occasional endermen among the
        // four common Overworld species. The frequency is an estimate.
        let common = pool[usize::from(random[1]) % pool.len()];
        let kind = match (self.dimension, hostile, random[1]) {
            (super::Dimension::Overworld, true, 0..=5) => 58,
            (super::Dimension::Overworld, true, 6..=55) => 55,
            _ => common,
        };
        let species = SPECIES.iter().find(|s| s.0 == kind).unwrap();
        let mut staged = BTreeMap::new();
        let mut births = Vec::new();
        for (trial, pair) in random[2..].as_chunks::<2>().0.iter().enumerate() {
            let x = anchor[0].floor() as i32 + (i32::from(pair[0]) % 113) - 56;
            let z = anchor[2].floor() as i32 + (i32::from(pair[1]) % 113) - 56;
            let key = (x.div_euclid(16), z.div_euclid(16));
            if kind == 55 && !ecology::slime_chunk(self.dimension_seed, key) {
                continue;
            }
            if !self
                .subscriptions
                .values()
                .any(|&((cx, cz), r)| (key.0 - cx).abs() <= r && (key.1 - cz).abs() <= r)
            {
                continue;
            }
            if !self.load(key)? {
                continue;
            }
            let col = &self.columns[&key].level;
            let horiz = (x.rem_euclid(16) + 16 * z.rem_euclid(16)) as usize;
            let biome = col.biomes[horiz];
            let island = matches!(biome, 14 | 15);
            if !end && !nether && (!matches!(biome, 0..=7 | 10..=22) || hostile && island)
                || (!hostile && matches!(biome, 0 | 2 | 7 | 10 | 11 | 16 | 17))
            {
                continue;
            }
            let surface = col.height_map[horiz];
            // Choose an actual floor below the open surface on alternate hostile trials.
            let y = if !hostile {
                let Some(height) = ecology::pasture(self, col, x, z, surface) else {
                    continue;
                };
                height
            } else if nether || !end && trial % 2 == 1 {
                let mut candidates = Vec::new();
                for y in 1..surface.min(253) {
                    let p = BlockPos { x, y: y as u8, z };
                    if col.read(p).0 == 0
                        && col.read(p.adjacent(1).unwrap()).0 == 0
                        && opacity(col.read(p.adjacent(0).unwrap()).0) == 15
                    {
                        candidates.push(y);
                    }
                }
                if candidates.is_empty() {
                    continue;
                }
                candidates[usize::from(random[(trial + 13) % 64]) % candidates.len()]
            } else {
                surface
            };
            if !(1..=252).contains(&y) || (kind == 55 && y >= 40) {
                continue;
            }
            let pos = [x as f64 + 0.5, y as f64, z as f64 + 0.5];
            let near = |a: [f64; 3]| {
                pos.iter().zip(a).map(|(v, w)| (v - w).powi(2)).sum::<f64>() < 24. * 24.
            };
            if (!nether && near(self.spawn.map(f64::from))) || players.iter().any(|p| near(p.pos)) {
                continue;
            }
            let feet = BlockPos { x, y: y as u8, z };
            if hostile {
                let floor = self.block(feet.adjacent(0).unwrap()).0;
                if (end && floor != 121)
                    || opacity(floor) != 15
                    || self.block(feet).0 != 0
                    || self.block(feet.adjacent(1).unwrap()).0 != 0
                    || (kind == 58
                        && self
                            .block(BlockPos {
                                y: feet.y + 2,
                                ..feet
                            })
                            .0
                            != 0)
                    || (!nether && kind != 55 && col.brightness(feet, day) > 7)
                {
                    continue;
                }
            }
            // Later animal passes need lit grass even in a mushroom biome.
            // Mycelium only supports the herds seeded with fresh terrain.
            let species = if !hostile && island {
                SPECIES.iter().find(|s| s.0 == 96).unwrap()
            } else {
                species
            };
            let id = self.mob_id(species.0);
            let entity = tag(pos, id, species);
            let mob = Mob::from_tag(&entity).context("new creature")?;
            if (nether || kind == 55) && !self.can_stand(&mob, pos[0], pos[1], pos[2]) {
                continue;
            }
            let chunk = staged
                .entry(key)
                .or_insert_with(|| self.columns[&key].clone());
            births.push((key, mob));
            chunk.level.entities()?.push(Value::Compound(entity));
            if births.len() >= budget {
                break;
            }
        }
        if !staged.is_empty() {
            self.save_batch(staged.values())?;
            self.columns.extend(staged);
            for (key, mob) in births {
                self.record_birth(key, mob);
            }
        }
        Ok(())
    }
}
