//! Plan paired and single-block changes against one authoritative world revision.
use super::{BlockPos, Container, Coord, Tags, World, light::opacity};
use crate::{
    inventory::{Item, PlayerState},
    play::Pose,
};
use anyhow::{Context, Result};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy)]
pub(super) struct Change {
    pub(super) pos: BlockPos,
    pub(super) id: u8,
    pub(super) meta: u8,
}
impl Change {
    pub(super) fn new(pos: BlockPos, id: u8, meta: u8) -> Self {
        Self { pos, id, meta }
    }
}
fn door(id: u16) -> bool {
    matches!(id, 64 | 71)
}

pub struct Interaction {
    pub target: BlockPos,
    pub face: Option<u8>,
    pub held: (u8, u8),
    pub yaw: f32,
    pub feet: [f64; 3],
    pub in_reach: bool,
}
pub struct SurvivalEdit<'a> {
    pub name: &'a str,
    pub pose: &'a Pose,
    pub inventory: &'a mut PlayerState,
    pub selected: usize,
    pub mined: Option<(u16, u8)>,
}
#[derive(Default)]
pub(super) struct Effects<'a> {
    pub(super) moving_tiles: Vec<(BlockPos, Tags)>,
    pub(super) piston_action: Option<(BlockPos, u8, u8)>,
    pub(super) falling: Option<(Coord, fastnbt::Value)>,
    pub(super) primed: Vec<(BlockPos, i16)>,
    pub(super) fluid_done: Vec<BlockPos>,
    lamp_timers: Vec<(BlockPos, bool)>,
    note_power: BTreeMap<BlockPos, bool>,
    signal_timers: Vec<(BlockPos, u8, i32)>,
    pub(super) remove_entity: Option<(Coord, usize)>,
    pub(super) replace_entity: Option<(Coord, usize, Tags)>,
    pub(super) orbs: Vec<([f64; 3], i16)>,
    pub(super) new_mob: Option<(Coord, Tags)>,
    pub(super) tile: Option<(BlockPos, Tags)>,
    pub(super) drops: Vec<(BlockPos, Item)>,
    pub(super) player: Option<(&'a str, Vec<u8>)>,
}

#[derive(Default)]
pub struct Updates {
    pub(crate) records: Vec<(BlockPos, i16)>,
    pub changes: Vec<(Coord, Vec<u8>)>,
    pub correction: Vec<u8>,
    pub sign: Option<BlockPos>,
    pub container: Option<Container>,
}
impl World {
    fn correction(&self, positions: &[BlockPos]) -> Vec<u8> {
        let mut out = Vec::new();
        for &p in positions {
            if self.contains(p) {
                let (id, meta) = self.block(p);
                out.extend(p.packet(id as u8, meta));
            }
        }
        out
    }

    pub(crate) fn move_dragon_egg(&mut self, p: BlockPos) -> Result<Updates> {
        let mut draw = super::random::Draw(super::random::seed()?);
        for _ in 0..1000 {
            let x = p.x + draw.next(16) - draw.next(16);
            let z = p.z + draw.next(16) - draw.next(16);
            let Ok(y) = u8::try_from(i32::from(p.y) + draw.next(8) - draw.next(8)) else {
                continue;
            };
            let dest = BlockPos { x, y, z };
            if x.abs() >= 30_000_000
                || z.abs() >= 30_000_000
                || !self.load(dest.column())?
                || self.block(dest).0 != 0
            {
                continue;
            }
            let mut changes = vec![Change::new(p, 0, 0), Change::new(dest, 122, 0)];
            self.update_attachments(&mut changes);
            let mut effects = Effects::default();
            self.update_power(&mut changes, &mut effects)?;
            return self.commit_blocks(&changes, effects);
        }
        Ok(Updates {
            correction: self.correction(&[p]),
            ..Default::default()
        })
    }

    pub(crate) fn eat_cake(
        &mut self,
        p: BlockPos,
        meta: u8,
        name: &str,
        pose: &Pose,
        inventory: &mut PlayerState,
    ) -> Result<Updates> {
        let life = &mut inventory.life;
        if self.creative || life.food >= 20 {
            return Ok(Updates {
                correction: self.correction(&[p]),
                ..Default::default()
            });
        }
        life.food = (life.food + 2).min(20);
        life.saturation = (life.saturation + 0.4).min(life.food as f32);
        let health = life.packet();
        let next = if meta < 5 {
            Change::new(p, 92, meta + 1)
        } else {
            Change::new(p, 0, 0)
        };
        let effects = Effects {
            player: Some((name, Self::player_bytes(pose, inventory)?)),
            ..Default::default()
        };
        let mut update = self.commit_blocks(&[next], effects)?;
        update.correction.extend(health);
        Ok(update)
    }

