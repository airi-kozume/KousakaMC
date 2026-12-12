//! Isolated wall springs, already flowing when the column reaches a player.
use super::{BlockPos, Column, Draw, Features, Terrain, structures::Village};
use crate::world::fluid::FlowSpace;
use std::collections::BTreeMap;

struct Spring<'a> {
    column: &'a Column,
    stream: BTreeMap<BlockPos, u8>,
    id: u8,
}

impl FlowSpace for Spring<'_> {
    fn contains(&self, p: BlockPos) -> bool {
        p.column() == (self.column.x, self.column.z)
    }
    fn block(&self, p: BlockPos) -> (u16, u8) {
        if !self.contains(p) {
            return (1, 0);
        }
        self.stream
            .get(&p)
            .map_or_else(|| self.column.read(p), |&m| (u16::from(self.id), m))
    }
    fn nether(&self) -> bool {
        false
    }
}

impl Spring<'_> {
    fn settle(mut self, source: BlockPos) -> Option<BTreeMap<BlockPos, u8>> {
        let mut todo = vec![source];
        let mut plan = BTreeMap::new();
        while !todo.is_empty() {
            for p in todo.drain(..) {
                self.plan_flow(p, self.id - 1, self.stream[&p], &mut plan);
            }
            for (&p, &(id, m)) in &plan {
                if self.stream.get(&p) == Some(&m) && id == self.id {
                    continue;
                }
                // Skip outlets that depend on unseen cells, touch other
                // fluids, displace plants or cut into structures.
                if self.stream.contains_key(&p)
                    || id != self.id - 1
                    || self.column.read(p).0 != 0
                    || (0..6).filter_map(|f| p.adjacent(f)).any(|q| {
                        !self.contains(q)
                            || !matches!(self.column.read(q).0, 0..=3 | 12..=16 | 21 | 24 | 56 | 73)
                    })
                {
                    return None;
                }
                self.stream.insert(p, m);
                todo.push(p);
            }
            plan.clear();
        }
        // Branches meeting at a ledge can redirect each other. Keep only
        // streams unchanged by a final simultaneous live flow calculation.
        for (&p, &m) in &self.stream {
            self.plan_flow(p, self.id - 1, m, &mut plan);
        }
        if plan.len() != self.stream.len()
            || plan
                .iter()
                .any(|(p, &(id, m))| id != self.id || self.stream.get(p) != Some(&m))
        {
            return None;
        }
        (self.stream.len() > 1).then_some(self.stream)
    }
}

