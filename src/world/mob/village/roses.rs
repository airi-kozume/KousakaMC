//! Daylight flower display. No item changes hands.
use super::{Mob, MobEvents, World};
use crate::world::mob::combat::{column, distance};

pub(in crate::world) struct Rose {
    recipient: i32,
    approach: i64,
    until: i64,
    accepted: bool,
}

impl Rose {
    pub(in crate::world::mob) fn live(&self, clock: i64, ticks: u32) -> bool {
        clock - i64::from(ticks) < self.until
    }
}

fn signal(guard: &Mob, out: &mut MobEvents) {
    let mut packet = vec![0x26];
    packet.extend(guard.id.to_be_bytes());
    packet.push(11);
    out.packets.push((column(guard.pos), packet));
}

impl World {
    pub(in crate::world::mob) fn rose_target(
        &self,
        child: &Mob,
        mobs: &[Mob],
        clock: i64,
    ) -> Option<(i32, [f64; 3], f64)> {
        if child.age >= 0 {
            return None;
        }
        let (&id, offer) = self
            .roses
            .iter()
            .find(|(_, r)| r.recipient == child.id && !r.accepted && clock < r.until)?;
        let guard = mobs
            .iter()
            .find(|m| m.id == id && m.kind == 99 && m.health > 0)?;
        let speed = if clock >= offer.approach { 0.06 } else { 0. };
        Some((id, guard.pos, speed))
    }

    pub(in crate::world::mob) fn offer_rose(
        &mut self,
        guard: &Mob,
        mobs: &[Mob],
        day: i64,
        clock: i64,
        ticks: u32,
        out: &mut MobEvents,
    ) -> Option<(i32, [f64; 3])> {
        if let Some(offer) = self.roses.get_mut(&guard.id) {
            let recipient = mobs
                .iter()
                .find(|m| m.id == offer.recipient && m.kind == 120 && m.health > 0);
            if clock >= offer.until || recipient.is_none() {
                self.roses.remove(&guard.id);
                signal(guard, out);
                return None;
            }
            let villager = recipient?;
            // A child reaching the flower can cause a third 11. The end of
            // the original 400-tick interval still sends its own 11.
            if villager.age < 0
                && !offer.accepted
                && clock >= offer.approach
                && distance(guard.pos, villager.pos) <= 2.01
            {
                offer.accepted = true;
                signal(guard, out);
            }
            return Some((villager.id, villager.pos));
        }
        if self.dimension != crate::world::Dimension::Overworld
            || (12540..23460).contains(&day.rem_euclid(24000))
            || !(0..ticks).any(|_| self.rose_rng.next(8000) == 0)
        {
            return None;
        }
        // The reference can offer across glass into a neighboring pen.
        let (villager, _) = mobs
            .iter()
            .filter(|m| m.kind == 120 && m.health > 0)
            .map(|m| (m, distance(guard.pos, m.pos)))
            .filter(|(m, d)| *d <= 6. && !self.roses.values().any(|r| r.recipient == m.id))
            .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.id.cmp(&b.0.id)))?;
        let approach = clock + 80 + i64::from(self.rose_rng.next(240));
        self.roses.insert(
            guard.id,
            Rose {
                recipient: villager.id,
                approach,
                until: clock + 400,
                accepted: false,
            },
        );
        signal(guard, out);
        Some((villager.id, villager.pos))
    }
}