    // Return a broadcast after a committed edit, or an authoritative correction
    // for the acting client after a failed prediction.
    pub fn interact(
        &mut self,
        action: Interaction,
        survival: Option<SurvivalEdit<'_>>,
    ) -> Result<Updates> {
        let Interaction {
            target: p,
            face,
            held,
            yaw,
            feet,
            in_reach,
        } = action;
        if !in_reach || !self.load(p.column())? {
            return Ok(Updates::default());
        }
        // Interactions may use neighboring blocks after their view cache entries were evicted.
        for dx in [-3, 3] {
            for dz in [-3, 3] {
                self.load(((p.x + dx).div_euclid(16), (p.z + dz).div_euclid(16)))?;
            }
        }
        let (clicked, meta) = self.block(p);
        if face.is_none()
            && let Some(s) = &survival
            && s.mined != Some((clicked, meta))
        {
            return Ok(Updates {
                correction: self.correction(&[p]),
                ..Default::default()
            });
        }
        let direction = ((yaw.rem_euclid(360.) / 90. + 0.5).floor() as u8) & 3;
        let mut placed = false;
        let mut correct = vec![p];
        let mut changes = Vec::new();
        match face {
            None if clicked != 0 => {
                self.remove_block_parts(p, clicked, meta, &mut changes);
                if clicked == 79
                    && survival.is_some()
                    && self.dimension != super::Dimension::Nether
                    && p.adjacent(0).is_some_and(|q| {
                        let (id, meta) = self.block(q);
                        matches!(id, 8..=11) || super::ground::motion::extent(id, meta).is_some()
                    })
                {
                    changes[0] = Change::new(p, 8, 0);
                }
            }
            Some(_) if clicked == 23 => {
                return Ok(Updates {
                    container: Some(Container::Dispenser(p)),
                    ..Default::default()
                });
            }
            Some(_) if clicked == 116 => {
                return Ok(Updates {
                    container: Some(Container::Enchant(p)),
                    ..Default::default()
                });
            }
            Some(_) if clicked == 58 => {
                return Ok(Updates {
                    container: Some(Container::Workbench(p)),
                    ..Default::default()
                });
            }
            Some(_) if clicked == 54 => {
                return Ok(Updates {
                    container: self.chest_halves(p)?.map(Container::Chest),
                    ..Default::default()
                });
            }
            Some(_) if clicked == 117 => {
                return Ok(Updates {
                    container: Some(Container::Brewing(p)),
                    ..Default::default()
                });
            }
            Some(_) if matches!(clicked, 61 | 62) => {
                return Ok(Updates {
                    container: Some(Container::Furnace(p)),
                    ..Default::default()
                });
            }
            Some(_) if clicked == 77 => {
                if meta & 8 == 0 {
                    changes.push(Change::new(p, 77, meta | 8));
                }
            }
            Some(_) if matches!(clicked, 93 | 94) => {
                changes.push(Change::new(p, clicked as u8, (meta + 4) & 15));
            }
            Some(_) if clicked == 69 => {
                changes.push(Change::new(p, 69, meta ^ 8));
            }
            Some(_) if matches!(clicked, 96 | 107) => {
                // Opening a gate from behind reverses its facing. Closing
                // retains the last direction. A trapdoor keeps its hinge.
                let facing = if clicked == 107 && meta == (direction ^ 2) {
                    direction
                } else {
                    meta
                };
                changes.push(Change::new(p, clicked as u8, facing ^ 4));
            }
            Some(_) if door(clicked) => {
                let bottom = if meta & 8 == 0 {
                    Some(p)
                } else {
                    p.adjacent(0)
                };
                if let Some(base) = bottom
                    && let Some(top) = base.adjacent(1)
                {
                    let (id, lower) = self.block(base);
                    let (upper_id, upper) = self.block(top);
                    correct.extend([base, top]);
                    if clicked == 64
                        && id == clicked
                        && upper_id == id
                        && lower & 8 == 0
                        && upper & 8 != 0
                    {
                        changes.push(Change::new(base, 64, lower ^ 4));
                        changes.push(Change::new(top, 64, upper));
                    }
                }
            }
            Some(255) if held.0 == 111 => {
                if let Some(top) = p.adjacent(1)
                    && matches!((clicked, meta), (8 | 9, 0))
                    && self.block(top).0 == 0
                {
                    changes.push(Change::new(top, 111, 0));
                    placed = true;
                }
            }
            Some(side) => {
                let (id, damage) = held;
                // Snow forces a floor click. Tall grass and dead bushes
                // keep the clicked face even when replacing the plant.
                let block_item = !matches!(id, 26 | 63 | 64 | 68 | 71);
                let on_snow = clicked == 78 && block_item;
                let on_plant = matches!(clicked, 31 | 32) && block_item && id != 55;
                let dest = if (on_snow || on_plant) && side <= 5 {
                    Some(p)
                } else {
                    p.adjacent(side)
                };
                if let Some(target) = dest
                    && self.load(target.column())?
                {
                    if target != p {
                        correct.push(target);
                    }
                    let side = if on_snow { 1 } else { side };
                    let support = if target == p {
                        p.adjacent(side ^ 1).map_or(0, |q| self.block(q).0)
                    } else {
                        clicked
                    };
                    let (old, data) = self.block(target);
                    // Dust replaces directly clicked snow only. A bed
                    // requires empty space even above a solid base.
                    let occupant = if matches!(old, 31 | 32 | 78)
                        && id != 26
                        && (id != 55 || on_snow)
                        && !(old == 78 && id == 78)
                    {
                        0
                    } else {
                        old
                    };
                    if id == 78 {
                        if clicked != 0
                            && occupant == 0
                            && target
                                .adjacent(0)
                                .is_some_and(|q| snow_support(self.block(q).0))
                        {
                            changes.push(Change::new(target, 78, 0));
                        }
                    } else if id == 44 && clicked != 0 {
                        let variant = damage & 7;
                        // A click on the exposed horizontal face fills the
                        // existing slab first. A side click can join a slab
                        // in the neighboring cell without touching its support.
                        let exposed = (meta & 8 == 0 && side == 1) || (meta & 8 != 0 && side == 0);
                        if clicked == 44 && meta & 7 == variant && exposed {
                            changes.push(Change::new(p, 43, variant));
                        } else if occupant == 44 && data & 7 == variant {
                            changes.push(Change::new(target, 43, variant));
                        } else if matches!(occupant, 0 | 8..=11) {
                            changes.push(Change::new(
                                target,
                                44,
                                variant | if side == 0 { 8 } else { 0 },
                            ));
                        }
                    } else if matches!(id, 53 | 67 | 108 | 109 | 114) {
                        if clicked != 0 && matches!(occupant, 0 | 8..=11) {
                            let facing = [2, 1, 3, 0][usize::from(direction)];
                            changes.push(Change::new(
                                target,
                                id,
                                facing | if side == 0 { 4 } else { 0 },
                            ));
                        }
                    } else if matches!(id, 86 | 91) {
                        if clicked != 0
                            && matches!(occupant, 0 | 8..=11)
                            && target
                                .adjacent(0)
                                .is_some_and(|p| supports_door(self.block(p).0))
                        {
                            changes.push(Change::new(target, id, direction ^ 2));
                        }
                    } else if id == 106 {
                        if vine_support(support)
                            && matches!(occupant, 0 | 8..=11 | 106)
                            && let Some((_, mask)) =
                                VINE_WALLS.into_iter().find(|(face, _)| *face == side)
                        {
                            changes.push(Change::new(target, 106, mask));
                        }
                    } else if id == 65 {
                        // A floor click can still attach to a neighboring wall.
                        let mut faces = std::iter::once(side)
                            .filter(|f| (2..=5).contains(f))
                            .chain(2..=5);
                        if clicked != 0
                            && matches!(occupant, 0 | 8..=11)
                            && let Some(facing) = faces.find(|f| {
                                target
                                    .adjacent(*f ^ 1)
                                    .is_some_and(|q| supports_door(self.block(q).0))
                            })
                        {
                            changes.push(Change::new(target, 65, facing));
                        }
                    } else if id == 96 {
                        if (2..=5).contains(&side) && supports_door(support) && occupant == 0 {
                            changes.push(Change::new(target, 96, side - 2));
                        }
                    } else if id == 107 {
                        if clicked != 0
                            && occupant == 0
                            && target.adjacent(0).is_some_and(|q| {
                                let (base, m) = self.block(q);
                                super::ground::motion::extent(base, m).is_some()
                            })
                        {
                            changes.push(Change::new(target, 107, direction));
                        }
                    } else if id == 92 {
                        if clicked != 0
                            && occupant == 0
                            && target.adjacent(0).is_some_and(|below| {
                                let (base, m) = self.block(below);
                                super::ground::motion::extent(base, m).is_some()
                            })
                        {
                            changes.push(Change::new(target, 92, 0));
                        }
                    } else if id == 32 {
                        if clicked != 0
                            && occupant == 0
                            && old != 32
                            && target
                                .adjacent(0)
                                .is_some_and(|below| self.block(below).0 == 12)
                        {
                            changes.push(Change::new(target, 32, 0));
                        }
                    } else if matches!(id, 31 | 37 | 38) {
                        if clicked != 0
                            && occupant == 0
                            && target
                                .adjacent(0)
                                .is_some_and(|below| matches!(self.block(below).0, 2 | 3 | 60))
                        {
                            changes.push(Change::new(
                                target,
                                id,
                                if id == 31 { damage } else { 0 },
                            ));
                        }
                    } else if matches!(id, 39 | 40) {
                        if clicked != 0 && occupant == 0 && self.mushroom_site(target) {
                            changes.push(Change::new(target, id, 0));
                        }
                    } else if id == 111 {
                        // Direct block clicks check the settled water ID. A
                        // later neighbor change rechecks the water level.
                        if clicked != 0
                            && occupant == 0
                            && target.adjacent(0).is_some_and(|q| self.block(q).0 == 9)
                        {
                            changes.push(Change::new(target, id, 0));
                        }
                    } else if matches!(id, 81 | 83) {
                        if clicked != 0
                            && occupant == 0
                            && self.stalk_supported(target, id.into(), &[])
                        {
                            changes.push(Change::new(target, id, 0));
                        }
                    } else if id == 54 && clicked != 0 && occupant == 0 {
                        let neighbors: Vec<_> = (2..6)
                            .filter_map(|f| target.adjacent(f))
                            .filter(|&q| self.block(q).0 == 54)
                            .collect();
                        if neighbors.len() <= 1
                            && neighbors.iter().all(|q| {
                                (2..6)
                                    .filter_map(|f| q.adjacent(f))
                                    .all(|n| self.block(n).0 != 54)
                            })
                        {
                            let meta = [2, 5, 3, 4]
                                [((yaw.rem_euclid(360.) / 90. + 0.5).floor() as usize) % 4];
                            changes.push(Change::new(target, 54, meta));
                        }
                    } else if matches!(id, 27 | 28 | 55 | 66 | 70 | 72) {
                        if clicked != 0
                            && occupant == 0
                            && target.adjacent(0).is_some_and(|q| {
                                let below = self.block(q).0;
                                super::rail::support(below)
                                    || matches!((id, below), (70 | 72, 85) | (55, 89))
                            })
                        {
                            changes.push(Change::new(target, id, 0));
                        }
                    } else if matches!(id, 23 | 61) && clicked != 0 && occupant == 0 {
                        let facing =
                            [2, 5, 3, 4][((yaw.rem_euclid(360.) / 90. + 0.5).floor() as usize) % 4];
                        changes.push(Change::new(target, id, facing));
                    } else if matches!(id, 63 | 68) {
                        if side != 0 && super::sign::support(clicked) && occupant == 0 {
                            let (id, meta) = if side == 1 {
                                (63, ((yaw.rem_euclid(360.) / 22.5 + 8.5).floor() as u8) % 16)
                            } else {
                                (68, side)
                            };
                            changes.push(Change::new(target, id, meta));
                        }
                    } else if id == 120 && clicked != 0 && occupant == 0 {
                        let facing = ((yaw.rem_euclid(360.) / 90. + 0.5).floor() as u8 + 2) & 3;
                        changes.push(Change::new(target, 120, facing));
                    } else if id == 6 {
                        if occupant == 0
                            && target
                                .adjacent(0)
                                .is_some_and(|q| matches!(self.block(q).0, 2 | 3 | 60))
                        {
                            changes.push(Change::new(target, 6, damage & 3));
                        }
                    } else if id == 26 {
                        let facing = ((yaw.rem_euclid(360.) / 90. + 0.5).floor() as u8) % 4;
                        let head = target.adjacent([3, 4, 2, 5][usize::from(facing)]).unwrap();
                        correct.push(head);
                        if side == 1
                            && supports_door(clicked)
                            && self.contains(head)
                            && occupant == 0
                            && self.block(head).0 == 0
                            && head
                                .adjacent(0)
                                .is_some_and(|base| supports_door(self.block(base).0))
                        {
                            changes.extend([
                                Change::new(target, 26, facing),
                                Change::new(head, 26, facing | 8),
                            ]);
                        }
                    } else if matches!(id, 29 | 33) {
                        if clicked != 0 && occupant == 0 {
                            changes.push(Change::new(
                                target,
                                id,
                                super::piston::facing(target, feet, yaw),
                            ));
                        }
                    } else if matches!(id, 93 | 94) {
                        if target
                            .adjacent(0)
                            .is_some_and(|q| super::rail::support(self.block(q).0))
                            && occupant == 0
                        {
                            let facing = ((yaw.rem_euclid(360.) / 90. + 2.5).floor() as u8) % 4;
                            changes.push(Change::new(target, 93, facing));
                        }
                    } else if matches!(id, 50 | 75 | 76) {
                        if clicked != 0
                            && occupant == 0
                            && let Some(mount) = self.torch_mount(target, side)
                        {
                            changes.push(Change::new(target, id, mount));
                        }
                    } else if matches!(id, 69 | 77) {
                        if side != 0
                            && (id != 77 || side != 1)
                            && super::rail::support(support)
                            && occupant == 0
                        {
                            let mut mount = [0, 5, 4, 3, 2, 1][side as usize];
                            if side == 1 && id == 69 {
                                mount += (getrandom::u32()
                                    .map_err(|_| anyhow::anyhow!("random source unavailable"))?
                                    & 1) as u8;
                            }
                            changes.push(Change::new(target, id, mount));
                        }
                    } else if door(u16::from(id)) {
                        if let Some(top) = target.adjacent(1) {
                            correct.push(top);
                            if side == 1
                                && supports_door(clicked)
                                && occupant == 0
                                && self.block(top).0 == 0
                            {
                                let facing = ((yaw.rem_euclid(360.) / 90. + 1.5).floor() as u8) % 4;
                                let hinge = self.hinge(target, id, facing);
                                changes.extend([
                                    Change::new(target, id, facing),
                                    Change::new(top, id, 8 | hinge),
                                ]);
                            }
                        }
                    } else if clicked != 0 && id != 0 && matches!(occupant, 0 | 8..=11) {
                        changes.push(Change::new(target, id, damage));
                    }
                }
                placed = !changes.is_empty();
            }
            _ => {}
        }
        if changes.is_empty() {
            return Ok(Updates {
                correction: self.correction(&correct),
                ..Default::default()
            });
        }
        let mut effects = Effects::default();
        if clicked == 97 && face.is_none() {
            effects.new_mob = Some(self.hatch_silverfish(p));
        } else if placed
            && let Some(head) = changes.iter().find(|c| c.id == 86).map(|c| c.pos)
            && let Some((pattern, key, mob)) = self.pumpkin_golem(head)
        {
            changes = pattern.into_iter().map(|p| Change::new(p, 0, 0)).collect();
            effects.new_mob = Some((key, mob));
        }
        self.update_attachments(&mut changes);
        for c in &changes {
            if c.pos != p && c.id == 0 {
                let (id, meta) = self.block(c.pos);
                if clicked == 34 && matches!(id, 29 | 33) {
                    effects.drops.push((c.pos, Item::new(id as i16, 1, 0)));
                }
                if id == 6 {
                    effects
                        .drops
                        .push((c.pos, Item::new(6, 1, (meta & 3).into())));
                }
                if matches!(
                    id,
                    27 | 28 | 31 | 37..=40 | 50 | 55 | 63 | 65 | 66 | 68 | 69 | 70 | 72 | 75
                        ..=77 | 93 | 94 | 96 | 104 | 105 | 115
                ) && let Some(item) = super::mining::detached(id, meta)?
                {
                    effects.drops.push((c.pos, item));
                }
            }
        }
        self.update_power(&mut changes, &mut effects)?;
        if let Some(s) = survival {
            if placed {
                if let Some(item) = s.inventory.slots[s.selected].as_mut() {
                    item.count -= 1;
                    if item.count <= 0 {
                        s.inventory.slots[s.selected] = None;
                    }
                }
                effects.player = Some((s.name, Self::player_bytes(s.pose, s.inventory)?));
            } else if face.is_none() {
                if clicked == 59 && meta == 7 {
                    let mut rolls = super::plants::draws()?;
                    for _ in 0..3 {
                        if rolls.next(15) <= 7 {
                            effects.drops.push((p, Item::new(295, 1, 0)));
                        }
                    }
                }
                let held = s.inventory.slots[s.selected].as_ref();
                if clicked == 71 && meta & 8 != 0 {
                    // Breaking the upper iron panel detaches the lower one.
                    // Java releases an item there even with an empty hand.
                    if let Some(base) = p.adjacent(0)
                        && matches!(self.block(base), (71, m) if m & 8 == 0)
                    {
                        effects.drops.push((base, Item::new(330, 1, 0)));
                    }
                } else if let Some(item) = super::mining::player_harvest(clicked, meta, held)? {
                    if matches!((clicked, item.id), (80, 332) | (43, 44) | (82, 337)) {
                        effects.drops.extend(
                            (0..item.count).map(|_| (p, Item::new(item.id, 1, item.damage))),
                        );
                    } else {
                        effects.drops.push((p, item));
                    }
                }
                if (super::break_ticks(clicked, held).is_some_and(|ticks| ticks > 0)
                    || (clicked == 31 && held.is_some_and(|item| item.id == 359)))
                    && super::mining::wear_tool(&mut s.inventory.slots[s.selected], clicked)
                {
                    effects.player = Some((s.name, Self::player_bytes(s.pose, s.inventory)?));
                }
            }
        }
        self.commit_blocks(&changes, effects)
    }

