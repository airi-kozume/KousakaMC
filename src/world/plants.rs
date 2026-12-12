//! Vegetation, lava and frozen blocks share the random ticks of active chunk sections.
use super::{
    BlockPos, Interaction, World,
    interaction::{Change, Effects, Updates},
    random::Draw,
};
use crate::{inventory::PlayerState, play::Pose};
use anyhow::Result;
use std::collections::{BTreeSet, VecDeque};

pub(super) fn draws() -> Result<Draw> {
    getrandom::u64()
        .map(Draw)
        .map_err(|_| anyhow::anyhow!("plant randomness unavailable"))
}
impl World {
    pub(crate) fn tend(
        &mut self,
        action: &Interaction,
        pose: &Pose,
        name: &str,
        inv: &mut PlayerState,
        slot: usize,
    ) -> Result<Option<Updates>> {
        let Some(face) = action.face else {
            return Ok(None);
        };
        let Some(item) = &inv.slots[slot] else {
            return Ok(None);
        };
        let id = item.id;
        if !matches!(id, 290..=295 | 351 | 361 | 362 | 372) || !action.in_reach {
            return Ok(None);
        }
        let p = action.target;
        let Some(above) = p.adjacent(1) else {
            return Ok(None);
        };
        let (ground, stage) = self.block(p);
        let mut changes = Vec::new();
        match id {
            290..=294 if face != 0 && matches!(ground, 2 | 3) && self.block(above).0 == 0 => {
                changes.push(Change::new(p, 60, 0))
            }
            295 | 361 | 362 if face == 1 && ground == 60 && self.block(above).0 == 0 => {
                let crop = match id {
                    361 => 104,
                    362 => 105,
                    _ => 59,
                };
                changes.push(Change::new(above, crop, 0))
            }
            372 if face == 1 && ground == 88 && self.block(above).0 == 0 => {
                changes.push(Change::new(above, 115, 0))
            }
            351 if item.damage == 15 && ground == 2 => {
                self.meadow(p, &mut draws()?, &mut changes);
            }
            351 if item.damage == 15 && ground == 59 && stage < 7 => {
                changes.push(Change::new(p, 59, 7))
            }
            351 if item.damage == 15 && matches!(ground, 104 | 105) => {
                // A mature stem still consumes bone meal, without forcing fruit.
                if stage != 7 {
                    changes.push(Change::new(p, ground as u8, 7));
                }
            }
            351 if item.damage == 15 && matches!(ground, 39 | 40) => {
                if !self.grow_mushroom(p, ground, &mut draws()?, &mut changes) {
                    return Ok(Some(Updates::default()));
                }
            }
            351 if item.damage == 15 && ground == 6 => {
                self.grow_sapling(p, stage & 3, &mut draws()?, &mut changes)
            }
            _ => return Ok(None),
        };
        let mut effects = Effects::default();
        if !self.creative {
            if matches!(id, 290..=294) {
                super::mining::wear_farming_tool(&mut inv.slots[slot]);
            } else if let Some(stack) = &mut inv.slots[slot] {
                stack.count -= 1;
                if stack.count == 0 {
                    inv.slots[slot] = None;
                }
            }
            effects.player = Some((name, Self::player_bytes(pose, inv)?));
        }
        Ok(Some(self.commit_blocks(&changes, effects)?))
    }
    // Flat fields on the original server typically gained about twenty
    // plants on the first dose and another ten on the second. Scatter
    // outward along grass, stopping a trail at a gap or obstruction.
    fn meadow(&self, origin: BlockPos, rng: &mut Draw, changes: &mut Vec<Change>) {
        for distance in 0..=7 {
            let attempts = if distance == 0 { 1 } else { 16 };
            'trial: for _ in 0..attempts {
                let mut ground = origin;
                for _ in 0..distance {
                    let dy = match rng.next(8) {
                        0 => -1,
                        1 => 1,
                        _ => 0,
                    };
                    let Some(y) = ground.y.checked_add_signed(dy) else {
                        continue 'trial;
                    };
                    ground = BlockPos {
                        x: ground.x + rng.next(3) - 1,
                        y,
                        z: ground.z + rng.next(3) - 1,
                    };
                    if self.block(ground).0 != 2
                        || !ground
                            .adjacent(1)
                            .is_some_and(|p| matches!(self.block(p).0, 0 | 31 | 37 | 38))
                    {
                        continue 'trial;
                    }
                }
                let Some(pos) = ground.adjacent(1) else {
                    continue;
                };
                if self.planned(changes, pos).0 == 0 {
                    let (id, meta) = match rng.next(24) {
                        0 => (38, 0),
                        1 | 2 => (37, 0),
                        _ => (31, 1),
                    };
                    changes.push(Change::new(pos, id, meta));
                }
            }
        }
    }

    fn supported_leaf(&self, leaf: BlockPos) -> bool {
        let mut seen = BTreeSet::from([leaf]);
        let mut queue = VecDeque::from([(leaf, 0)]);
        while let Some((p, d)) = queue.pop_front() {
            for q in (0..6).filter_map(|f| p.adjacent(f)) {
                if !seen.insert(q) {
                    continue;
                }
                if !self.contains(q) {
                    return true;
                } // Recheck after the neighboring terrain loads.
                match self.block(q).0 {
                    17 => return true,
                    18 if d < 3 => queue.push_back((q, d + 1)),
                    _ => (),
                }
            }
        }
        false
    }
    fn irrigated(&self, p: BlockPos) -> bool {
        (p.x - 4..=p.x + 4).any(|x| {
            (p.z - 4..=p.z + 4).any(|z| {
                (p.y..=p.y.saturating_add(1))
                    .any(|y| matches!(self.block(BlockPos { x, y, z }).0, 8 | 9))
            })
        })
    }
    fn growth_chance(&self, p: BlockPos, crop: u16) -> i32 {
        let mut fertility = 1.;
        for dx in -1..=1 {
            for dz in -1..=1 {
                let soil = BlockPos {
                    x: p.x + dx,
                    y: p.y - 1,
                    z: p.z + dz,
                };
                if let (60, wet) = self.block(soil) {
                    let strength = if wet > 0 { 3. } else { 1. };
                    fertility += if dx == 0 && dz == 0 {
                        strength
                    } else {
                        strength * 0.25
                    };
                }
            }
        }
        let same_crop = |dx, dz| {
            self.block(BlockPos {
                x: p.x + dx,
                z: p.z + dz,
                ..p
            })
            .0 == crop
        };
        if (same_crop(1, 0) || same_crop(-1, 0)) && (same_crop(0, 1) || same_crop(0, -1))
            || [-1, 1]
                .iter()
                .any(|&dx| [-1, 1].iter().any(|&dz| same_crop(dx, dz)))
        {
            fertility *= 0.5;
        }
        (25. / fertility) as i32 + 1
    }
    fn grow_fruit(&self, stem: BlockPos, fruit: u8, rng: &mut Draw, changes: &mut Vec<Change>) {
        // Consider pending growth too. A neighboring stem may have filled
        // the space earlier in the same tick batch across a chunk boundary.
        if (2..=5)
            .filter_map(|face| stem.adjacent(face))
            .any(|p| self.planned(changes, p).0 == u16::from(fruit))
        {
            return;
        }
        if let Some(target) = stem.adjacent(2 + rng.next(4) as u8)
            && let Some(soil) = target.adjacent(0)
            && self.planned(changes, target).0 == 0
            && matches!(self.planned(changes, soil).0, 2 | 3 | 60)
        {
            if self.planned(changes, soil).0 == 60 {
                changes.push(Change::new(soil, 3, 0));
            }
            changes.push(Change::new(target, fruit, 0));
        }
    }

    fn tick_soil(
        &self,
        p: BlockPos,
        kind: u8,
        day: i64,
        rng: &mut Draw,
        changes: &mut Vec<Change>,
    ) {
        let Some(above) = p.adjacent(1) else { return };
        let light = self.columns[&p.column()].level.brightness(above, day);
        if light < 4 && super::light::opacity(self.planned(changes, above).0) > 2 {
            changes.push(Change::new(p, 3, 0));
        } else if light >= 9 {
            for _ in 0..4 {
                let Some(y) = p.y.checked_add_signed((rng.next(5) - 3) as i8) else {
                    continue;
                };
                let q = BlockPos {
                    x: p.x + rng.next(3) - 1,
                    y,
                    z: p.z + rng.next(3) - 1,
                };
                if self.planned(changes, q).0 == 3
                    && let Some(cover) = q.adjacent(1)
                    && super::light::opacity(self.planned(changes, cover).0) <= 2
                    && self.columns[&q.column()].level.brightness(cover, day) >= 4
                {
                    changes.push(Change::new(q, kind, 0));
                }
            }
        }
    }

    // Count the local population before this random-tick batch. Airborne
    // extensions below a vine were observed even on crowded walls.
    fn crowded_vines(&self, p: BlockPos) -> bool {
        let mut count = 0;
        for y in p.y.saturating_sub(1)..=p.y.saturating_add(1) {
            for z in p.z - 4..=p.z + 4 {
                for x in p.x - 4..=p.x + 4 {
                    if self.block(BlockPos { x, y, z }).0 == 106 {
                        count += 1;
                        if count >= 5 {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    fn spread_wall_vine(&self, p: BlockPos, mask: u8, direction: u8, changes: &mut Vec<Change>) {
        use super::interaction::{VINE_WALLS, vine_support};
        let Some((wall, _)) = VINE_WALLS.into_iter().find(|&(_, m)| m == mask) else {
            return;
        };
        let Some(next) = p.adjacent(direction) else {
            return;
        };
        if !self.contains(next) || self.planned(changes, next).0 != 0 {
            return;
        }
        let Some(behind) = next.adjacent(wall ^ 1) else {
            return;
        };
        if !self.contains(behind) || self.crowded_vines(p) {
            return;
        }
        // An upright panel carries the same attachment onto the next cell.
        // On a bare post the strand can turn onto the post's other face.
        let support = self.planned(changes, behind).0;
        if vine_support(support) {
            changes.push(Change::new(next, 106, mask));
        } else if support == 0
            && direction >= 2
            && direction / 2 != wall / 2
            && let Some(post) = p.adjacent(wall ^ 1)
            && vine_support(self.planned(changes, post).0)
            && let Some((_, side)) = VINE_WALLS.into_iter().find(|&(face, _)| face == direction)
        {
            changes.push(Change::new(behind, 106, side));
        }
    }

    pub(crate) fn plant_ticks(
        &mut self,
        elapsed: u32,
        day: i64,
        seed: u64,
        fire_spread: bool,
    ) -> Result<Updates> {
        let mut rng = Draw(seed);
        let mut wall_rng = Draw(super::random::mix(seed ^ 0x57414c4c));
        let mut vine_rng = Draw(super::random::mix(seed ^ 0x56494e45));
        let mut soil_rng = Draw(super::random::mix(seed ^ 0x534f494c));
        let mut positions = BTreeSet::new();
        for (&(cx, cz), chunk) in &self.columns {
            if !self
                .subscriptions
                .values()
                .any(|&((x, z), r)| (cx - x).abs() <= r && (cz - z).abs() <= r)
            {
                continue;
            }
            // Keep a recorded seed independent of the hash map's iteration order.
            let column_bits = (u64::from(cx as u32) << 32) | u64::from(cz as u32);
            let mut draws = Draw(seed ^ super::random::mix(column_bits));
            for section in chunk
                .level
                .sections
                .iter()
                .filter(|s| s.random_tick_blocks > 0)
            {
                for _ in 0..elapsed.min(200) * 3 {
                    let i = draws.next(4096) as usize;
                    if super::random_tick_block(section.blocks[i] as u8) {
                        positions.insert(BlockPos {
                            x: cx * 16 + (i % 16) as i32,
                            z: cz * 16 + (i / 16 % 16) as i32,
                            y: (section.y as usize * 16 + i / 256) as u8,
                        });
                    }
                }
            }
        }
        let mut changes = Vec::new();
        let mut effects = Effects::default();
        for p in positions {
            let (id, m) = self.planned(&changes, p);
            match id {
                2 | 110 => self.tick_soil(p, id as u8, day, &mut soil_rng, &mut changes),
                6 if p
                    .adjacent(1)
                    .is_some_and(|q| self.columns[&q.column()].level.brightness(q, day) >= 9)
                    && rng.next(7) == 0 =>
                {
                    if m & 8 == 0 {
                        changes.push(Change::new(p, 6, m | 8));
                    } else {
                        self.grow_sapling(p, m & 3, &mut rng, &mut changes);
                    }
                }
                11 if fire_spread => self.lava_ignition(p, &mut rng, &mut changes),
                18 if m & 4 == 0 && !self.supported_leaf(p) => {
                    changes.push(Change::new(p, 0, 0));
                    if let Some(stack) = super::mining::harvest(id, m, 0)? {
                        effects.drops.push((p, stack));
                    }
                }
                39 | 40 => self.tick_mushroom(p, id, &mut rng, &mut changes, &mut effects),
                78 | 79 if self.dimension == super::Dimension::Overworld => {
                    let light = self.columns[&p.column()].level.block_light(p);
                    if id == 78 && light >= 12 {
                        changes.push(Change::new(p, 0, 0));
                    } else if id == 79 && light >= 9 {
                        changes.push(Change::new(p, 9, 0));
                    }
                }
                81 | 83 => self.tick_stalk(p, id, m, &mut changes, &mut effects),
                // Java strands beneath a two-wall vine inherited either face or
                // both. Sample a subset, leaving the cell empty for a zero mask.
                106 if p.y > 1 && m != 0 && m.count_ones() <= 2 => {
                    if m.is_power_of_two() {
                        let roll = wall_rng.next(48);
                        let direction = match roll {
                            0 => Some(1),
                            1..=4 => {
                                let axis_faces = if matches!(m, 1 | 4) { 4 } else { 2 };
                                Some(axis_faces + (roll as u8 & 1))
                            }
                            _ => None,
                        };
                        if let Some(side) = direction {
                            self.spread_wall_vine(p, m, side, &mut changes);
                            continue;
                        }
                    }
                    let below = p.adjacent(0).unwrap();
                    if self.planned(&changes, below).0 == 0
                        && vine_rng.next(if m.is_power_of_two() { 12 } else { 8 }) == 0
                    {
                        let inherited = m & vine_rng.next(16) as u8;
                        if inherited != 0 {
                            changes.push(Change::new(below, 106, inherited));
                        }
                    }
                }
                115 if self.dimension == super::Dimension::Nether && m < 3 && rng.next(10) == 0 => {
                    changes.push(Change::new(p, 115, m + 1));
                }
                60 => {
                    let wet = p.adjacent(1).is_some_and(|above| self.rained_on(above))
                        || self.irrigated(p);
                    if wet && m != 7 {
                        changes.push(Change::new(p, 60, 7));
                    } else if !wet && m > 0 {
                        changes.push(Change::new(p, 60, m - 1));
                    } else if !wet
                        && p.adjacent(1)
                            .is_none_or(|q| !matches!(self.planned(&changes, q).0, 59 | 104 | 105))
                    {
                        changes.push(Change::new(p, 3, 0));
                    }
                }
                59 | 104 | 105
                    if (m < 7 || id != 59)
                        && p.y > 0
                        && self.block(p.adjacent(0).unwrap()).0 == 60
                        && self.columns[&p.column()].level.brightness(p, day) >= 9
                        && rng.next(self.growth_chance(p, id)) == 0 =>
                {
                    if m < 7 {
                        changes.push(Change::new(p, id as u8, m + 1));
                    } else {
                        self.grow_fruit(
                            p,
                            if id == 104 { 86 } else { 103 },
                            &mut rng,
                            &mut changes,
                        );
                    }
                }
                _ => (),
            }
        }
        if changes.is_empty() {
            return Ok(Updates::default());
        }
        self.commit_blocks(&changes, effects)
    }
}
