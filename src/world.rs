//! A single playable Anvil column around the level spawn.
use anyhow::{Context, Result, ensure};
use fastanvil::Region;
use fastnbt::{ByteArray, IntArray, Value};
use flate2::{
    Compression,
    read::GzDecoder,
    write::{GzEncoder, ZlibEncoder},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs::{self, File},
    io::{Read, Seek, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

type Tags = HashMap<String, Value>;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Section {
    y: i8,
    blocks: ByteArray,
    data: ByteArray,
    block_light: ByteArray,
    sky_light: ByteArray,
    #[serde(skip_serializing_if = "Option::is_none")]
    add: Option<ByteArray>,
    #[serde(flatten)]
    extra: Tags,
}
fn array(len: usize, b: i8) -> ByteArray {
    ByteArray::new(vec![b; len])
}
impl Section {
    fn empty(y: i8) -> Self {
        Self {
            y,
            blocks: array(4096, 0),
            data: array(2048, 0),
            block_light: array(2048, 0),
            sky_light: array(2048, -1),
            add: None,
            extra: Tags::new(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Column {
    #[serde(rename = "xPos")]
    x: i32,
    #[serde(rename = "zPos")]
    z: i32,
    sections: Vec<Section>,
    biomes: ByteArray,
    height_map: IntArray,
    #[serde(flatten)]
    extra: Tags,
}
#[derive(Clone, Serialize, Deserialize)]
struct Chunk {
    #[serde(rename = "Level")]
    level: Column,
    #[serde(flatten)]
    extra: Tags,
}

impl Column {
    fn flat() -> Self {
        let mut section = Section::empty(0);
        section.blocks[..256].fill(7);
        section.blocks[256..768].fill(3);
        section.blocks[768..1024].fill(2);
        section.sky_light[..512].fill(0);
        Self {
            x: 0,
            z: 0,
            sections: vec![section],
            biomes: array(256, 1),
            height_map: IntArray::new(vec![4; 256]),
            extra: Tags::from([
                ("LastUpdate".into(), Value::Long(0)),
                ("TerrainPopulated".into(), Value::Byte(1)),
                ("Entities".into(), Value::List(vec![])),
                ("TileEntities".into(), Value::List(vec![])),
            ]),
        }
    }

    fn validate(&mut self) -> Result<()> {
        self.sections.sort_by_key(|s| s.y);
        ensure!(
            self.sections.len() <= 16 && self.sections.windows(2).all(|s| s[0].y != s[1].y),
            "duplicate sections"
        );
        ensure!(
            self.height_map.len() == 256 && self.biomes.len() == 256,
            "invalid column arrays"
        );
        for s in &self.sections {
            ensure!(
                (0..16).contains(&s.y)
                    && s.blocks.len() == 4096
                    && s.data.len() == 2048
                    && s.block_light.len() == 2048
                    && s.sky_light.len() == 2048
                    && s.add.as_ref().is_none_or(|a| a.len() == 2048),
                "invalid section"
            );
        }
        Ok(())
    }

    fn packet(&self) -> Result<Vec<u8>> {
        let mut data = Vec::new();
        let mut primary = 0u16;
        let mut add = 0u16;
        for s in &self.sections {
            primary |= 1 << s.y;
            if s.add.is_some() {
                add |= 1 << s.y;
            }
        }
        for kind in 0..5 {
            for s in &self.sections {
                let array = match kind {
                    0 => &s.blocks,
                    1 => &s.data,
                    2 => &s.block_light,
                    3 => &s.sky_light,
                    _ => match &s.add {
                        Some(a) => a,
                        None => continue,
                    },
                };
                data.extend(array.iter().map(|&b| b as u8));
            }
        }
        data.extend(self.biomes.iter().map(|&b| b as u8));
        let mut compressor = ZlibEncoder::new(Vec::new(), Compression::fast());
        compressor.write_all(&data)?;
        let compressed = compressor.finish()?;
        let mut output = vec![0x32];
        output.extend(self.x.to_be_bytes());
        output.extend(self.z.to_be_bytes());
        output.push(1);
        output.push(0x33);
        output.extend(self.x.to_be_bytes());
        output.extend(self.z.to_be_bytes());
        output.push(1);
        output.extend(primary.to_be_bytes());
        output.extend(add.to_be_bytes());
        output.extend((compressed.len() as i32).to_be_bytes());
        output.extend(0i32.to_be_bytes());
        output.extend(compressed);
        Ok(output)
    }

    fn read(&self, p: BlockPos) -> (u16, u8) {
        let idx = p.index();
        self.sections
            .iter()
            .find(|s| s.y == p.section())
            .map_or((0, 0), |s| {
                let upper = s.add.as_ref().map_or(0, |a| nibble(a, idx));
                (
                    u16::from(s.blocks[idx] as u8) | (u16::from(upper) << 8),
                    nibble(&s.data, idx),
                )
            })
    }

    fn set(&mut self, p: BlockPos, id: u8, meta: u8) {
        let i = match self.sections.binary_search_by_key(&p.section(), |s| s.y) {
            Ok(i) => i,
            Err(i) => {
                self.sections.insert(i, Section::empty(p.section()));
                i
            }
        };
        let s = &mut self.sections[i];
        let idx = p.index();
        s.blocks[idx] = id as i8;
        set_nibble(&mut s.data, idx, meta);
        if let Some(add) = &mut s.add {
            set_nibble(add, idx, 0);
        }
        let horizontal = idx % 256;
        let mut height = 0;
        for s in self.sections.iter_mut().rev() {
            for y in (0..16).rev() {
                let k = y * 256 + horizontal;
                if height == 0
                    && (!matches!(s.blocks[k], 0 | 20 | 102)
                        || s.add.as_ref().is_some_and(|a| nibble(a, k) != 0))
                {
                    height = 16 * i32::from(s.y) + y as i32 + 1;
                }
                set_nibble(&mut s.sky_light, k, if height == 0 { 15 } else { 0 });
            }
        }
        self.height_map[horizontal] = height;
    }
}
fn nibble(a: &ByteArray, i: usize) -> u8 {
    ((a[i / 2] as u8) >> ((i % 2) * 4)) & 15
}
fn set_nibble(a: &mut ByteArray, i: usize, v: u8) {
    let shift = (i % 2) * 4;
    a[i / 2] = ((a[i / 2] as u8 & !(15 << shift)) | (v << shift)) as i8;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockPos {
    pub x: i32,
    pub y: u8,
    pub z: i32,
}
impl BlockPos {
    fn index(self) -> usize {
        ((self.y as usize % 16) * 16 + self.z.rem_euclid(16) as usize) * 16
            + self.x.rem_euclid(16) as usize
    }
    fn section(self) -> i8 {
        (self.y / 16) as i8
    }
    pub fn adjacent(self, face: u8) -> Option<Self> {
        let (dx, dy, dz) = match face {
            0 => (0, -1, 0),
            1 => (0, 1, 0),
            2 => (0, 0, -1),
            3 => (0, 0, 1),
            4 => (-1, 0, 0),
            5 => (1, 0, 0),
            _ => return None,
        };
        Some(Self {
            x: self.x.checked_add(dx)?,
            y: self.y.checked_add_signed(dy)?,
            z: self.z.checked_add(dz)?,
        })
    }
    pub fn packet(self, id: u8, meta: u8) -> Vec<u8> {
        let mut out = vec![0x35];
        out.extend(self.x.to_be_bytes());
        out.push(self.y);
        out.extend(self.z.to_be_bytes());
        out.extend([id, meta]);
        out
    }
}

pub struct World {
    chunk: Chunk,
    region: PathBuf,
    pub spawn: [i32; 3],
    _lock: File,
}
fn new_level() -> Value {
    use Value::*;
    Compound(Tags::from([(
        "Data".into(),
        Compound(Tags::from([
            ("version".into(), Int(19133)),
            ("SpawnX".into(), Int(8)),
            ("SpawnY".into(), Int(4)),
            ("SpawnZ".into(), Int(8)),
            ("GameType".into(), Int(1)),
            ("RandomSeed".into(), Long(0)),
            ("LevelName".into(), String("KousakaMC".into())),
            ("generatorName".into(), String("flat".into())),
            ("generatorVersion".into(), Int(0)),
            ("Time".into(), Long(0)),
            ("MapFeatures".into(), Byte(0)),
            ("LastPlayed".into(), Long(0)),
            ("SizeOnDisk".into(), Long(0)),
        ])),
    )]))
}

impl World {
    pub fn open(dir: &Path) -> Result<Self> {
        fs::create_dir_all(dir)?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(dir.join("kousaka.lock"))?;
        lock.try_lock().context("world already open")?;
        let level_path = dir.join("level.dat");
        let fresh = !level_path.try_exists()?;
        if fresh {
            ensure!(
                fs::read_dir(dir)?.all(|e| e.is_ok_and(|e| e.file_name() == "kousaka.lock")),
                "refusing to initialize a nonempty world directory"
            );
        }
        let level = if fresh {
            new_level()
        } else {
            let mut data = Vec::new();
            GzDecoder::new(File::open(&level_path)?)
                .take(4 * 1024 * 1024 + 1)
                .read_to_end(&mut data)?;
            ensure!(data.len() <= 4 * 1024 * 1024, "oversized level.dat");
            fastnbt::from_bytes(&data)?
        };
        let Value::Compound(root) = &level else {
            anyhow::bail!("invalid level.dat")
        };
        let Some(Value::Compound(data)) = root.get("Data") else {
            anyhow::bail!("missing level data")
        };
        ensure!(
            data.get("version") == Some(&Value::Int(19133)) && !data.contains_key("DataVersion"),
            "expected historical Anvil level.dat"
        );
        let coord = |key| match data.get(key) {
            Some(Value::Int(v)) => Ok(*v),
            _ => anyhow::bail!("missing spawn coordinate {key}"),
        };
        let spawn = [coord("SpawnX")?, coord("SpawnY")?, coord("SpawnZ")?];
        ensure!(
            (0..256).contains(&spawn[1])
                && spawn[0].unsigned_abs() < 30_000_000
                && spawn[2].unsigned_abs() < 30_000_000,
            "invalid spawn"
        );
        let cx = spawn[0].div_euclid(16);
        let cz = spawn[2].div_euclid(16);
        let region_dir = dir.join("region");
        fs::create_dir_all(&region_dir)?;
        let region = region_dir.join(format!("r.{}.{}.mca", cx.div_euclid(32), cz.div_euclid(32)));
        let mut chunk = if fresh {
            Chunk {
                level: Column::flat(),
                extra: Tags::new(),
            }
        } else {
            let mut input =
                Region::from_stream(File::open(&region).context("opening spawn region")?)?;
            let bytes = input
                .read_chunk(cx.rem_euclid(32) as usize, cz.rem_euclid(32) as usize)?
                .context("missing spawn chunk")?;
            fastnbt::from_bytes(&bytes)?
        };
        chunk.level.validate()?;
        ensure!(
            chunk.level.x == cx && chunk.level.z == cz,
            "spawn chunk has inconsistent coordinates"
        );
        let world = Self {
            chunk,
            region,
            spawn,
            _lock: lock,
        };
        if fresh {
            world.save(&world.chunk)?;
            let mut tmp = NamedTempFile::new_in(dir)?;
            let mut gz = GzEncoder::new(tmp.as_file_mut(), Compression::fast());
            gz.write_all(&fastnbt::to_bytes(&level)?)?;
            gz.finish()?;
            tmp.as_file().sync_all()?;
            tmp.persist(level_path)?;
        }
        Ok(world)
    }

    fn save(&self, chunk: &Chunk) -> Result<()> {
        let mut tmp = NamedTempFile::new_in(self.region.parent().unwrap())?;
        let mut reg = if self.region.try_exists()? {
            std::io::copy(&mut File::open(&self.region)?, tmp.as_file_mut())?;
            Region::from_stream(tmp.as_file_mut())?
        } else {
            Region::create(tmp.as_file_mut())?
        };
        reg.write_chunk(
            chunk.level.x.rem_euclid(32) as usize,
            chunk.level.z.rem_euclid(32) as usize,
            &fastnbt::to_bytes(chunk)?,
        )?;
        let file = reg.into_inner()?;
        let length = file.stream_position()?;
        file.set_len(length)?;
        file.sync_all()?;
        tmp.persist(&self.region)?;
        Ok(())
    }

    pub fn snapshot(&self) -> Result<Vec<u8>> {
        self.chunk.level.packet()
    }
    pub fn contains(&self, p: BlockPos) -> bool {
        p.x.div_euclid(16) == self.chunk.level.x && p.z.div_euclid(16) == self.chunk.level.z
    }
    pub fn block(&self, p: BlockPos) -> (u16, u8) {
        self.chunk.level.read(p)
    }
    pub fn edit(&mut self, p: BlockPos, id: u8, meta: u8) -> Result<bool> {
        ensure!(self.contains(p), "outside spawn chunk");
        let old = self.block(p).0;
        if (id == 0 && old == 0) || (id != 0 && old != 0) {
            return Ok(false);
        }
        let mut next = self.chunk.clone();
        next.level.set(p, id, meta);
        if id == 0
            && let Some(Value::List(entities)) = next.level.extra.get_mut("TileEntities")
        {
            entities.retain(|tag| !matches!(tag, Value::Compound(t) if t.get("x")==Some(&Value::Int(p.x)) && t.get("y")==Some(&Value::Int(i32::from(p.y))) && t.get("z")==Some(&Value::Int(p.z))));
        }
        self.save(&next)?;
        self.chunk = next;
        Ok(true)
    }
}

impl World {
    fn player_dir(&self) -> PathBuf {
        self.region
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("kousaka-players")
            .join("ely.by")
    }

    pub fn player(
        &self,
        name: &str,
    ) -> Result<Option<(crate::play::Pose, crate::inventory::Inventory)>> {
        let path = self.player_dir().join(format!("player-{name}.dat"));
        if !path.try_exists()? {
            return Ok(None);
        }
        let mut bytes = Vec::new();
        const LIMIT: usize = 2 * 1024 * 1024;
        GzDecoder::new(File::open(path)?)
            .take(LIMIT as u64 + 1)
            .read_to_end(&mut bytes)?;
        ensure!(bytes.len() <= LIMIT, "oversize player record");
        let record: PlayerRecord = fastnbt::from_bytes(&bytes)?;
        Ok(Some((
            crate::play::Pose {
                pos: record.pos,
                look: record.rotation,
            },
            crate::inventory::Inventory::restore(record.inventory)?,
        )))
    }

    pub fn save_player(
        &self,
        name: &str,
        pose: &crate::play::Pose,
        inventory: &crate::inventory::Inventory,
    ) -> Result<()> {
        let dir = self.player_dir();
        fs::create_dir_all(&dir)?;
        let record = PlayerRecord {
            pos: pose.pos,
            rotation: pose.look,
            dimension: 0,
            inventory: Some(inventory.records()),
        };
        let mut tmp = NamedTempFile::new_in(&dir)?;
        let mut gz = GzEncoder::new(tmp.as_file_mut(), Compression::fast());
        gz.write_all(&fastnbt::to_bytes(&record)?)?;
        gz.finish()?;
        tmp.as_file().sync_all()?;
        tmp.persist(dir.join(format!("player-{name}.dat")))?;
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PlayerRecord {
    pos: [f64; 3],
    rotation: [f32; 2],
    dimension: i32,
    #[serde(default)]
    inventory: Option<Vec<crate::inventory::SavedSlot>>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn anvil_round_trip_preserves_unknown_fields_and_neighbour() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let p = BlockPos { x: 6, y: 255, z: 0 };
        let glass = BlockPos { x: 6, y: 4, z: 0 };
        let mut w = World::open(dir.path())?;
        assert!(World::open(dir.path()).is_err());
        let mut other = Column::flat();
        other.x = 1;
        let other = fastnbt::to_bytes(&Chunk {
            level: other,
            extra: Tags::new(),
        })?;
        let mut reg = Region::from_stream(File::options().read(true).write(true).open(&w.region)?)?;
        reg.write_chunk(1, 0, &other)?;
        drop(reg);
        let extra = Value::IntArray(IntArray::new(vec![3, -2, 1]));
        w.chunk
            .level
            .extra
            .insert("ForeignTag".into(), extra.clone());
        assert!(w.edit(p, 35, 14)?);
        assert!(w.edit(glass, 20, 0)?);
        drop(w);
        let mut w = World::open(dir.path())?;
        assert_eq!(w.chunk.level.extra.get("ForeignTag"), Some(&extra));
        assert_eq!(w.block(p), (35, 14));
        assert_eq!(w.block(glass), (20, 0));
        let mut reg = Region::from_stream(File::open(&w.region)?)?;
        assert_eq!(reg.read_chunk(1, 0)?, Some(other));
        drop(reg);
        assert!(w.edit(p, 0, 0)?);
        assert_eq!(w.chunk.level.height_map[6], 4);
        drop(w);
        assert_eq!(World::open(dir.path())?.block(p), (0, 0));
        Ok(())
    }
}