    pub(super) fn planned(&self, changes: &[Change], p: BlockPos) -> (u16, u8) {
        changes
            .iter()
            .rev()
            .find(|c| c.pos == p)
            .map_or_else(|| self.block(p), |c| (u16::from(c.id), c.meta))
    }

    pub(super) fn remove_block_parts(
        &self,
        p: BlockPos,
        clicked: u16,
        meta: u8,
        changes: &mut Vec<Change>,
    ) {
        changes.push(Change::new(p, 0, 0));
        if clicked == 34 {
            let face = meta & 7;
            if face < 6
                && let Some(base) = p.adjacent(face ^ 1)
                && matches!(self.block(base),(29|33,m) if m==face|8)
            {
                changes.push(Change::new(base, 0, 0));
            }
        } else if matches!(clicked, 29 | 33) && meta & 8 != 0 {
            let face = meta & 7;
            if face < 6
                && let Some(head) = p.adjacent(face)
                && matches!(self.block(head),(34,m) if m&7==face)
            {
                changes.push(Change::new(head, 0, 0));
            }
        } else if clicked == 26 {
            let other_face = [3, 4, 2, 5][usize::from(meta & 3)] ^ u8::from(meta & 8 != 0);
            if let Some(other) = p.adjacent(other_face)
                && matches!(self.block(other),(26,m) if m & !4 == (meta ^ 8) & !4)
            {
                changes.push(Change::new(other, 0, 0));
            }
        } else if door(clicked) {
            let top = meta & 8 != 0;
            if let Some(other) = p.adjacent(if top { 0 } else { 1 }) {
                let (id, m) = self.block(other);
                if id == clicked && (m & 8 != 0) != top {
                    changes.push(Change::new(other, 0, 0));
                }
            }
        } else if let Some(base) = p.adjacent(1) {
            let (id, m) = self.block(base);
            if door(id) && m & 8 == 0 {
                changes.push(Change::new(base, 0, 0));
                if let Some(top) = base.adjacent(1)
                    && self.block(top).0 == id
                {
                    changes.push(Change::new(top, 0, 0));
                }
            }
        }
    }

