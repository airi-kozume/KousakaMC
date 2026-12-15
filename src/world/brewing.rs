//! Original saves call the brewing stand tile entity "Cauldron".
use super::{
    BlockPos, Tags, World,
    chest::{contents, write_contents},
};
use crate::inventory::{Item, PlayerState, brewing::mix};
use anyhow::Result;
use fastnbt::Value;

fn possible(slots: &[Option<Item>]) -> bool {
    slots[3].as_ref().is_some_and(|ingredient| {
        slots[..3]
            .iter()
            .flatten()
            .any(|s| s.id == 373 && mix(s.damage, ingredient.id).is_some())
    })
}
pub(super) fn bottle_mask(slots: &[Option<Item>]) -> u8 {
    slots[..3]
        .iter()
        .enumerate()
        .fold(0, |mask, (i, s)| mask | (u8::from(s.is_some()) << i))
}
fn remaining(tag: &Tags) -> i16 {
    tag.get("BrewTime")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .clamp(0, 400) as i16
}
pub(super) fn changed(tag: &mut Tags, old: &[Option<Item>], new: &[Option<Item>]) {
    let ticks = if !possible(new) {
        0
    } else if old[3].as_ref().map(|s| s.id) != new[3].as_ref().map(|s| s.id) || remaining(tag) == 0
    {
        400
    } else {
        return;
    };
    tag.insert("BrewTime".into(), Value::Short(ticks));
}
impl super::Column {
    pub(super) fn restart_brewing(&mut self) {
        let Some(Value::List(tiles)) = self.extra.get_mut("TileEntities") else {
            return;
        };
        for tile in tiles {
            // A saved final tick still completes on the first update.
            // Reset only active batches. The ordinary tick validates the
            // recipe and starts a fresh cycle without spending a reagent.
            if let Value::Compound(tag) = tile
                && matches!(tag.get("id"), Some(Value::String(id)) if id == "Cauldron")
                && matches!(tag.get("BrewTime"), Some(Value::Short(2..=400)))
            {
                tag.insert("BrewTime".into(), Value::Short(0));
            }
        }
    }
}

impl World {
    pub(crate) fn enable_brewing_restarts(&mut self) {
        self.restart_brewing_on_load = true;
        // Spawn is loaded before the game receives its configuration.
        for chunk in self.columns.values_mut() {
            chunk.level.restart_brewing();
        }
    }

    pub(crate) fn brew_time(&self, p: BlockPos) -> i16 {
        self.columns
            .get(&p.column())
            .and_then(|c| c.level.tile(p))
            .map_or(0, remaining)
    }
    pub(crate) fn brew(&mut self, p: BlockPos, ticks: u32) -> Result<bool> {
        let key = p.column();
        if self.block(p).0 != 117 {
            return Ok(false);
        }
        let Some(tile) = self.columns[&key].level.tile(p) else {
            return Ok(false);
        };
        let mut slots = contents(tile, 4)?;
        let before = remaining(tile);
        let mut left = before;
        let mut completed = false;
        if !possible(&slots) {
            left = 0;
        } else if left == 0 {
            left = 400;
        } else {
            left = left.saturating_sub(ticks.min(400) as i16).max(0);
            if left == 0 {
                let reagent = slots[3].as_ref().unwrap().id;
                for bottle in slots[..3].iter_mut().flatten().filter(|s| s.id == 373) {
                    if let Some(next) = mix(bottle.damage, reagent) {
                        bottle.damage = next;
                    }
                }
                let ingredient = slots[3].as_mut().unwrap();
                ingredient.count -= 1;
                if ingredient.count == 0 {
                    slots[3] = None;
                }
                completed = true;
            }
        }
        if left == before && !completed {
            return Ok(false);
        }
        let mut tag = tile.clone();
        tag.insert("BrewTime".into(), Value::Short(left));
        if completed {
            write_contents(&mut tag, &slots)?;
        }
        let mut chunk = self.columns[&key].clone();
        chunk.level.put_tile(p, tag);
        if completed {
            self.save_batch([&chunk])?;
        } else {
            self.dirty_timers.insert(key);
        }
        self.columns.insert(key, chunk);
        Ok(true)
    }

