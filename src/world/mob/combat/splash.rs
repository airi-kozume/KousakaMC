//! Hand throws and the observable radius of a protocol-29 splash.
use super::{MobEvents, Projectile, column, distance};
use crate::{
    inventory::{Item, PlayerState},
    play::{Dose, Effect, Pose, SplashHit},
    world::{Tags, World, eye::read_vector},
};
use anyhow::{Result, ensure};
use fastnbt::Value;
use std::collections::HashSet;

impl Projectile {
    pub(super) fn native_splash(t: &Tags, id: i32) -> Option<Self> {
        Some(Self {
            id,
            kind: 73,
            owner: 0,
            pos: read_vector(t, "Pos")?,
            velocity: read_vector(t, "Motion")?.map(|v| v.clamp(-3.9, 3.9)),
            age: 0,
            lodged: None,
            hand_thrower: None,
            skeleton_arrow: false,
            arrow: None,
            splash: Some(0),
            acceleration: [0.; 3],
            viewers: HashSet::new(),
        })
    }
    pub(super) fn splash_record(&self, t: &mut Tags) {
        let vector = |v: [f64; 3]| Value::List(v.map(Value::Double).to_vec());
        t.insert("id".into(), Value::String("ThrownPotion".into()));
        t.insert("KousakaRuntimeId".into(), Value::Int(self.id));
        t.insert("Pos".into(), vector(self.pos));
        t.insert("Motion".into(), vector(self.velocity));
        let [x, y, z] = self.velocity;
        t.insert(
            "Rotation".into(),
            Value::List(vec![
                Value::Float(x.atan2(z).to_degrees() as f32),
                Value::Float(y.atan2(x.hypot(z)).to_degrees() as f32),
            ]),
        );
        for name in ["xTile", "yTile", "zTile"] {
            t.insert(name.into(), Value::Short(-1));
        }
        for name in ["shake", "inGround", "inTile"] {
            t.insert(name.into(), Value::Byte(0));
        }
        // Original ThrownPotion saves omit the potion value and the thrower's identity.
    }
}
impl Item {
    pub(crate) fn throw_kind(&self) -> Option<u8> {
        match self.id {
            332 => Some(61),
            368 => Some(65),
            344 => Some(62),
            373 if self.damage & 0x4000 != 0 => Some(73),
            384 => Some(75),
            _ => None,
        }
    }
}

impl World {
    pub(crate) fn throw_item(
        &mut self,
        actor: i32,
        name: &str,
        pose: Pose,
        inv: &mut PlayerState,
        slot: usize,
    ) -> Result<MobEvents> {
        let mut events = MobEvents::default();
        let Some((kind, damage)) = inv.slots[slot]
            .as_ref()
            .and_then(|s| Some((s.throw_kind()?, s.damage)))
        else {
            return Ok(events);
        };
        if (kind == 65 && self.creative) || self.projectiles.len() >= 1024 {
            return Ok(events);
        }
        let potion = kind == 73;
        let mut next = inv.clone();
        if !self.creative {
            let held = next.slots[slot].as_mut().unwrap();
            held.count -= 1;
            if held.count == 0 {
                next.slots[slot] = None;
            }
        }
        let [yaw, pitch] = pose.look.map(|v| f64::from(v).to_radians());
        let pos = [
            pose.pos[0] - yaw.cos() * 0.16,
            pose.pos[1] + 1.52,
            pose.pos[2] - yaw.sin() * 0.16,
        ];
        let (speed, lift) = match kind {
            73 => (0.5, 20f64.to_radians()),
            75 => (0.7, 20f64.to_radians()),
            _ => (1.5, 0.),
        };
        let aim = [
            -yaw.sin() * pitch.cos(),
            -(pitch - lift).sin(),
            yaw.cos() * pitch.cos(),
        ];
        let len = distance(aim, [0.; 3]).max(0.001);
        let jitter = crate::world::random::seed()?.to_le_bytes();
        let velocity = std::array::from_fn(|i| {
            speed
                * (aim[i] / len
                    + (f64::from(jitter[2 * i]) + f64::from(jitter[2 * i + 1]) - 255.) * 0.000075)
        });
        let mut shot = Projectile {
            id: self.entity_id(),
            kind,
            owner: actor,
            pos,
            velocity,
            age: 0,
            lodged: None,
            hand_thrower: (!potion).then(|| name.to_owned()),
            skeleton_arrow: false,
            arrow: None,
            splash: potion.then_some(damage),
            acceleration: [0.; 3],
            viewers: HashSet::new(),
        };
        let key = column(pos);
        ensure!(self.load(key)?, "missing throw column");
        if shot.persistent() {
            self.save_launch(&shot, key, &pose, name, &next)?;
        } else {
            // An egg or pearl vanishes on shutdown but the consumed item stays spent.
            self.save_player(name, &pose, &next)?;
        }
        *inv = next;
        shot.update_viewers(&self.subscriptions, &mut events);
        self.projectiles.push(shot);
        Ok(events)
    }

    pub(super) fn splash_impact(
        &mut self,
        pos: [f64; 3],
        damage: i16,
        direct: Option<i32>,
        owner: i32,
        players: &[super::MobPlayer],
        out: &mut MobEvents,
    ) -> Result<()> {
        let mut p = vec![0x3d];
        p.extend(2002i32.to_be_bytes());
        let [x, y, z] = pos.map(|n| (n + 0.5).floor() as i32);
        p.extend(x.to_be_bytes());
        p.push(y.clamp(0, 255) as u8);
        p.extend(z.to_be_bytes());
        p.extend(i32::from(damage).to_be_bytes());
        out.packets.push((column(pos), p));
        let Some(effect) = Effect::bottled(damage) else {
            return Ok(());
        };
        let caster = players.iter().find(|p| p.id == owner);
        for player in players {
            if let Some(dose) = splash_dose(effect, pos, player.pos, direct == Some(player.id)) {
                out.doses.push((
                    player.id,
                    SplashHit {
                        dose,
                        source: caster.map(|p| p.pos),
                    },
                ));
            }
        }
        let mobs: Vec<_> = self
            .loaded_mobs()
            .filter(|m| m.health > 0)
            .filter_map(|m| {
                splash_dose(effect, pos, m.pos, direct == Some(m.id)).map(|dose| (m.id, dose))
            })
            .collect();
        for (id, dose) in mobs {
            self.dose_mob(id, dose, caster, out)?;
        }
        Ok(())
    }
}
fn splash_dose(mut e: Effect, impact: [f64; 3], feet: [f64; 3], direct: bool) -> Option<Dose> {
    let d = distance(impact, feet);
    if d >= 4. {
        return None;
    }
    let fraction = if direct { 1. } else { 1. - d / 4. };
    if matches!(e.id, 6 | 7) {
        let amount = (6. * f64::from(1u16 << e.amplifier) * fraction).round() as i16;
        return (amount > 0).then_some(Dose::Instant(if e.id == 6 { amount } else { -amount }));
    }
    let full = (f64::from(e.duration) * 0.75 + 0.5).round();
    e.duration = (full * fraction).round() as i32;
    (e.duration > 20).then_some(Dose::Timed(e))
}
