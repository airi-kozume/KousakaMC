//! Hanging entities. Only protocol identifiers are stored. The client supplies the artwork.
use super::{BlockPos, Column, Coord, Interaction, Tags, View, World, object, random, sign};
use crate::{
    inventory::{Item, PlayerState},
    play::Pose,
    protocol::put_string,
};
use anyhow::{Context, Result};
use fastnbt::Value;

const GROUPS: &[(i32, i32, &[&str])] = &[
    (
        1,
        1,
        &[
            "Kebab",
            "Aztec",
            "Alban",
            "Aztec2",
            "Bomb",
            "Plant",
            "Wasteland",
        ],
    ),
    (2, 1, &["Pool", "Courbet", "Sea", "Sunset", "Creebet"]),
    (1, 2, &["Wanderer", "Graham"]),
    (2, 2, &["Match", "Bust", "Stage", "Void", "SkullAndRoses"]),
    (4, 2, &["Fighters"]),
    (4, 3, &["Skeleton", "DonkeyKong"]),
    (4, 4, &["Pointer", "Pigscene", "BurningSkull"]),
];
#[derive(Clone, Copy)]
pub(crate) struct Painting {
    pub id: i32,
    anchor: BlockPos,
    dir: usize,
    title: &'static str,
    width: i32,
    height: i32,
    ticks: u32,
}
impl Painting {
    fn wall(self) -> impl Iterator<Item = BlockPos> {
        let [dx, dz] = [[-1, 0], [0, 1], [1, 0], [0, -1]][self.dir];
        (0..self.height).flat_map(move |j| {
            let y = i32::from(self.anchor.y) + j - (self.height - 1) / 2;
            (0..self.width).filter_map(move |i| {
                let along = i - (self.width - 1) / 2;
                Some(BlockPos {
                    x: self.anchor.x.checked_add(dx * along)?,
                    y: y.try_into().ok()?,
                    z: self.anchor.z.checked_add(dz * along)?,
                })
            })
        })
    }
    fn face(self) -> u8 {
        [2, 4, 3, 5][self.dir]
    }
    pub(super) fn center(self) -> [f64; 3] {
        let [dx, dz] = [[-1., 0.], [0., 1.], [1., 0.], [0., -1.]][self.dir];
        let shift = if self.width == 1 { 0. } else { 0.5 };
        [
            f64::from(self.anchor.x) + 0.5 + dx * shift - dz * 0.5625,
            f64::from(self.anchor.y) + if self.height % 2 == 0 { 1. } else { 0.5 },
            f64::from(self.anchor.z) + 0.5 + dz * shift + dx * 0.5625,
        ]
    }
    pub fn packet(self) -> Vec<u8> {
        let mut out = vec![0x19];
        out.extend(self.id.to_be_bytes());
        put_string(&mut out, self.title);
        for n in [
            self.anchor.x,
            i32::from(self.anchor.y),
            self.anchor.z,
            self.dir as i32,
        ] {
            out.extend(n.to_be_bytes());
        }
        out
    }
    fn native(self) -> Value {
        Value::Compound(Tags::from([
            ("id".into(), Value::String("Painting".into())),
            ("Dir".into(), Value::Byte(self.dir as i8)),
            ("Motive".into(), Value::String(self.title.into())),
            ("TileX".into(), Value::Int(self.anchor.x)),
            ("TileY".into(), Value::Int(self.anchor.y.into())),
            ("TileZ".into(), Value::Int(self.anchor.z)),
            (
                "Pos".into(),
                Value::List(self.center().map(Value::Double).to_vec()),
            ),
            ("Motion".into(), Value::List(vec![Value::Double(0.); 3])),
            (
                "Rotation".into(),
                Value::List(vec![Value::Float(self.dir as f32 * 90.), Value::Float(0.)]),
            ),
            ("Air".into(), Value::Short(300)),
            ("Fire".into(), Value::Short(0)),
            ("FallDistance".into(), Value::Float(0.)),
            ("OnGround".into(), Value::Byte(0)),
            ("KousakaRuntimeId".into(), Value::Int(self.id)),
        ]))
    }
    fn read(t: &Tags) -> Option<Self> {
        if !matches!(t.get("id"),Some(Value::String(n)) if n=="Painting") {
            return None;
        }
        let num = |k: &str| t.get(k)?.as_i64();
        let anchor = BlockPos {
            x: num("TileX")?.try_into().ok()?,
            y: num("TileY")?.try_into().ok()?,
            z: num("TileZ")?.try_into().ok()?,
        };
        let dir = usize::try_from(num("Dir")?).ok().filter(|d| *d < 4)?;
        let Value::String(name) = t.get("Motive")? else {
            return None;
        };
        GROUPS.iter().find_map(|&(width, height, names)| {
            let &title = names.iter().find(|&&n| n == name)?;
            Some(Self {
                id: 0,
                anchor,
                dir,
                title,
                width,
                height,
                ticks: 0,
            })
        })
    }
    fn supported(self, w: &World) -> Option<bool> {
        if self.wall().count() != (self.width * self.height) as usize {
            return Some(false);
        }
        for p in self.wall() {
            let front = p.adjacent(self.face())?;
            if !w.contains(p) || !w.contains(front) {
                return None;
            }
            if !sign::support(w.block(p).0) || w.any_collision_box(front, |_, _| true) {
                return Some(false);
            }
        }
        Some(true)
    }
}
impl World {
    pub(super) fn index_paintings(&mut self, key: Coord, col: &mut Column) {
        let Some(Value::List(rows)) = col.extra.get_mut("Entities") else {
            return;
        };
        for row in rows {
            if let Value::Compound(t) = row
                && let Some(mut art) = Painting::read(t)
                && object::column(art.center()) == key
            {
                art.id = self.entity_id();
                t.insert("KousakaRuntimeId".into(), Value::Int(art.id));
                self.paintings.insert(art.id, art);
            }
        }
    }
    pub(crate) fn visible_paintings<'a>(
        &'a self,
        view: &'a View,
    ) -> impl Iterator<Item = Painting> + 'a {
        self.paintings
            .values()
            .filter(|a| view.contains_key(&object::column(a.center())))
            .copied()
    }
    pub(crate) fn place_painting(
        &mut self,
        action: &Interaction,
        pose: &Pose,
        name: &str,
        state: &mut PlayerState,
        slot: usize,
    ) -> Result<bool> {
        if !action.in_reach || state.slots[slot].as_ref().is_none_or(|s| s.id != 321) {
            return Ok(false);
        }
        let Some(dir) = [2, 4, 3, 5].iter().position(|&f| Some(f) == action.face) else {
            return Ok(false);
        };
        let anchor = action.target;
        let mut choices = Vec::new();
        for &(width, height, names) in GROUPS {
            let candidate = Painting {
                id: 0,
                anchor,
                dir,
                width,
                height,
                title: names[0],
                ticks: 0,
            };
            if candidate.supported(self) == Some(true)
                && !self
                    .paintings
                    .values()
                    .any(|a| a.dir == dir && a.wall().any(|p| candidate.wall().any(|q| q == p)))
            {
                choices.extend(names.iter().map(|title| Painting { title, ..candidate }));
            }
        }
        if choices.is_empty() {
            return Ok(true);
        }
        let mut art = choices[random::Draw(random::seed()?).next(choices.len() as i32) as usize];
        art.id = self.entity_id();
        let key = object::column(art.center());
        let mut chunk = self.columns[&key].clone();
        chunk.level.entities()?.push(art.native());
        let mut next = state.clone();
        let player = if self.creative {
            None
        } else {
            let item = next.slots[slot].as_mut().unwrap();
            item.count -= 1;
            if item.count == 0 {
                next.slots[slot] = None;
            }
            Some((name, Self::player_bytes(pose, &next)?))
        };
        self.save_transaction([&chunk], player)?;
        self.columns.insert(key, chunk);
        self.paintings.insert(art.id, art);
        *state = next;
        Ok(true)
    }
    pub(crate) fn tick_paintings(&mut self, ticks: u32) -> Result<()> {
        let mut check = vec![];
        for art in self.paintings.values_mut() {
            art.ticks = art.ticks.saturating_add(ticks);
            if art.ticks >= 100 {
                art.ticks %= 100;
                check.push(*art);
            }
        }
        for art in check {
            if art.supported(self) == Some(false) {
                self.remove_painting(art)?;
            }
        }
        Ok(())
    }
    pub(crate) fn hit_painting(&mut self, id: i32, feet: [f64; 3]) -> Result<bool> {
        let Some(&art) = self.paintings.get(&id) else {
            return Ok(false);
        };
        let [x, y, z] = art.center();
        if (feet[0] - x).hypot(feet[1] + 1. - y).hypot(feet[2] - z) <= 5. {
            self.remove_painting(art)?;
        }
        Ok(true)
    }
    fn remove_painting(&mut self, art: Painting) -> Result<()> {
        let pos = art.center();
        let key = object::column(pos);
        let mut chunk = self.columns[&key].clone();
        let index = object::record(&chunk.level, art.id).context("missing painting")?;
        chunk.level.entities()?.remove(index);
        let item = Item::new(321, 1, 0);
        let motion = random::Draw(random::seed()?).item_toss();
        let i = chunk.level.append_drop(pos, &item, 10, motion)?;
        self.save_batch([&chunk])?;
        self.entity_removed(key, index);
        self.columns.insert(key, chunk);
        self.paintings.remove(&art.id);
        self.register_drop(key, i, pos, item, 10, motion);
        Ok(())
    }
}