    pub(crate) fn fill_bottle(
        &mut self,
        pose: &crate::play::Pose,
        name: &str,
        inv: &mut PlayerState,
        slot: usize,
    ) -> Result<super::Updates> {
        let Some((p, _)) = self.item_ray(pose, true)? else {
            return Ok(Default::default());
        };
        if !matches!(self.block(p).0, 8 | 9) {
            return Ok(Default::default());
        }
        let mut state = inv.clone();
        let empty = state.slots[slot].as_mut().unwrap();
        let bottle = Item::new(373, 1, 0);
        let mut effects = super::interaction::Effects::default();
        if empty.count == 1 {
            state.slots[slot] = Some(bottle);
        } else {
            if !self.creative {
                empty.count -= 1;
            }
            if state.collect(&bottle) == 0 {
                let [x, y, z] = pose.pos;
                effects.drops.push((
                    BlockPos {
                        x: x.floor() as i32,
                        y: y.clamp(0., 255.) as u8,
                        z: z.floor() as i32,
                    },
                    bottle,
                ));
            }
        }
        effects.player = Some((name, Self::player_bytes(pose, &state)?));
        let mut out = self.commit_blocks(&[], effects)?;
        *inv = state;
        out.correction
            .extend(crate::inventory::window_items(0, &inv.slots));
        Ok(out)
    }
}

#[cfg(test)]
impl World {
    pub(crate) fn fixture_brewing(path: &std::path::Path, p: BlockPos, ticks: i16) -> Result<()> {
        let mut world = World::open(path)?;
        world.fixture_blocks(&[(p, 117, 7)])?;
        let mut chunk = world.columns[&p.column()].clone();
        let tag = chunk.level.tile_mut(p).unwrap();
        let mut slots = vec![Some(Item::new(373, 1, 0)); 3];
        slots.push(Some(Item::new(372, 2, 0)));
        write_contents(tag, &slots)?;
        tag.insert("BrewTime".into(), Value::Short(ticks));
        world.save_batch([&chunk])?;
        Ok(())
    }
}

#[test]
fn native_brewing_countdown_fixtures() -> Result<()> {
    // Existing Rust saves and original saves have identical tile fields.
    // Keep our countdown behavior explicit and allow comparison on the original.
    let dir = tempfile::tempdir()?;
    let root = if let Some(path) = std::env::var_os("KOUSAKA_EXPORT_BREW_TIMERS") {
        std::fs::create_dir(&path)?;
        std::path::PathBuf::from(path)
    } else {
        dir.path().to_owned()
    };
    let p = BlockPos { x: 9, y: 4, z: 7 };
    for ticks in [1, 2, 3, 80, 400] {
        let path = root.join(ticks.to_string());
        World::fixture_brewing(&path, p, ticks)?;
        // Avoid ticking the saved comparison fixture itself.
        let mut world = World::open(&path)?;
        world.load(p.column())?;
        assert_eq!(world.brew_time(p), ticks);
    }
    Ok(())
}

#[test]
fn brewing_restart_applies_once_when_a_distant_column_loads() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let p = BlockPos { x: 104, y: 4, z: 7 };
    World::fixture_brewing(dir.path(), p, 80)?;
    let mut world = World::open(dir.path())?;
    assert!(!world.columns.contains_key(&p.column()));
    world.enable_brewing_restarts();
    world.load(p.column())?;
    assert_eq!(world.brew_time(p), 0);
    assert!(world.brew(p, 10)?);
    assert!(world.brew(p, 10)?);
    world.load(p.column())?;
    assert_eq!(world.brew_time(p), 390);
    Ok(())
}