    pub(super) fn blast_blocks(
        &mut self,
        cells: &BTreeSet<BlockPos>,
        remove_entity: Option<(Coord, usize)>,
    ) -> Result<Updates> {
        let mut changes = Vec::new();
        for &p in cells {
            let (id, meta) = self.block(p);
            if id != 0 {
                self.remove_block_parts(p, id, meta, &mut changes);
            }
        }
        changes.sort_by_key(|c| c.pos);
        changes.dedup_by_key(|c| c.pos);
        self.update_attachments(&mut changes);
        let mut effects = Effects {
            remove_entity,
            ..Default::default()
        };
        // The observed flat-world blast scatters individual dirt entities. Roll once per broken block.
        let mut rng = getrandom::u32().map_err(|_| anyhow::anyhow!("random source unavailable"))?;
        for c in &changes {
            let (id, meta) = self.block(c.pos);
            if c.id != 0 || matches!(id, 26 | 64 | 71) && meta & 8 != 0 {
                continue;
            }
            rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
            if id == 46 {
                effects.primed.push((c.pos, 10 + (rng % 20) as i16));
            } else if rng % 100 < 30
                && let Some(item) = super::mining::harvest(id, meta, 278)?
            {
                effects.drops.push((c.pos, item));
            }
        }
        self.update_power(&mut changes, &mut effects)?;
        self.commit_blocks(&changes, effects)
    }

