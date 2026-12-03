//! Cold Overworld surfaces accumulate snow in precipitation and freeze from the bank inward.
use crate::world::{
    BlockPos, Coord, MobPlayer, Updates, World,
    interaction::{Change, Effects, supports_door},
    nibble,
    random::{Draw, mix},
};
use anyhow::Result;
use fastnbt::ByteArray;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Default)]
pub(super) struct Winter {
    centers: Vec<Coord>,
    active: Vec<Coord>,
    // Climate from saved columns outside the view, including known absent columns.
    saved: HashMap<Coord, Option<ByteArray>>,
}

impl Winter {
    fn locate(&mut self, players: &[MobPlayer]) {
        let mut centers: Vec<_> = players
            .iter()
            .map(|p| {
                (
                    (p.pos[0].floor() as i32).div_euclid(16),
                    (p.pos[2].floor() as i32).div_euclid(16),
                )
            })
            .collect();
        centers.sort_unstable();
        centers.dedup();
        if self.centers == centers {
            return;
        }
        let mut active = BTreeSet::new();
        for &(cx, cz) in &centers {
            for x in cx - 7..=cx + 7 {
                for z in cz - 7..=cz + 7 {
                    active.insert((x, z));
                }
            }
        }
        self.saved.retain(|c, _| active.contains(c));
        self.centers = centers;
        self.active = active.into_iter().collect();
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Climate {
    level: ClimateLevel,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ClimateLevel {
    biomes: ByteArray,
}

fn cold(biome: i8) -> bool {
    matches!(biome, 5 | 10..=13 | 19)
}

impl World {
    pub(in crate::world) fn forget_saved_climate(&mut self, key: Coord) {
        self.weather.winter.saved.remove(&key);
    }

    fn winter_biome(&mut self, p: BlockPos) -> Result<bool> {
        let key = p.column();
        let index = p.index() % 256;
        if let Some(chunk) = self.columns.get(&key) {
            return Ok(cold(chunk.level.biomes[index]));
        }
        if !self.weather.winter.saved.contains_key(&key) {
            let climate = self
                .saved_column(key)?
                .as_deref()
                .map(fastnbt::from_bytes::<Climate>)
                .transpose()?
                .map(|c| c.level.biomes);
            self.weather.winter.saved.insert(key, climate);
        }
        // New cold terrain starts with its snow and ice already in place. Only
        // read saved or resident columns when the weather samples beyond a player's view.
        Ok(self.weather.winter.saved[&key]
            .as_ref()
            .and_then(|biomes| biomes.get(index))
            .is_some_and(|b| cold(*b)))
    }

    pub(crate) fn winter_ticks(
        &mut self,
        ticks: i32,
        players: &[MobPlayer],
        seed: u64,
    ) -> Result<Updates> {
        self.weather.winter.locate(players);
        let mut result = Updates::default();
        let mut draw = Draw(mix(self.dimension_seed as u64 ^ seed));
        for i in 0..self.weather.winter.active.len() {
            let (cx, cz) = self.weather.winter.active[i];
            let mut pending = BTreeMap::new();
            for _ in 0..ticks {
                if draw.next(16) != 0 {
                    continue;
                }
                let p = BlockPos {
                    x: cx * 16 + draw.next(16),
                    y: 0,
                    z: cz * 16 + draw.next(16),
                };
                if p.x.unsigned_abs() >= 30_000_000
                    || p.z.unsigned_abs() >= 30_000_000
                    || !self.winter_biome(p)?
                {
                    continue;
                }
                if let Some(change) = self.winter_cell(p, &pending)? {
                    pending.insert(change.pos, change);
                }
            }
            if !pending.is_empty() {
                let changes: Vec<_> = pending.into_values().collect();
                let updates = self.commit_blocks(&changes, Effects::default())?;
                result.changes.extend(updates.changes);
            }
        }
        Ok(result)
    }

    fn winter_cell(
        &mut self,
        mut p: BlockPos,
        pending: &BTreeMap<BlockPos, Change>,
    ) -> Result<Option<Change>> {
        let key = p.column();
        if !self.load(key)? {
            return Ok(None);
        }
        self.ensure_light(key)?;
        let col = &self.columns[&key].level;
        let surface = col.rain_surface(p.index() % 256);
        let Ok(ground) = u8::try_from(surface - 1) else {
            return Ok(None);
        };
        p.y = ground;
        let light = |p: BlockPos| {
            col.sections
                .iter()
                .find(|s| s.y == p.section())
                .map_or(0, |s| nibble(&s.block_light, p.index()))
        };
        let (id, meta) = col.read(p);
        if matches!(id, 8 | 9) && meta == 0 && light(p) < 10 && !pending.contains_key(&p) {
            for face in 2..=5 {
                let n = p.adjacent(face).expect("horizontal neighbor");
                if self.load(n.column())?
                    && (pending.get(&n).is_some_and(|c| c.id == 79)
                        || !matches!(self.block(n).0, 8 | 9))
                {
                    return Ok(Some(Change::new(p, 79, 0)));
                }
            }
        } else if self.weather.raining()
            && (id == 18 || supports_door(id))
            && let Some(above) = p.adjacent(1)
            && col.read(above).0 == 0
            && light(above) < 10
        {
            return Ok(Some(Change::new(above, 78, 0)));
        }
        Ok(None)
    }
}
