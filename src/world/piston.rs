//! Protocol-29 piston actions and native moving-piston tile entities.
mod contact;
use super::{
    BlockPos, Column, Tags, Updates, World,
    interaction::{Change, Effects},
    wire,
};
use anyhow::Result;
pub(crate) use contact::PistonContact;
use fastnbt::Value;
use std::collections::BTreeSet;

pub(super) fn facing(p: BlockPos, feet: [f64; 3], yaw: f32) -> u8 {
    if (feet[0] - f64::from(p.x)).abs() < 2. && (feet[2] - f64::from(p.z)).abs() < 2. {
        let eye = feet[1] + 1.62;
        if eye - f64::from(p.y) > 2. {
            return 1;
        }
        if eye < f64::from(p.y) {
            return 0;
        }
    }
    [2, 5, 3, 4][((yaw.rem_euclid(360.) / 90. + 0.5).floor() as usize) % 4]
}
pub(super) fn powered(read: &dyn Fn(BlockPos) -> (u16, u8), p: BlockPos, direction: u8) -> bool {
    (0..6).any(|f| f != direction && wire::side_power(read, p, f, true))
        || p.adjacent(1)
            .is_some_and(|upper| (1..6).any(|f| wire::side_power(read, upper, f, true)))
}
#[derive(Clone, Copy)]
struct Moving {
    pos: BlockPos,
    block: u8,
    meta: u8,
    dir: u8,
    extending: bool,
    progress: f32,
}
impl Moving {
    fn native(self) -> Tags {
        Tags::from([
            ("id".into(), Value::String("Piston".into())),
            ("x".into(), Value::Int(self.pos.x)),
            ("y".into(), Value::Int(i32::from(self.pos.y))),
            ("z".into(), Value::Int(self.pos.z)),
            ("blockId".into(), Value::Int(self.block.into())),
            ("blockData".into(), Value::Int(self.meta.into())),
            ("facing".into(), Value::Int(self.dir.into())),
            ("extending".into(), Value::Byte(i8::from(self.extending))),
            ("progress".into(), Value::Float(self.progress)),
        ])
    }
    fn read(tag: &Tags) -> Option<Self> {
        if !matches!(tag.get("id"),Some(Value::String(name)) if name=="Piston") {
            return None;
        }
        let get = |key: &str| tag.get(key)?.as_i64();
        let pos = BlockPos {
            x: i32::try_from(get("x")?).ok()?,
            y: u8::try_from(get("y")?).ok()?,
            z: i32::try_from(get("z")?).ok()?,
        };
        let block = u8::try_from(get("blockId")?).ok()?;
        let meta = u8::try_from(get("blockData")?).ok()? & 15;
        let dir = u8::try_from(get("facing")?).ok()?;
        let Value::Float(progress) = tag.get("progress")? else {
            return None;
        };
        (dir < 6 && progress.is_finite()).then_some(Self {
            pos,
            block,
            meta,
            dir,
            extending: get("extending")? != 0,
            progress: progress.clamp(0., 1.),
        })
    }
    fn start(
        changes: &mut Vec<Change>,
        effects: &mut Effects<'_>,
        pos: BlockPos,
        block: u8,
        meta: u8,
        dir: u8,
        extending: bool,
    ) {
        let moving = Self {
            pos,
            block,
            meta,
            dir,
            extending,
            progress: 0.,
        };
        changes.push(Change::new(pos, 36, meta));
        effects.moving_tiles.push((pos, moving.native()));
    }
}
fn fragile(id: u16) -> bool {
    matches!(id,6|8..=11|18|26|30..=32|37..=40|50|51|55|59|63..=65|68..=72|75..=78|81|83|92..=94|104..=106|111|115)
}
impl World {
    pub(super) fn index_pistons(&mut self, col: &Column) {
        if let Some(Value::List(tiles)) = col.extra.get("TileEntities") {
            for tag in tiles {
                if let Value::Compound(t) = tag
                    && let Some(m) = Moving::read(t)
                    && m.pos.column() == (col.x, col.z)
                    && col.read(m.pos).0 == 36
                {
                    self.moving_pistons.insert(m.pos);
                }
            }
        }
    }
    fn motion_at(&self, p: BlockPos) -> Option<Moving> {
        Moving::read(self.columns.get(&p.column())?.level.tile(p)?)
    }
    fn movable(&self, p: BlockPos, id: u16, meta: u8) -> bool {
        id <= 255
            && !matches!(
                id,
                7 | 23 | 25 | 34 | 36 | 49 | 52 | 54 | 61 | 62 | 63 | 68 | 84 | 90 | 116..=120
            )
            && !(matches!(id, 29 | 33) && meta & 8 != 0)
            && self
                .columns
                .get(&p.column())
                .is_some_and(|c| c.level.tile(p).is_none())
    }
    fn detach_plate(
        &self,
        support: BlockPos,
        changes: &mut Vec<Change>,
        effects: &mut Effects<'_>,
    ) -> Result<()> {
        if let Some(above) = support.adjacent(1) {
            let (id, meta) = self.planned(changes, above);
            if matches!(id, 70 | 72)
                && let Some(item) = super::mining::detached(id, meta)?
            {
                changes.push(Change::new(above, 0, 0));
                effects.drops.push((above, item));
            }
        }
        Ok(())
    }
    fn extend_piston(&mut self, base: BlockPos, id: u8, dir: u8) -> Result<Option<Updates>> {
        let mut blocks = Vec::new();
        let Some(head) = base.adjacent(dir) else {
            return Ok(None);
        };
        let mut at = head;
        let mut effects = Effects::default();
        let mut changes = Vec::new();
        loop {
            if !self.load(at.column())? {
                return Ok(None);
            }
            let (block, meta) = self.block(at);
            if block == 0 {
                break;
            }
            if fragile(block) {
                if let Some(item) = super::mining::detached(block, meta)? {
                    effects.drops.push((at, item));
                }
                self.remove_block_parts(at, block, meta, &mut changes);
                break;
            }
            if blocks.len() == 12 || !self.movable(at, block, meta) {
                return Ok(None);
            }
            blocks.push((at, block as u8, meta));
            let Some(next) = at.adjacent(dir) else {
                return Ok(None);
            };
            at = next;
        }
        effects.piston_action = Some((base, 0, dir));
        changes.push(Change::new(base, id, dir | 8));
        for (from, block, meta) in blocks.into_iter().rev() {
            self.detach_plate(from, &mut changes, &mut effects)?;
            Moving::start(
                &mut changes,
                &mut effects,
                from.adjacent(dir).unwrap(),
                block,
                meta,
                dir,
                true,
            );
        }
        Moving::start(
            &mut changes,
            &mut effects,
            head,
            34,
            dir | if id == 29 { 8 } else { 0 },
            dir,
            true,
        );
        self.update_power(&mut changes, &mut effects)?;
        Ok(Some(self.commit_blocks(&changes, effects)?))
    }
    fn retract_piston(&mut self, base: BlockPos, id: u8, dir: u8) -> Result<Option<Updates>> {
        let Some(head) = base.adjacent(dir) else {
            return Ok(None);
        };
        let mut effects = Effects::default();
        effects.piston_action = Some((base, 1, dir));
        let mut changes = Vec::new();
        Moving::start(&mut changes, &mut effects, base, id, dir, dir, false);
        let mut pull = None;
        if id == 29
            && let Some(front) = head.adjacent(dir)
            && self.load(front.column())?
        {
            let (block, m) = self.block(front);
            if block == 36
                && let Some(moving) = self.motion_at(front)
                && moving.extending
                && moving.dir == dir
            {
                // A quick reversal leaves the still-extending payload one block ahead.
                changes.push(Change::new(front, moving.block, moving.meta));
            } else if block != 0 && !fragile(block) && self.movable(front, block, m) {
                self.detach_plate(front, &mut changes, &mut effects)?;
                changes.push(Change::new(front, 0, 0));
                pull = Some((block as u8, m));
            }
        }
        if let Some((block, meta)) = pull {
            // The client is moving this payload into the old head. An air update
            // at that position destroys its animation until the final block arrives.
            Moving::start(&mut changes, &mut effects, head, block, meta, dir, false);
        } else {
            changes.push(Change::new(head, 0, 0));
        }
        self.update_power(&mut changes, &mut effects)?;
        Ok(Some(self.commit_blocks(&changes, effects)?))
    }
    pub(crate) fn piston_ticks(&mut self, elapsed: i32) -> Result<Updates> {
        let mut out = Updates::default();
        if elapsed <= 0 {
            return Ok(out);
        }
        let mut ready = Vec::new();
        let mut bases = BTreeSet::new();
        for p in self.moving_pistons.iter().copied().collect::<Vec<_>>() {
            let Some(mut m) = self.motion_at(p) else {
                self.moving_pistons.remove(&p);
                continue;
            };
            if m.progress + (elapsed as f32 - 1.) * 0.5 >= 1. {
                ready.push(Change::new(p, m.block, m.meta));
                if m.block == 34
                    && let Some(base) = p.adjacent(m.dir ^ 1)
                {
                    bases.insert(base);
                }
            } else {
                m.progress = (m.progress + elapsed as f32 * 0.5).min(1.);
                self.columns
                    .get_mut(&p.column())
                    .unwrap()
                    .level
                    .tile_mut(p)
                    .unwrap()
                    .insert("progress".into(), Value::Float(m.progress));
                self.dirty_timers.insert(p.column());
            }
        }
        if !ready.is_empty() {
            for p in bases {
                let (id, meta) = self.block(p);
                if matches!(id, 29 | 33) && meta & 8 != 0 {
                    ready.push(Change::new(p, id as u8, meta));
                }
            }
            let mut effects = Effects::default();
            self.update_power(&mut ready, &mut effects)?;
            out.changes
                .extend(self.commit_blocks(&ready, effects)?.changes);
        }
        for (p, id) in self.due_ticks(elapsed, |id| matches!(id, 29 | 33)) {
            self.columns
                .get_mut(&p.column())
                .unwrap()
                .level
                .set_tick(p, None, |b| matches!(b, 29 | 33));
            self.dirty_timers.insert(p.column());
            let (block, meta) = self.block(p);
            let dir = meta & 7;
            if block != u16::from(id) || dir > 5 {
                continue;
            }
            let signal = powered(&|q| self.block(q), p, dir);
            let changes = match (signal, meta & 8 != 0) {
                (true, false) => self.extend_piston(p, id, dir)?,
                (false, true) => self.retract_piston(p, id, dir)?,
                _ => None,
            };
            if let Some(changes) = changes {
                out.changes.extend(changes.changes);
            }
        }
        Ok(out)
    }
}