    // An unsupported click can still attach the torch to another wall.
    // The measured search order is west, east, north, south, then floor.
    fn torch_mount(&self, target: BlockPos, clicked: u8) -> Option<u8> {
        [clicked, 5, 4, 3, 2, 1].into_iter().find_map(|face| {
            if !(1..=5).contains(&face) {
                return None;
            }
            let (id, meta) = self.block(target.adjacent(face ^ 1)?);
            let upright = face == 1
                && (matches!(id, 20 | 85 | 113)
                    || matches!(id, 53 | 67 | 108 | 109 | 114) && meta & 4 != 0);
            (upright || super::rail::support(id)).then_some(6 - face)
        })
    }

    pub(super) fn update_attachments(&self, changes: &mut Vec<Change>) {
        self.plan_detachments(changes, false);
    }

    pub(super) fn piston_attachments(
        &self,
        changes: &mut Vec<Change>,
        effects: &mut Effects<'_>,
    ) -> Result<()> {
        let initial = changes.len();
        self.plan_detachments(changes, true);
        for change in &changes[initial..] {
            let (id, meta) = self.block(change.pos);
            if let Some(item) = super::mining::detached(id, meta)? {
                effects.drops.push((change.pos, item));
            }
        }
        Ok(())
    }

    fn plan_detachments(&self, changes: &mut Vec<Change>, piston: bool) {
        let initial = changes.len();
        let mut cursor = 0;
        while let Some(&c) = changes.get(cursor) {
            cursor += 1;
            if c.id != 0 && !(piston && c.id == 36) {
                continue;
            }
            for face in 0..6 {
                let Some(q) = c.pos.adjacent(face) else {
                    continue;
                };
                let (id, meta) = self.planned(changes, q);
                // Signs survive on the extended head until it retracts into air.
                // Follow chained signs without recursively visiting other mounts.
                if c.id == 0 && (id == 63 && face == 1 || id == 68 && face >= 2 && meta == face) {
                    changes.push(Change::new(q, 0, 0));
                } else if cursor > initial {
                    continue;
                } else if id == 65 && meta == face
                    || id == 96 && (meta & 3) + 2 == face
                    || matches!(id, 50 | 69 | 75 | 76 | 77) && mount_face(meta) == Some(face)
                    || matches!(id, 55 | 70 | 72 | 78 | 93 | 94) && face == 1
                {
                    changes.push(Change::new(q, 0, 0));
                } else if piston {
                    continue;
                } else if face == 1
                    && matches!(id, 6 | 31 | 32 | 37..=40 | 59 | 92 | 104 | 105 | 115)
                    || super::rail::track(id)
                        && (face == 1 || super::rail::uphill(id, meta) == Some(face ^ 1))
                {
                    changes.push(Change::new(q, 0, 0));
                } else if face == 1 && id == 26 {
                    changes.push(Change::new(q, 0, 0));
                    let direction = [3, 4, 2, 5][usize::from(meta & 3)] ^ u8::from(meta & 8 != 0);
                    if let Some(other) = q.adjacent(direction)
                        && matches!(self.planned(changes,other),(26,m) if m & !4 == (meta ^ 8) & !4)
                    {
                        changes.push(Change::new(other, 0, 0));
                    }
                }
            }
        }
    }

    pub(super) fn update_power(
        &mut self,
        changes: &mut Vec<Change>,
        effects: &mut Effects<'_>,
    ) -> Result<()> {
        self.update_wires(changes)?;
        let mut candidates = BTreeSet::new();
        for change in changes.iter() {
            if change.id == 46 {
                candidates.insert(change.pos);
            }
            for side in (0..6).filter_map(|f| change.pos.adjacent(f)) {
                for p in std::iter::once(side).chain((0..6).filter_map(|f| side.adjacent(f))) {
                    if self.block(p).0 == 46 {
                        candidates.insert(p);
                    }
                }
            }
        }
        let mut primed = false;
        for p in candidates {
            let read = |q| self.planned(changes, q);
            if read(p).0 == 46 && super::wire::receives_signal(&read, p) {
                changes.push(Change::new(p, 0, 0));
                effects.primed.push((p, 80));
                primed = true;
            }
        }
        if primed {
            self.update_attachments(changes);
            self.update_wires(changes)?;
        }
        self.update_rails(changes, effects)?;
        let mut candidates = Vec::new();
        for c in changes.iter() {
            let (old, meta) = self.block(c.pos);
            if super::wire::component(c.id.into()) || super::wire::component(old) {
                for side in (0..6).filter_map(|f| c.pos.adjacent(f)) {
                    candidates.push(side);
                    if matches!(old, 75 | 76 | 93 | 94) || matches!(c.id, 75 | 76 | 93 | 94) {
                        candidates.extend((0..6).filter_map(|f| side.adjacent(f)));
                    }
                }
                if let Some(mount) = if matches!(old, 55 | 70 | 72) || matches!(c.id, 55 | 70 | 72)
                {
                    Some(1)
                } else {
                    mount_face(if c.id == 0 { meta } else { c.meta })
                } && let Some(support) = c.pos.adjacent(mount ^ 1)
                {
                    candidates.extend((0..6).filter_map(|f| support.adjacent(f)));
                }
            } else if door(u16::from(c.id)) && old == 0 && c.meta & 8 == 0 {
                candidates.push(c.pos);
            }
        }
        let mut dispensers = BTreeSet::new();
        for &p in &candidates {
            // A powered dispenser rechecks on notifications from adjacent power components,
            // even when a second lever has left the first supply continuously active.
            match self.planned(changes, p).0 {
                23 => {
                    dispensers.insert(p);
                }
                25 => {
                    let powered = super::wire::receives_signal(&|q| self.planned(changes, q), p);
                    effects.note_power.insert(p, powered);
                }
                _ => {}
            }
        }
        for p in dispensers {
            if super::dispenser::powered(&|q| self.planned(changes, q), p) {
                effects.signal_timers.push((p, 23, 4));
            }
        }
        let mut devices = BTreeSet::new();
        for c in changes.iter() {
            if matches!(c.id, 29 | 33 | 75 | 76 | 93 | 94 | 123 | 124) {
                devices.insert(c.pos);
            }
            for side in (0..6).filter_map(|f| c.pos.adjacent(f)) {
                for p in std::iter::once(side).chain((0..6).filter_map(|f| side.adjacent(f))) {
                    if matches!(self.block(p).0, 29 | 33 | 75 | 76 | 93 | 94 | 123 | 124) {
                        devices.insert(p);
                    }
                }
            }
        }
        for p in devices {
            let read = |q| self.planned(changes, q);
            let (id, meta) = read(p);
            if matches!(id, 29 | 33) {
                if meta & 7 < 6 && super::piston::powered(&read, p, meta & 7) != (meta & 8 != 0) {
                    effects.signal_timers.push((p, id as u8, 1));
                }
                continue;
            }
            if matches!(id, 75 | 76 | 93 | 94) {
                let input = super::wire::device_input(&read, p, id, meta);
                if matches!(id, 76 | 93) == input {
                    let delay = if id < 93 {
                        2
                    } else {
                        2 * (i32::from(meta >> 2) + 1)
                    };
                    effects.signal_timers.push((p, id as u8, delay));
                }
                continue;
            }
            let powered = super::wire::receives_signal(&read, p);
            if id == 123 && powered {
                changes.push(Change::new(p, 124, 0));
            } else if id == 124 {
                effects.lamp_timers.push((p, !powered));
            }
        }
        for p in candidates {
            let (id, meta) = self.planned(changes, p);
            if matches!(id, 96 | 107) {
                let power = super::wire::receives_signal(&|q| self.planned(changes, q), p);
                if (meta & 4 != 0) != power {
                    changes.push(Change::new(p, id as u8, meta ^ 4));
                }
                continue;
            }
            if !door(id) {
                continue;
            }
            let base = if meta & 8 == 0 {
                p
            } else if let Some(b) = p.adjacent(0) {
                b
            } else {
                continue;
            };
            let Some(top) = base.adjacent(1) else {
                continue;
            };
            let read = |p| self.planned(changes, p);
            let power = [base, top]
                .into_iter()
                .any(|q| super::wire::receives_signal(&read, q));
            let (id, m) = self.planned(changes, base);
            if (m & 4 != 0) != power {
                changes.push(Change::new(base, id as u8, m ^ 4));
            }
        }
        Ok(())
    }

