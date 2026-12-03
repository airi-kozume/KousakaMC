//! Native EnderCrystal records and their fixed-position object spawns.
use super::interaction::{Change, Effects};
use super::{BlockPos, Column, Coord, Dimension, MobEvents, MobPlayer, Tags, Updates, View, World};
use anyhow::Result;
use fastnbt::Value;

#[derive(Clone, Copy)]
pub(crate) struct Crystal {
    pub id: i32,
    pub pos: [f64; 3],
}
impl Crystal {
    fn cell(self) -> BlockPos {
        BlockPos {
            x: self.pos[0].floor() as i32,
            y: self.pos[1].floor() as u8,
            z: self.pos[2].floor() as i32,
        }
    }
    pub fn packet(self) -> Vec<u8> {
        let mut data = vec![0x17];
        data.extend(self.id.to_be_bytes());
        data.push(51);
        for n in self.pos {
            data.extend(((n * 32.).floor() as i32).to_be_bytes());
        }
        data.extend(0i32.to_be_bytes());
        data
    }
}
pub(super) fn native(p: BlockPos) -> Value {
    let pos = [f64::from(p.x) + 0.5, f64::from(p.y), f64::from(p.z) + 0.5];
    Value::Compound(Tags::from([
        ("id".into(), Value::String("EnderCrystal".into())),
        ("Pos".into(), Value::List(pos.map(Value::Double).to_vec())),
        ("Motion".into(), Value::List(vec![Value::Double(0.); 3])),
        ("Rotation".into(), Value::List(vec![Value::Float(0.); 2])),
        ("Air".into(), Value::Short(300)),
        ("Fire".into(), Value::Short(0)),
        ("OnGround".into(), Value::Byte(0)),
        ("FallDistance".into(), Value::Float(0.)),
    ]))
}
impl World {
    pub(super) fn index_crystals(&mut self, key: Coord, col: &mut Column) {
        let Some(Value::List(list)) = col.extra.get_mut("Entities") else {
            return;
        };
        for v in list {
            if let Value::Compound(t) = v
                && matches!(t.get("id"),Some(Value::String(s)) if s=="EnderCrystal")
                && let Some(pos) = super::eye::read_vector(t, "Pos")
                && (0.0..256.).contains(&pos[1])
            {
                let c = Crystal {
                    id: self.entity_id(),
                    pos,
                };
                if c.cell().column() == key {
                    t.insert("KousakaRuntimeId".into(), Value::Int(c.id));
                    self.crystals.insert(c.id, c);
                }
            }
        }
    }
    pub(super) fn forget_crystals(&mut self, key: Coord) {
        self.crystals.retain(|_, c| c.cell().column() != key);
    }
    pub(crate) fn visible_crystals<'a>(
        &'a self,
        view: &'a View,
    ) -> impl Iterator<Item = Crystal> + 'a {
        self.crystals
            .values()
            .filter(|c| view.contains_key(&c.cell().column()))
            .copied()
    }
    pub(crate) fn crystal_fire(&mut self) -> Result<Updates> {
        if self.dimension != Dimension::End {
            return Ok(Updates::default());
        }
        let changes: Vec<_> = self
            .crystals
            .values()
            .map(|c| c.cell())
            .filter(|&p| {
                self.block(p).0 == 0
                    && self.subscriptions.values().any(|&((cx, cz), r)| {
                        let (x, z) = p.column();
                        (x - cx).abs() <= r && (z - cz).abs() <= r
                    })
            })
            .map(|p| Change::new(p, 51, 0))
            .collect();
        if changes.is_empty() {
            return Ok(Updates::default());
        }
        self.commit_blocks(&changes, Effects::default())
    }
    pub(crate) fn strike_crystal(
        &mut self,
        id: i32,
        from: [f64; 3],
        players: &[MobPlayer],
    ) -> Result<Option<MobEvents>> {
        let Some(c) = self.crystals.get(&id).copied() else {
            return Ok(None);
        };
        if c.pos
            .iter()
            .zip(from)
            .map(|(a, b)| (a - b).powi(2))
            .sum::<f64>()
            >= 36.
        {
            return Ok(None);
        }
        let mut events = MobEvents::default();
        self.detonate_crystal(id, players, &mut events)?;
        Ok(Some(events))
    }
    pub(crate) fn detonate_crystal(
        &mut self,
        id: i32,
        players: &[MobPlayer],
        events: &mut MobEvents,
    ) -> Result<()> {
        let Some(c) = self.crystals.get(&id).copied() else {
            return Ok(());
        };
        let key = c.cell().column();
        let Some(Value::List(list)) = self.columns[&key].level.extra.get("Entities") else {
            return Ok(());
        };
        let Some(index) = list.iter().position(
            |v| matches!(v, Value::Compound(t) if t.get("KousakaRuntimeId")==Some(&Value::Int(id))),
        ) else {
            return Ok(());
        };
        self.explode(c.pos, 6., Some((key, index, id)), players, events)?;
        Ok(())
    }
}