impl Terrain {
    pub(super) fn springs(self, c: &mut Column, villages: &[Village], features: Features) {
        let key = (c.x, c.z);
        let (ox, oz) = (16 * c.x, 16 * c.z);
        if !features.spring_at(key, ox + 8, oz + 8)
            || villages.iter().any(|v| v.distance(ox + 8, oz + 8) <= 40)
        {
            return;
        }
        let mut r = Draw(self.hash(c.x, c.z, 0x535052494e47));
        for _ in 0..220 {
            let id = if r.next(9) == 0 { 11 } else { 9 };
            let max_y = if id == 11 { 38 } else { 72 };
            let y = 11 + r.next(max_y);
            let source = BlockPos {
                x: ox + 1 + r.next(14),
                y: y as u8,
                z: oz + 1 + r.next(14),
            };
            if c.read(source).0 != 1
                || (0..2).any(|face| c.read(source.adjacent(face).unwrap()).0 != 1)
            {
                continue;
            }
            let mut sides = [0; 4];
            for (i, block) in sides.iter_mut().enumerate() {
                *block = c.read(source.adjacent(i as u8 + 2).unwrap()).0;
            }
            sides.sort_unstable();
            if sides != [0, 1, 1, 1] {
                continue;
            }
            let trial = Spring {
                column: c,
                stream: BTreeMap::from([(source, 0)]),
                id,
            };
            if let Some(stream) = trial.settle(source) {
                for (p, m) in stream {
                    c.set(p, id, m);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        config::{Generator, Mode},
        world::{Chunk, World},
    };
    #[test]
    fn springs_stay_settled_during_lighting_and_obey_older_borders() -> anyhow::Result<()> {
        // Keep both halves outside the spawn cell. The initial spawn
        // column always records the current generation policy.
        const SOURCE: BlockPos = BlockPos {
            x: 180,
            y: 35,
            z: 120,
        };
        const CROSS: BlockPos = BlockPos {
            x: 180,
            y: 33,
            z: 128,
        };
        let t = Terrain { seed: 12613 };
        for (first, second) in [(SOURCE, CROSS), (CROSS, SOURCE)] {
            for revision in [0, 1] {
                let dir = tempfile::tempdir()?;
                let original;
                {
                    let w = World::open_generated(
                        dir.path(),
                        Some(Mode::Survival),
                        Generator::Overworld,
                        Some(t.seed),
                    )?;
                    let mut level = t.generate(
                        first.column(),
                        true,
                        Features {
                            springs: revision,
                            ..Features::CURRENT
                        },
                    )?;
                    if revision == 0 {
                        level.extra.remove("KousakaSprings");
                    }
                    w.save_batch([&Chunk {
                        level,
                        extra: Default::default(),
                    }])?;
                    original = w.saved_column(first.column())?.unwrap();
                }
                for _ in 0..2 {
                    let mut w = World::open(dir.path())?;
                    w.ensure_light(second.column())?;
                    w.ensure_light(first.column())?;
                    let count = w.columns.len();
                    w.fluid_ticks(300)?;
                    assert_eq!(count, w.columns.len());
                    assert!(
                        w.columns
                            .values()
                            .all(|c| !c.level.extra.contains_key("TileTicks"))
                    );
                    assert_eq!(
                        w.block(SOURCE),
                        if revision == 0 { (1, 0) } else { (11, 0) }
                    );
                    assert_eq!(
                        w.columns[&CROSS.column()].level.block_light(CROSS),
                        if revision == 0 { 0 } else { 13 }
                    );
                    w.save_batch([&w.columns[&second.column()]])?;
                    assert_eq!(w.saved_column(first.column())?.as_ref(), Some(&original));
                }
            }
        }
        Ok(())
    }

    #[test]
    fn spring_stream_pauses_at_an_unloaded_edge_and_restarts_after_save() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        const CROSS: BlockPos = BlockPos {
            x: 0,
            y: 15,
            z: 100,
        };
        let p = BlockPos {
            x: -1,
            y: 15,
            z: 100,
        };
        {
            let mut w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(12613),
            )?;
            w.load(p.column())?;
            // Model a player pouring a bucket at the edge of the same cave.
            let c = &mut w.columns.get_mut(&p.column()).unwrap().level;
            c.set(p, 10, 0);
            c.set_tick(p, Some((10, 30)), |_| true);
            w.save_batch([&w.columns[&p.column()]])?;
        }
        let mut w = World::open(dir.path())?;
        w.load(p.column())?;
        assert!(!w.contains(CROSS));
        w.fluid_ticks(60)?;
        assert!(w.columns[&p.column()].level.has_switch_tick(p, 10));
        assert_eq!(w.block(p), (10, 0));
        w.load(CROSS.column())?;
        w.fluid_ticks(1)?;
        assert_eq!(w.block(p).1, 0);
        assert!(matches!(w.block(p).0, 10 | 11));
        let below = p.adjacent(0).unwrap();
        assert!(w.block(below) == (10, 8) || w.block(CROSS) == (10, 2));
        Ok(())
    }

    #[test]
    fn village_foundations_exclude_springs() -> anyhow::Result<()> {
        let terrain = Terrain { seed: 12613 };
        let key = (4, 2);
        let before = terrain.generate(
            key,
            true,
            Features {
                springs: 0,
                ..Features::CURRENT
            },
        )?;
        let now = terrain.column(key)?;
        assert!(!terrain.villages(key).is_empty());
        assert_eq!(before.sections.len(), now.sections.len());
        for (a, b) in before.sections.iter().zip(now.sections.iter()) {
            assert_eq!(a.blocks, b.blocks);
            assert_eq!(a.data, b.data);
        }
        Ok(())
    }
}