    fn hinge(&self, p: BlockPos, id: u8, facing: u8) -> u8 {
        let right = [3, 4, 2, 5][facing as usize];
        let side = |face| {
            let q = p.adjacent(face).unwrap();
            if !self.contains(q) {
                return (false, 0);
            }
            let side = self.block(q).0;
            let top = self.block(q.adjacent(1).unwrap()).0;
            (
                side == u16::from(id) || top == u16::from(id),
                u8::from(supports_door(side)) + u8::from(supports_door(top)),
            )
        };
        let (right_door, r) = side(right);
        let (left_door, l) = side(right ^ 1);
        u8::from((left_door && !right_door) || r > l)
    }

    pub(super) fn change_furnace(
        &mut self,
        p: BlockPos,
        id: u8,
        meta: u8,
        tag: Tags,
    ) -> Result<Updates> {
        self.commit_blocks(
            &[Change::new(p, id, meta)],
            Effects {
                tile: Some((p, tag)),
                ..Default::default()
            },
        )
    }
    pub(super) fn commit_blocks(
        &mut self,
        changes: &[Change],
        mut effects: Effects<'_>,
    ) -> Result<Updates> {
        let mut detached = self.detached_stalks(changes, &mut effects);
        detached.extend(self.loose_vines(changes));
        let collapse = self.portal_collapses(changes)?;
        let combined;
        let changes = if collapse.is_empty() && detached.is_empty() {
            changes
        } else {
            combined = changes
                .iter()
                .copied()
                .chain(collapse)
                .chain(detached)
                .collect::<Vec<_>>();
            &combined
        };
        let mut staged = BTreeMap::new();
        let mut packets = BTreeMap::<Coord, Vec<u8>>::new();
        let mut lighting = BTreeSet::new();
        let mut drops = Vec::new();
        let mut records = Vec::new();
        let mut birth = None;
        if let Some((key, tag)) = effects.new_mob {
            birth = Some((
                key,
                super::mob::Mob::from_tag(&tag).context("new mob from block edit")?,
            ));
            let chunk = staged
                .entry(key)
                .or_insert_with(|| self.columns[&key].clone());
            chunk.level.entities()?.push(fastnbt::Value::Compound(tag));
        }
        if let Some((key, index)) = effects.remove_entity {
            let mut chunk = self.columns[&key].clone();
            chunk.level.entities()?.remove(index);
            staged.insert(key, chunk);
        }
        if let Some((key, index, tag)) = effects.replace_entity {
            staged
                .entry(key)
                .or_insert_with(|| self.columns[&key].clone())
                .level
                .entities()?[index] = fastnbt::Value::Compound(tag);
        }
        if let Some((key, falling)) = effects.falling {
            staged
                .entry(key)
                .or_insert_with(|| self.columns[&key].clone())
                .level
                .entities()?
                .push(falling);
        }
        let mut charges = Vec::new();
        for (p, fuse) in effects.primed {
            let charge = super::tnt::Primed::ignite(self.entity_id(), p, fuse)?;
            let key = p.column();
            staged
                .entry(key)
                .or_insert_with(|| self.columns[&key].clone())
                .level
                .entities()?
                .push(charge.native());
            charges.push(charge);
        }
        let mut orbs = Vec::new();
        for (pos, value) in effects.orbs {
            let key = (
                (pos[0].floor() as i32).div_euclid(16),
                (pos[2].floor() as i32).div_euclid(16),
            );
            let motion = super::ground::experience::release_motion()?;
            let index = staged
                .entry(key)
                .or_insert_with(|| self.columns[&key].clone())
                .level
                .append_orb(pos, value, motion)?;
            orbs.push((index, pos, value, motion));
        }
        for p in effects.fluid_done {
            staged
                .entry(p.column())
                .or_insert_with(|| self.columns[&p.column()].clone())
                .level
                .set_tick(p, None, |id| matches!(id, 8..=11));
        }
        let mut wake = BTreeSet::new();
        let mut removed_foliage = Vec::new();
        for &Change { pos, id, meta } in changes {
            let key = pos.column();
            let next = staged
                .entry(key)
                .or_insert_with(|| self.columns[&key].clone());
            let (old_id, old_meta) = next.level.read(pos);
            if old_id == 18 && id == 18 && old_meta ^ meta == 8 {
                next.level.set(pos, id, meta);
                continue;
            }
            if matches!(old_id, 12 | 13 | 122) && old_id != u16::from(id) {
                next.level
                    .set_tick(pos, None, |i| matches!(i, 12 | 13 | 122));
            }
            if matches!(old_id, 17 | 18) && u16::from(id) != old_id {
                removed_foliage.push((pos, if old_id == 17 { 4 } else { 1 }));
            }
            let same_liquid = super::fluid::family(old_id).is_some()
                && super::fluid::family(old_id) == super::fluid::family(id.into());
            // A thin snow layer admits sky light like air. Water and ice have
            // the same opacity and emission. A winter tick can send a block
            // change without rebuilding and transmitting the neighboring columns.
            let same_winter_light =
                matches!((old_id, id), (0, 78) | (78, 0) | (8 | 9, 79) | (79, 8 | 9));
            if !same_liquid && !same_winter_light && old_id != u16::from(id) {
                lighting.insert(key);
            }
            if (old_id != u16::from(id) && !same_liquid) || old_meta != meta {
                wake.extend((0..6).filter_map(|f| pos.adjacent(f)));
                wake.insert(pos);
            }
            if super::fluid::family(old_id).is_some() && !same_liquid {
                next.level.set_tick(pos, None, |id| matches!(id, 8..=11));
            }
            if matches!(id, 0 | 119)
                && matches!(old_id, 23 | 54 | 61 | 62 | 117)
                && let Some(tag) = next.level.tile(pos)
            {
                let stacks = super::chest::contents(
                    tag,
                    match old_id {
                        23 => 9,
                        54 => 27,
                        117 => 4,
                        _ => 3,
                    },
                )?;
                let location = [
                    f64::from(pos.x) + 0.5,
                    f64::from(pos.y) + 0.25,
                    f64::from(pos.z) + 0.5,
                ];
                for item in stacks.into_iter().flatten() {
                    let index = next.level.append_drop(location, &item, 10, [0.; 3])?;
                    drops.push((key, index, location, item, [0.; 3]));
                }
            }
            if old_id == 25 && id != 25 {
                next.level.remove_tile_entity(pos);
            }
            if id == 25 && old_id != 25 {
                next.level.put_tile(pos, super::note::tile(pos));
            }
            if old_id == 36 && id != 36 {
                next.level.remove_tile_entity(pos);
            }
            if old_id == 84 && (id != 84 || meta == 0) {
                if let Some(disc) = super::jukebox::record(next.level.tile(pos)) {
                    let (location, velocity) = super::jukebox::eject(pos)?;
                    let item = Item::new(disc, 1, 0);
                    let index = next.level.append_drop(location, &item, 10, velocity)?;
                    drops.push((key, index, location, item, velocity));
                    records.push((pos, 0));
                }
                if id != 84 {
                    next.level.remove_tile_entity(pos);
                }
            }
            next.level.set(pos, id, meta);
            if matches!(id, 81 | 83) && old_id == u16::from(id) {
                // Age updates on the original server are silent until the next chunk snapshot.
                continue;
            }
            if id == 84 && old_id != 84 {
                next.level.put_tile(pos, super::jukebox::tile(pos));
            }
            if id == 51 || old_id == 51 {
                next.level
                    .set_tick(pos, (id == 51).then_some((51, 35)), |i| i == 51);
            }
            if matches!(old_id, 28 | 70 | 72 | 77) || matches!(id, 28 | 70 | 72 | 77) {
                next.level
                    .set_switch_tick(pos, switch_active(u16::from(id), meta).then_some((id, 20)));
            }
            if matches!(old_id, 23 | 75 | 76 | 93 | 94 | 124) && u16::from(id) != old_id {
                next.level.set_switch_tick(pos, None);
            }
            if id == 52 && old_id != 52 {
                next.level
                    .put_tile(pos, super::mob::spawner::tile(pos, "Pig"));
            }
            if old_id == 52 && id != 52 {
                next.level.remove_tile_entity(pos);
            }
            if id == 116 && old_id != 116 {
                next.level.new_container(pos, "EnchantTable");
            }
            if id == 117 && old_id != 117 {
                next.level.new_container(pos, "Cauldron");
            }
            if id == 23 && old_id != 23 {
                next.level.new_container(pos, "Trap");
            }
            if id == 54 {
                next.level.new_container(pos, "Chest");
            } else if matches!(id, 61 | 62) && next.level.tile(pos).is_none() {
                next.level.new_container(pos, "Furnace");
            }
            if matches!(id, 63 | 68) {
                next.level.remove_tile_entity(pos);
                next.level.add_sign(pos);
            }
            if id == 119 && old_id != 119 {
                next.level.put_tile(pos, super::portal::tile(pos));
            } else if id == 0 || old_id == 119 && id != 119 {
                next.level.remove_tile_entity(pos);
            }
            if effects.piston_action.is_none() || !matches!(id, 29 | 33 | 36) {
                packets.entry(key).or_default().extend(pos.packet(id, meta));
            }
        }
        self.schedule_falls(&wake, &mut staged);
        self.schedule_flow(wake, &mut staged, &mut packets);
        for (p, schedule) in effects.lamp_timers {
            let key = p.column();
            let col = staged.get(&key).unwrap_or(&self.columns[&key]);
            if col.level.has_switch_tick(p, 124) != schedule {
                staged
                    .entry(key)
                    .or_insert_with(|| self.columns[&key].clone())
                    .level
                    .set_switch_tick(p, schedule.then_some((124, 4)));
            }
        }
        for (p, id, delay) in effects.signal_timers {
            let key = p.column();
            let col = staged.get(&key).unwrap_or(&self.columns[&key]);
            if !col.level.has_switch_tick(p, id) {
                staged
                    .entry(key)
                    .or_insert_with(|| self.columns[&key].clone())
                    .level
                    .set_switch_tick(p, Some((id, delay)));
            }
        }
        for (pos, item) in effects.drops.into_iter().flat_map(|(p, mut item)| {
            let stacks = if matches!(
                item.id,
                39 | 40 | 263 | 264 | 331 | 337 | 340 | 348 | 351 | 360..=362 | 372
            ) {
                let n = item.count;
                item.count = 1;
                n
            } else {
                1
            };
            std::iter::repeat_n((p, item), stacks as usize)
        }) {
            let key = pos.column();
            let location = [
                pos.x as f64 + 0.5,
                f64::from(pos.y) + 0.25,
                pos.z as f64 + 0.5,
            ];
            let index = staged
                .get_mut(&key)
                .unwrap()
                .level
                .append_drop(location, &item, 10, [0.; 3])?;
            drops.push((key, index, location, item, [0.; 3]));
        }
        if let Some((p, tag)) = effects.tile {
            staged.get_mut(&p.column()).unwrap().level.put_tile(p, tag);
        }
        let mut moving = Vec::new();
        for (p, tag) in effects.moving_tiles {
            staged.get_mut(&p.column()).unwrap().level.put_tile(p, tag);
            moving.push(p);
        }
        // Compute each affected column against the complete proposed geometry.
        // Include neighbor-only light changes in the same durable storage transaction.
        let mut refreshed = BTreeSet::new();
        for &key in &lighting {
            let grid = self.light_grid(key, 2, &staged)?;
            for x in key.0 - 1..=key.0 + 1 {
                for z in key.1 - 1..=key.1 + 1 {
                    let k = (x, z);
                    if !refreshed.insert(k) {
                        continue;
                    }
                    if let Some(mut chunk) =
                        staged.get(&k).or_else(|| self.columns.get(&k)).cloned()
                    {
                        let changed = grid.apply(&mut chunk.level);
                        if changed || lighting.contains(&k) {
                            if effects.piston_action.is_none() {
                                packets.entry(k).or_default().extend(chunk.level.packet()?);
                            }
                            staged.insert(k, chunk);
                        }
                    }
                }
            }
        }
        // The original reports these flags on fresh reads without sending
        // leaf updates to clients already tracking this chunk.
        self.mark_leaves(&mut staged, &removed_foliage);
        self.save_transaction(staged.values(), effects.player)?;
        self.columns.extend(staged);
        for c in changes {
            if c.id != 25 {
                self.powered_notes.remove(&c.pos);
            }
            if c.id != 36 {
                self.moving_pistons.remove(&c.pos);
            }
        }
        for (pos, powered) in effects.note_power {
            if self.block(pos).0 == 25 {
                self.note_power(pos, powered);
            }
        }
        self.moving_pistons.extend(moving);
        let animation = effects
            .piston_action
            .map(|(p, a, d)| (p.column(), p.action_packet(a, d)));
        for charge in charges {
            self.primed.insert(charge.id, charge);
        }
        if let Some((key, mob)) = birth {
            self.record_birth(key, mob);
        }
        if let Some((key, index)) = effects.remove_entity {
            self.entity_removed(key, index);
        }
        for (index, pos, value, motion) in orbs {
            self.register_orb(index, pos, value, motion);
        }
        for (key, index, pos, item, velocity) in drops {
            self.register_drop(key, index, pos, item, 10, velocity);
        }
        for change in changes {
            self.pristine.remove(&change.pos.column());
        }
        self.lit.extend(refreshed);
        self.revision += 1;
        Ok(Updates {
            records,
            changes: animation.into_iter().chain(packets).collect(),
            correction: vec![],
            container: None,
            sign: changes
                .iter()
                .find(|c| matches!(c.id, 63 | 68))
                .map(|c| c.pos),
        })
    }
}

pub(super) fn switch_active(id: u16, meta: u8) -> bool {
    matches!(id, 28 | 69 | 77) && meta & 8 != 0 || matches!(id, 70 | 72) && meta & 1 != 0
}

pub(super) fn supports_door(id: u16) -> bool {
    opacity(id) == 15 && !matches!(id, 44 | 53 | 60 | 67 | 85 | 108 | 109 | 114)
}

pub(super) fn snow_support(id: u16) -> bool {
    id == 18 || supports_door(id)
}

pub(super) fn mount_face(meta: u8) -> Option<u8> {
    match meta & 7 {
        1 => Some(5),
        2 => Some(4),
        3 => Some(3),
        4 => Some(2),
        5 | 6 => Some(1),
        _ => None,
    }
}

impl World {
    pub fn bed_head(&mut self, p: BlockPos) -> Result<Option<(BlockPos, u8)>> {
        if !self.load(p.column())? {
            return Ok(None);
        }
        let (id, m) = self.block(p);
        if id != 26 {
            return Ok(None);
        }
        let dir = [3, 4, 2, 5][usize::from(m & 3)];
        let Some(other) = p.adjacent(dir ^ u8::from(m & 8 != 0)) else {
            return Ok(None);
        };
        if !self.load(other.column())? || !matches!(self.block(other),(26,n) if n & !4 == (m^8)&!4)
        {
            return Ok(None);
        }
        Ok(Some((if m & 8 != 0 { p } else { other }, m & 3)))
    }
    pub fn occupy_bed(&mut self, p: BlockPos, occupied: bool) -> Result<Updates> {
        let (id, m) = self.block(p);
        if id != 26 || m & 8 == 0 || (m & 4 != 0) == occupied {
            return Ok(Updates::default());
        }
        self.commit_blocks(&[Change::new(p, 26, m ^ 4)], Effects::default())
    }
    pub fn bed_exit(&mut self, p: BlockPos) -> Result<Option<[f64; 3]>> {
        for x in p.x - 1..=p.x + 1 {
            for z in p.z - 1..=p.z + 1 {
                let q = BlockPos { x, y: p.y, z };
                if self.load(q.column())?
                    && q.adjacent(0)
                        .is_some_and(|v| supports_door(self.block(v).0))
                    && self.block(q).0 == 0
                    && q.adjacent(1).is_some_and(|v| self.block(v).0 == 0)
                {
                    return Ok(Some([x as f64 + 0.5, f64::from(p.y) + 0.1, z as f64 + 0.5]));
                }
            }
        }
        Ok(None)
    }
}
// Bits correspond to the side clicked on the support, not the player's yaw.
pub(super) const VINE_WALLS: [(u8, u8); 4] = [(2, 1), (3, 4), (4, 8), (5, 2)];

pub(super) fn vine_support(id: u16) -> bool {
    id == 18 || supports_door(id)
}

impl World {
    // Work from the highest affected face down. A matching face in the vine
    // above can hold a hanging strand even after the wall is gone.
    fn loose_vines(&self, changes: &[Change]) -> Vec<Change> {
        let mut pending = BTreeSet::new();
        for c in changes {
            let old = self.block(c.pos).0;
            if old != 106 && !vine_support(old) {
                continue;
            }
            for face in [0, 2, 3, 4, 5] {
                if let Some(p) = c.pos.adjacent(face)
                    && self.block(p).0 == 106
                {
                    pending.insert((p.y, p));
                }
            }
        }
        let mut updates = BTreeMap::new();
        while let Some((_, p)) = pending.pop_last() {
            let (106, meta) = self.planned(changes, p) else {
                continue;
            };
            let above = p
                .adjacent(1)
                .map(|q| {
                    updates
                        .get(&q)
                        .copied()
                        .unwrap_or_else(|| self.planned(changes, q))
                })
                .unwrap_or_default();
            let mut keep = meta;
            for (face, mask) in VINE_WALLS {
                if meta & mask != 0
                    && let Some(q) = p.adjacent(face ^ 1)
                    && self.contains(q)
                    && !vine_support(self.planned(changes, q).0)
                    && !(above.0 == 106 && above.1 & mask != 0)
                {
                    keep &= !mask;
                }
            }
            let id = if keep != 0 || vine_support(above.0) {
                106
            } else {
                0
            };
            if (id, keep) != (106, meta) {
                updates.insert(p, (id, keep));
                if let Some(q) = p.adjacent(0)
                    && self.block(q).0 == 106
                {
                    pending.insert((q.y, q));
                }
            }
        }
        updates
            .into_iter()
            .map(|(p, (id, m))| Change::new(p, id as u8, m))
            .collect()
    }
}
