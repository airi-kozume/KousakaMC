//! Anvil world storage, streaming and simulation.
mod brewing;
mod cauldron;
mod chest;
mod dispenser;
mod vehicle;
pub use chest::Container;
pub(crate) use vehicle::VehicleExit;
mod crystal;
mod end;
mod eye;
mod falling;
mod fire;
mod fishing;
mod fluid;
mod furnace;
mod ground;
mod painting;
pub use furnace::{fuel, smelt};
use ground::GroundItem;
pub(crate) use ground::experience::Experience;
mod enchanting;
mod interaction;
mod jukebox;
mod light;
mod maps;
pub(crate) use maps::MapView;
mod mining;
mod mob;
mod mushrooms;
mod nether;
mod note;
pub(crate) use interaction::Updates;
pub use interaction::{Interaction, SurvivalEdit};
pub use mining::{break_ticks, mining_ticks, wear_in_combat};
pub(crate) use mob::{Mob, MobEvents, MobPlayer};
mod object;
mod piston;
mod plants;
mod player_import;
mod portal;
mod rail;
pub(crate) mod random;
mod sign;
mod stalks;
mod storage;
mod switch;
mod terrain;
mod tnt;
mod trees;
mod weather;
mod wire;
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
    collections::{HashMap, HashSet, VecDeque},
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum Dimension {
    #[default]
    Overworld = 0,
    End = 1,
    Nether = -1,
}
pub type Coord = (i32, i32);
pub type View = HashMap<Coord, u64>;
type Tags = HashMap<String, Value>;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Section {
    #[serde(skip)]
    random_tick_blocks: u16,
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
fn random_tick_block(id: u8) -> bool {
    matches!(
        id,
        2 | 6 | 10 | 11 | 18 | 39 | 40 | 59 | 60 | 78 | 79 | 81 | 83 | 104..=106 | 110 | 115
    )
}
impl Section {
    // Bulk terrain writers bypass Column::set. Count their tickable cells
    // before any decorator can replace a block and decrement the count.
    fn recount_ticks(&mut self) {
        self.random_tick_blocks = self
            .blocks
            .iter()
            .filter(|&&id| random_tick_block(id as u8))
            .count() as u16;
    }

    fn block_id(&self, index: usize) -> u16 {
        let upper = self.add.as_ref().map_or(0, |add| nibble(add, index));
        u16::from(self.blocks[index] as u8) | (u16::from(upper) << 8)
    }

    fn empty(y: i8) -> Self {
        Self {
            y,
            blocks: array(4096, 0),
            random_tick_blocks: 0,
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
        section.recount_ticks();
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
        for s in &mut self.sections {
            s.recount_ticks();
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
        let mut output = vec![0x33];
        output.extend(self.x.to_be_bytes());
        output.extend(self.z.to_be_bytes());
        output.push(1);

        output.extend(primary.to_be_bytes());
        output.extend(add.to_be_bytes());
        output.extend((compressed.len() as i32).to_be_bytes());
        output.extend(0i32.to_be_bytes());
        output.extend(compressed);
        output.extend(self.tile_packets());
        Ok(output)
    }

    fn read(&self, p: BlockPos) -> (u16, u8) {
        let idx = p.index();
        self.sections
            .iter()
            .find(|s| s.y == p.section())
            .map_or((0, 0), |s| (s.block_id(idx), nibble(&s.data, idx)))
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
        if random_tick_block(s.blocks[idx] as u8) {
            s.random_tick_blocks -= 1;
        }
        if random_tick_block(id) {
            s.random_tick_blocks += 1;
        }
        s.blocks[idx] = id as i8;
        set_nibble(&mut s.data, idx, meta);
        if let Some(add) = &mut s.add {
            set_nibble(add, idx, 0);
        }
    }

    fn remove_tile_entity(&mut self, p: BlockPos) {
        if let Some(Value::List(entities)) = self.extra.get_mut("TileEntities") {
            entities.retain(|tag| !matches!(tag,Value::Compound(t) if t.get("x")==Some(&Value::Int(p.x)) && t.get("y")==Some(&Value::Int(i32::from(p.y))) && t.get("z")==Some(&Value::Int(p.z))));
        }
    }
}
fn nibble(a: &ByteArray, i: usize) -> u8 {
    ((a[i / 2] as u8) >> ((i % 2) * 4)) & 15
}
fn set_nibble(a: &mut ByteArray, i: usize, v: u8) {
    let shift = (i % 2) * 4;
    a[i / 2] = ((a[i / 2] as u8 & !(15 << shift)) | (v << shift)) as i8;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlockPos {
    pub x: i32,
    pub y: u8,
    pub z: i32,
}
impl BlockPos {
    pub fn column(self) -> Coord {
        (self.x.div_euclid(16), self.z.div_euclid(16))
    }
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
    pub(crate) fn action_packet(self, event: u8, data: u8) -> Vec<u8> {
        let mut out = vec![0x36];
        out.extend(self.x.to_be_bytes());
        out.extend(i16::from(self.y).to_be_bytes());
        out.extend(self.z.to_be_bytes());
        out.extend([event, data]);
        out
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
    pub(crate) weather: weather::Weather,
    pub(crate) equipment_loot_rng: random::Draw,
    pub(crate) food_rng: random::Draw,
    pub(crate) lava_rng: random::Draw,
    pub(crate) pasture_rng: random::Draw,
    pub(crate) pet_rng: random::Draw,
    pub(crate) fire_rng: random::Draw,
    pub(crate) fishing_rng: random::Draw,
    pub(crate) enderman_blocks: bool,
    pub(crate) silverfish_blocks: bool,
    pub(crate) dragon_blocks: bool,
    pub(crate) colony_rng: random::Draw,
    pub(crate) carry_rng: random::Draw,
    pub(crate) scatter_rng: random::Draw,
    grazing_since: HashMap<i32, i64>,
    mating_since: HashMap<i32, (i32, i64)>,
    villager_pairs: HashMap<i32, (i32, i64)>,
    wolf_orders: HashMap<i32, mob::WolfOrder>,
    ocelot_lures: HashMap<i32, mob::Lure>,
    young_paths: HashMap<i32, mob::YoungPath>,
    pet_paths: HashMap<i32, mob::PetPath>,
    columns: HashMap<Coord, Chunk>,
    ground: HashMap<Coord, Vec<GroundItem>>,
    next_drop_id: i32,
    next_mob_id: i32,
    projectiles: Vec<mob::Projectile>,
    eyes: HashMap<i32, eye::Eye>,
    floats: HashMap<i32, fishing::Float>,
    crystals: HashMap<i32, crystal::Crystal>,
    paintings: HashMap<i32, painting::Painting>,
    falling: HashMap<i32, falling::Falling>,
    primed: HashMap<i32, tnt::Primed>,
    vehicles: HashMap<i32, vehicle::Vehicle>,
    moving_pistons: std::collections::BTreeSet<BlockPos>,
    powered_notes: HashSet<BlockPos>,
    pending_notes: Vec<(BlockPos, u8, u8)>,
    #[cfg(test)]
    pub(crate) piston_tick_budget: Option<i32>,
    mob_columns: HashSet<Coord>,
    reacting_mobs: HashMap<i32, Coord>,
    mob_targets: HashMap<i32, i32>,
    golem_targets: HashMap<i32, i32>,
    iron_opponents: HashMap<i32, String>,
    zombie_chases: HashMap<i32, mob::Chase>,
    village_passages: HashMap<i32, mob::Passage>,
    pub(crate) rose_rng: random::Draw,
    roses: HashMap<i32, mob::Rose>,
    guard_routes: HashMap<i32, (BlockPos, i64)>,
    sieges: mob::Sieges,
    village_shelter: HashMap<i32, mob::Shelter>,
    snowman_approach: HashMap<i32, (i32, i64)>,
    drop_launches: HashMap<i32, HashMap<i32, ground::Launch>>,
    mob_births: HashMap<i32, HashMap<i32, mob::Mob>>,
    aquatic_period: i64,
    next_passive: i64,
    next_hostile: i64,
    resident: VecDeque<Coord>,
    lit: HashSet<Coord>,
    pristine: HashSet<Coord>,
    subscriptions: HashMap<i32, (Coord, i32)>,
    dirty_timers: HashSet<Coord>,
    restart_brewing_on_load: bool,
    circuit_clock: i64,
    torch_offs: VecDeque<(i64, BlockPos)>,
    dir: PathBuf,
    players: PathBuf,
    map_dir: PathBuf,
    charts: HashMap<i16, maps::Chart>,
    map_carriers: std::collections::BTreeMap<i32, ([f64; 3], Vec<i16>)>,
    pub dimension: Dimension,
    dimension_seed: i64,
    flat: bool,
    terrain: Option<terrain::Terrain>,
    new_terrain: HashSet<Coord>,
    feature_cells: HashMap<Coord, terrain::Features>,
    pub creative: bool,
    pub(crate) generate_animals: bool,
    pub(crate) difficulty: u8,
    level: Value,
    pub revision: u64,
    pub spawn: [i32; 3],
    _lock: File,
}
fn new_level(creative: bool, terrain: Option<terrain::Terrain>) -> Result<Value> {
    use Value::*;
    let mut level = Compound(Tags::from([(
        "Data".into(),
        Compound(Tags::from([
            ("version".into(), Int(19133)),
            ("SpawnX".into(), Int(8)),
            ("SpawnY".into(), Int(4)),
            ("SpawnZ".into(), Int(8)),
            ("GameType".into(), Int(i32::from(creative))),
            ("RandomSeed".into(), Long(0)),
            ("LevelName".into(), String("KousakaMC".into())),
            ("generatorName".into(), String("flat".into())),
            ("generatorVersion".into(), Int(0)),
            ("Time".into(), Long(0)),
            ("MapFeatures".into(), Byte(0)),
            ("LastPlayed".into(), Long(0)),
            ("SizeOnDisk".into(), Long(0)),
        ])),
    )]));
    if let Some(terrain) = terrain
        && let Compound(root) = &mut level
        && let Some(Compound(data)) = root.get_mut("Data")
    {
        let [x, y, z] = terrain.spawn()?;
        data.extend([
            ("SpawnX".into(), Int(x)),
            ("SpawnY".into(), Int(y)),
            ("SpawnZ".into(), Int(z)),
            ("generatorName".into(), String("default".into())),
            ("RandomSeed".into(), Long(terrain.seed)),
            ("MapFeatures".into(), Byte(1)),
            ("KousakaTerrainVersion".into(), Int(1)),
        ]);
    }
    Ok(level)
}

impl World {
    #[cfg(test)]
    pub fn open(dir: &Path) -> Result<Self> {
        Self::open_mode(dir, None)
    }
    #[cfg(test)]
    pub fn open_mode(dir: &Path, mode: Option<crate::config::Mode>) -> Result<Self> {
        Self::open_generated(dir, mode, crate::config::Generator::Flat, None)
    }
    pub fn open_generated(
        dir: &Path,
        mode: Option<crate::config::Mode>,
        generator: crate::config::Generator,
        seed: Option<i64>,
    ) -> Result<Self> {
        Self::open_dimension(dir, mode, generator, seed, Dimension::Overworld)
    }
    #[cfg(test)]
    pub(crate) fn open_end(root: &Path, mode: Option<crate::config::Mode>) -> Result<Self> {
        Self::open_realm(root, mode, Dimension::End)
    }
    pub(crate) fn open_realm(
        root: &Path,
        mode: Option<crate::config::Mode>,
        dimension: Dimension,
    ) -> Result<Self> {
        Self::open_dimension(root, mode, crate::config::Generator::Flat, None, dimension)
    }
    fn open_dimension(
        root_dir: &Path,
        mode: Option<crate::config::Mode>,
        generator: crate::config::Generator,
        seed: Option<i64>,
        dimension: Dimension,
    ) -> Result<Self> {
        let storage = match dimension {
            Dimension::Overworld => root_dir.to_owned(),
            Dimension::End => root_dir.join("DIM1"),
            Dimension::Nether => root_dir.join("DIM-1"),
        };
        let dir = storage.as_path();
        fs::create_dir_all(dir)?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(dir.join("kousaka.lock"))?;
        lock.try_lock().context("world already open")?;
        let level_path = root_dir.join("level.dat");
        let fresh = !level_path.try_exists()?;
        if fresh {
            ensure!(
                dimension == Dimension::Overworld,
                "dimension requires an Overworld level.dat"
            );
            ensure!(
                fs::read_dir(dir)?.all(|e| e.is_ok_and(|e| e.file_name() == "kousaka.lock")),
                "refusing to initialize a nonempty world directory"
            );
        }
        let level = if fresh {
            let terrain = if generator == crate::config::Generator::Overworld {
                let seed = match seed {
                    Some(v) => v,
                    None => getrandom::u64()
                        .map_err(|_| anyhow::anyhow!("world seed unavailable"))?
                        as i64,
                };
                Some(terrain::Terrain { seed })
            } else {
                None
            };
            new_level(mode.is_none_or(|m| m.creative()), terrain)?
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
        let spawn = match dimension {
            Dimension::Overworld => [coord("SpawnX")?, coord("SpawnY")?, coord("SpawnZ")?],
            Dimension::End => end::ARRIVAL,
            Dimension::Nether => [0, 64, 0],
        };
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
        let mut world = Self {
            weather: weather::Weather::load(data)?,
            equipment_loot_rng: random::Draw(random::seed()?),
            food_rng: random::Draw(random::seed()?),
            lava_rng: random::Draw(random::seed()?),
            pasture_rng: random::Draw(random::seed()?),
            pet_rng: random::Draw(random::seed()?),
            fire_rng: random::Draw(random::seed()?),
            fishing_rng: random::Draw(random::seed()?),
            enderman_blocks: false,
            silverfish_blocks: false,
            dragon_blocks: false,
            colony_rng: random::Draw(random::seed()?),
            carry_rng: random::Draw(random::seed()?),
            scatter_rng: random::Draw(random::seed()?),
            grazing_since: HashMap::new(),
            mating_since: HashMap::new(),
            villager_pairs: HashMap::new(),
            wolf_orders: HashMap::new(),
            ocelot_lures: HashMap::new(),
            young_paths: HashMap::new(),
            pet_paths: HashMap::new(),
            columns: HashMap::new(),
            ground: HashMap::new(),
            next_drop_id: -2,
            next_mob_id: 1 << 30,
            projectiles: Vec::new(),
            eyes: HashMap::new(),
            floats: HashMap::new(),
            crystals: HashMap::new(),
            paintings: HashMap::new(),
            falling: HashMap::new(),
            primed: HashMap::new(),
            vehicles: HashMap::new(),
            moving_pistons: Default::default(),
            powered_notes: HashSet::new(),
            pending_notes: Vec::new(),
            #[cfg(test)]
            piston_tick_budget: None,
            mob_columns: HashSet::new(),
            reacting_mobs: HashMap::new(),
            mob_targets: HashMap::new(),
            golem_targets: HashMap::new(),
            iron_opponents: HashMap::new(),
            zombie_chases: HashMap::new(),
            village_passages: HashMap::new(),
            rose_rng: random::Draw(random::seed()?),
            roses: HashMap::new(),
            guard_routes: HashMap::new(),
            sieges: mob::Sieges::new(random::seed()?),
            village_shelter: HashMap::new(),
            snowman_approach: HashMap::new(),
            drop_launches: HashMap::new(),
            mob_births: HashMap::new(),
            aquatic_period: data
                .get("Time")
                .and_then(Value::as_i64)
                .unwrap_or(0)
                .div_euclid(400),
            next_passive: 0,
            next_hostile: 0,
            resident: VecDeque::new(),
            lit: HashSet::new(),
            pristine: Default::default(),
            subscriptions: Default::default(),
            dirty_timers: HashSet::new(),
            restart_brewing_on_load: false,
            circuit_clock: 0,
            torch_offs: VecDeque::new(),
            dir: dir.to_owned(),
            map_dir: root_dir.join("data"),
            charts: HashMap::new(),
            map_carriers: Default::default(),
            players: root_dir.join("kousaka-players").join("ely.by"),
            dimension,
            dimension_seed: data.get("RandomSeed").and_then(Value::as_i64).unwrap_or(0),
            new_terrain: Default::default(),
            feature_cells: Default::default(),
            terrain: match data.get("KousakaTerrainVersion") {
                _ if dimension != Dimension::Overworld => None,
                None => None,
                Some(Value::Int(1))
                    if data.get("generatorName") == Some(&Value::String("default".into())) =>
                {
                    let Some(Value::Long(seed)) = data.get("RandomSeed") else {
                        anyhow::bail!("generated Overworld seed missing")
                    };
                    Some(terrain::Terrain { seed: *seed })
                }
                _ => anyhow::bail!("unsupported Kousaka terrain version"),
            },
            flat: dimension != Dimension::End
                && data.get("generatorName") == Some(&Value::String("flat".into())),
            generate_animals: true,
            difficulty: 1,
            creative: mode.map_or_else(
                || data.get("GameType") != Some(&Value::Int(0)),
                |m| m.creative(),
            ),
            level,
            revision: 0,
            spawn,
            _lock: lock,
        };
        world.finish_pending()?;
        ensure!(
            world.load((cx, cz))?,
            "spawn chunk missing for this generator"
        );
        if let Some(mode) = mode
            && let Value::Compound(root) = &mut world.level
            && let Some(Value::Compound(data)) = root.get_mut("Data")
        {
            data.insert("GameType".into(), Value::Int(i32::from(mode.creative())));
        }
        if fresh {
            if world.terrain.is_some() {
                world.ensure_light((cx, cz))?;
            }
            world.save_batch([&world.columns[&(cx, cz)]])?;
            world.new_terrain.remove(&(cx, cz));
            world.save_level()?;
        }
        Ok(world)
    }

    fn save_level(&self) -> Result<()> {
        let mut tmp = NamedTempFile::new_in(&self.dir)?;
        let mut gz = GzEncoder::new(tmp.as_file_mut(), Compression::fast());
        gz.write_all(&fastnbt::to_bytes(&self.level)?)?;
        gz.finish()?;
        tmp.as_file().sync_all()?;
        tmp.persist(self.dir.join("level.dat"))?;
        storage::sync_dir(&self.dir)
    }
    pub fn time(&self) -> i64 {
        match &self.level {
            Value::Compound(root) => match root.get("Data") {
                Some(Value::Compound(data)) => match data.get("Time") {
                    Some(Value::Long(time)) => *time,
                    _ => 0,
                },
                _ => unreachable!("validated level data"),
            },
            _ => unreachable!("validated level root"),
        }
    }
    pub fn save_time(&mut self, time: i64) -> Result<()> {
        self.save_maps()?;
        if let Value::Compound(root) = &mut self.level
            && let Some(Value::Compound(data)) = root.get_mut("Data")
        {
            data.insert("Time".into(), Value::Long(time));
            if self.dimension == Dimension::Overworld {
                self.weather.store(data);
            }
        }
        self.save_batch(
            self.dirty_timers
                .iter()
                .filter_map(|key| self.columns.get(key)),
        )?;
        self.dirty_timers.clear();
        if self.dimension == Dimension::Overworld {
            self.save_level()?;
        }
        Ok(())
    }

    pub fn level_type(&self) -> &'static str {
        if self.flat { "flat" } else { "default" }
    }
    fn region(&self, (cx, cz): Coord) -> PathBuf {
        self.dir
            .join("region")
            .join(format!("r.{}.{}.mca", cx.div_euclid(32), cz.div_euclid(32)))
    }
    fn saved_column(&self, key: Coord) -> Result<Option<Vec<u8>>> {
        let path = self.region(key);
        Ok(if let Some(file) = self.read_region(&path)? {
            Region::from_stream(file)?
                .read_chunk(key.0.rem_euclid(32) as usize, key.1.rem_euclid(32) as usize)?
        } else {
            None
        })
    }
    pub(crate) fn load(&mut self, key: Coord) -> Result<bool> {
        if self.columns.contains_key(&key) {
            if self.resident.back() != Some(&key) {
                self.resident.retain(|v| *v != key);
                self.resident.push_back(key);
            }
            return Ok(true);
        }
        let data = self.saved_column(key)?;
        let mut chunk = if let Some(bytes) = data {
            let mut chunk: Chunk = fastnbt::from_bytes(&bytes)?;
            chunk.level.validate()?;
            chunk.level.restore_furnace_totals();
            if self.restart_brewing_on_load {
                chunk.level.restart_brewing();
            }
            // Occupancy belongs to connected players. A crash can leave the native bit set.
            for section in &mut chunk.level.sections {
                for (i, id) in section.blocks.iter().enumerate() {
                    if *id == 26 {
                        let m = nibble(&section.data, i);
                        if m & 12 == 12 {
                            set_nibble(&mut section.data, i, m & !4);
                        }
                    }
                }
            }
            ensure!(
                (chunk.level.x, chunk.level.z) == key,
                "inconsistent chunk coordinates"
            );

            chunk
        } else if self.dimension != Dimension::Overworld {
            self.new_terrain.insert(key);
            let terrain = terrain::Terrain {
                seed: self.dimension_seed,
            };
            Chunk {
                level: if self.dimension == Dimension::End {
                    terrain.end_column(key)
                } else {
                    terrain.nether_column(key, self.terrain_features(key)?.fortresses == 1)
                },
                extra: Tags::new(),
            }
        } else if let Some(terrain) = self.terrain {
            let features = self.terrain_features(key)?;
            self.new_terrain.insert(key);
            let mut level = terrain.generate(key, true, features)?;
            if self.generate_animals {
                terrain.populate_island(&mut level)?;
            }
            Chunk {
                level,
                extra: Tags::new(),
            }
        } else if self.flat {
            self.pristine.insert(key);
            let mut level = Column::flat();
            level.x = key.0;
            level.z = key.1;
            Chunk {
                level,
                extra: Tags::new(),
            }
        } else {
            return Ok(false);
        };
        let capacity = 256
            + self
                .subscriptions
                .values()
                .map(|(_, r)| (2 * r + 1).pow(2) as usize)
                .sum::<usize>();
        while self.resident.len() >= capacity
            && let Some(i) = self.resident.iter().position(|&(x, z)| {
                !self
                    .subscriptions
                    .values()
                    .any(|&((cx, cz), r)| (cx - x).abs() <= r && (cz - z).abs() <= r)
            })
            && let Some(old) = self.resident.remove(i)
        {
            if self.dirty_timers.contains(&old) {
                self.save_batch([&self.columns[&old]])?;
                self.dirty_timers.remove(&old);
            }
            self.forget_eyes(old);
            self.forget_projectiles(old);
            self.forget_crystals(old);
            self.paintings
                .retain(|_, a| object::column(a.center()) != old);
            self.forget_tnt(old);
            self.falling.retain(|_, f| f.key() != old);
            self.forget_vehicles(old);
            self.moving_pistons.retain(|p| p.column() != old);
            self.powered_notes.retain(|p| p.column() != old);
            self.columns.remove(&old);
            self.ground.remove(&old);
            self.mob_columns.remove(&old);
            self.reacting_mobs.retain(|_, k| *k != old);
            self.lit.remove(&old);
            self.new_terrain.remove(&old);
            self.pristine.remove(&old);
        }
        if !self.ground.contains_key(&key) {
            self.index_ground(key, &chunk.level)?;
        }
        self.forget_saved_climate(key);
        self.index_eyes(key, &chunk.level);
        self.index_projectiles(key, &mut chunk.level);
        self.index_crystals(key, &mut chunk.level);
        self.index_paintings(key, &mut chunk.level);
        self.index_tnt(key, &mut chunk.level);
        self.index_falling(key, &mut chunk.level);
        self.index_vehicles(key, &mut chunk.level);
        self.index_pistons(&chunk.level);
        self.index_mobs(key, &mut chunk.level)?;
        self.resident.push_back(key);
        self.columns.insert(key, chunk);
        Ok(true)
    }

    #[cfg(test)]
    pub(crate) fn fixture_blocks(&mut self, blocks: &[(BlockPos, u8, u8)]) -> Result<()> {
        let mut changes = Vec::new();
        for &(p, id, m) in blocks {
            self.load(p.column())?;
            changes.push(interaction::Change::new(p, id, m));
        }
        self.commit_blocks(&changes, interaction::Effects::default())?;
        Ok(())
    }
    #[cfg(test)]
    pub(crate) fn fixture_biome(&mut self, key: Coord, biome: u8) -> Result<()> {
        self.load(key)?;
        let chunk = self.columns.get_mut(&key).unwrap();
        chunk.level.biomes.fill(biome as i8);
        self.save_batch([&self.columns[&key]])
    }

    pub fn leave_view(&mut self, player: i32) {
        self.subscriptions.remove(&player);
        self.map_carriers.remove(&player);
        self.mob_births.remove(&player);
        self.drop_launches.remove(&player);
    }
    /// Append a whole, lit column the client needs and record its snapshot revision.
    pub(crate) fn stream_column(
        &mut self,
        key: Coord,
        view: &mut View,
        packet: &mut Vec<u8>,
    ) -> Result<()> {
        if self.load(key)? {
            self.ensure_light(key)?;
            view.insert(key, self.revision);
            column_allocation(packet, key, true);
            packet.extend(self.columns[&key].level.packet()?);
        }
        Ok(())
    }
    pub fn view(
        &mut self,
        player: i32,
        center: Coord,
        distance: i32,
        previous: &View,
    ) -> Result<Option<(View, Vec<u8>)>> {
        if !self.load(center)? {
            return Ok(None);
        }
        self.subscriptions.insert(player, (center, distance));
        let mut new = View::new();
        let mut packet = Vec::new();
        for &key in previous.keys() {
            if (key.0 - center.0).abs() > distance || (key.1 - center.1).abs() > distance {
                column_allocation(&mut packet, key, false);
            }
        }
        for x in center.0 - distance..=center.0 + distance {
            for z in center.1 - distance..=center.1 + distance {
                let key = (x, z);
                if let Some(&floor) = previous.get(&key) {
                    new.insert(key, floor);
                    continue;
                }
                self.stream_column(key, &mut new, &mut packet)?;
            }
        }
        let generated: Vec<_> = new
            .keys()
            .filter(|k| self.new_terrain.contains(k))
            .copied()
            .collect();
        if !generated.is_empty() {
            self.save_batch(generated.iter().map(|k| &self.columns[k]))?;
            for key in generated {
                self.new_terrain.remove(&key);
            }
        }
        Ok(Some((new, packet)))
    }
    /// Lift an overlapping player to the first clear standing space above their saved feet.
    pub fn clear_spawn(&mut self, pose: &mut crate::play::Pose) -> Result<()> {
        let [x, mut y, z] = pose.pos;
        while y < 256. {
            let mut floor = y;
            for cx in (x - 0.3 + 1e-7).floor() as i32..=(x + 0.3 - 1e-7).floor() as i32 {
                for cz in (z - 0.3 + 1e-7).floor() as i32..=(z + 0.3 - 1e-7).floor() as i32 {
                    self.load((cx.div_euclid(16), cz.div_euclid(16)))?;
                    for cy in (y.floor() as i32).max(0)..=((y + 1.8 - 1e-7).floor() as i32).min(255)
                    {
                        let (id, m) = self.block(BlockPos {
                            x: cx,
                            y: cy as u8,
                            z: cz,
                        });
                        // Thin panes and mounted blocks do not occupy a whole voxel.
                        if id == 106 || Self::partial_shape(id) {
                            continue;
                        }
                        if let Some((bottom, top)) = ground::motion::extent(id, m)
                            && top > bottom
                            && y < cy as f64 + top - 1e-7
                            && y + 1.8 > cy as f64 + bottom + 1e-7
                        {
                            floor = floor.max(cy as f64 + top);
                        }
                    }
                }
            }
            if let Some(surface) = self.partial_floor([x, y, z], 1e-7) {
                floor = floor.max(surface);
            }
            if floor == y {
                break;
            }
            y = floor;
        }
        pose.pos[1] = y;
        Ok(())
    }
    pub fn contains(&self, p: BlockPos) -> bool {
        self.columns.contains_key(&p.column())
    }
    pub fn block(&self, p: BlockPos) -> (u16, u8) {
        self.columns
            .get(&p.column())
            .map_or((0, 0), |c| c.level.read(p))
    }

    fn player_dir(&self) -> PathBuf {
        self.players.clone()
    }

    pub fn player(
        &self,
        name: &str,
    ) -> Result<Option<(crate::play::Pose, crate::inventory::PlayerState)>> {
        self.finish_pending()?;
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
        self.decode_player(&bytes).map(Some)
    }

    fn decode_player(
        &self,
        bytes: &[u8],
    ) -> Result<(crate::play::Pose, crate::inventory::PlayerState)> {
        let mut record: PlayerRecord = fastnbt::from_bytes(bytes)?;
        // Life flattens XP, so serde also passes the vitals through to the
        // catch-all map. Never let stale values shadow a later health or XP edit.
        let Value::Compound(vitals) = fastnbt::to_value(record.life)? else {
            anyhow::bail!("invalid player vitals compound")
        };
        record.extra.retain(|key, _| !vitals.contains_key(key));
        let mut inv = crate::inventory::PlayerState::restore(record.inventory)?;
        inv.dimension = match record.dimension {
            0 => Dimension::Overworld,
            1 => Dimension::End,
            -1 => Dimension::Nether,
            other => anyhow::bail!("unsupported saved player dimension {other}"),
        };
        inv.extra = record.extra.into();
        inv.flying = self.creative && record.flying;
        inv.cursor = record.cursor;
        inv.enchant_item = record.enchant_item;
        inv.drop_cursor_on_close = record.drop_cursor_on_close;
        inv.bed_spawn = match (record.spawn_x, record.spawn_y, record.spawn_z) {
            (Some(x), Some(y), Some(z))
                if x.unsigned_abs() < 30_000_000 && z.unsigned_abs() < 30_000_000 =>
            {
                u8::try_from(y).ok().map(|y| BlockPos { x, y, z })
            }
            _ => None,
        };
        inv.effects = record.active_effects;
        inv.effects.retain(|e| e.duration > 0);
        inv.life = record.life;
        inv.life.validate()?;
        inv.restore_bench(record.workbench)?;
        inv.update_result();
        Ok((
            crate::play::Pose {
                pos: record.pos,
                look: record.rotation,
            },
            inv,
        ))
    }

    pub fn save_player(
        &self,
        name: &str,
        pose: &crate::play::Pose,
        inventory: &crate::inventory::PlayerState,
    ) -> Result<()> {
        self.finish_pending()?;
        let dir = self.player_dir();
        fs::create_dir_all(&dir)?;
        let mut tmp = NamedTempFile::new_in(&dir)?;
        tmp.write_all(&Self::player_bytes(pose, inventory)?)?;
        tmp.as_file().sync_all()?;
        tmp.persist(dir.join(format!("player-{name}.dat")))?;
        storage::sync_dir(&dir)
    }
    fn player_bytes(
        pose: &crate::play::Pose,
        inventory: &crate::inventory::PlayerState,
    ) -> Result<Vec<u8>> {
        let record = PlayerRecord {
            extra: (*inventory.extra).clone(),
            spawn_x: inventory.bed_spawn.map(|p| p.x),
            spawn_y: inventory.bed_spawn.map(|p| i32::from(p.y)),
            spawn_z: inventory.bed_spawn.map(|p| p.z),
            life: inventory.life,
            active_effects: inventory.effects.clone(),
            pos: pose.pos,
            rotation: pose.look,
            dimension: inventory.dimension as i32,
            flying: inventory.flying,
            inventory: Some(inventory.records()),
            cursor: inventory.cursor.clone(),
            enchant_item: inventory.enchant_item.clone(),
            drop_cursor_on_close: inventory.drop_cursor_on_close,
            workbench: inventory.bench_records(),
        };
        let mut gz = GzEncoder::new(Vec::new(), Compression::fast());
        gz.write_all(&fastnbt::to_bytes(&record)?)?;
        Ok(gz.finish()?)
    }
}

fn column_allocation(out: &mut Vec<u8>, (x, z): Coord, load: bool) {
    out.push(0x32);
    out.extend(x.to_be_bytes());
    out.extend(z.to_be_bytes());
    out.push(u8::from(load));
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PlayerRecord {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    spawn_x: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    spawn_y: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    spawn_z: Option<i32>,
    #[serde(flatten)]
    life: crate::play::Life,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    active_effects: Vec<crate::play::Effect>,
    pos: [f64; 3],
    rotation: [f32; 2],
    dimension: i32,
    #[serde(default, rename = "KousakaFlying")]
    flying: bool,
    #[serde(default)]
    inventory: Option<Vec<crate::inventory::SavedSlot>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cursor: Option<crate::inventory::Item>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    enchant_item: Option<crate::inventory::Item>,
    #[serde(default, alias = "EnchantOpen")]
    drop_cursor_on_close: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    workbench: Vec<crate::inventory::SavedSlot>,
    #[serde(flatten)]
    extra: Tags,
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
        let mut reg = Region::from_stream(
            File::options()
                .read(true)
                .write(true)
                .open(w.region((0, 0)))?,
        )?;
        reg.write_chunk(1, 0, &other)?;
        drop(reg);
        let extra = Value::IntArray(IntArray::new(vec![3, -2, 1]));
        w.columns
            .get_mut(&(0, 0))
            .unwrap()
            .level
            .extra
            .insert("ForeignTag".into(), extra.clone());
        w.columns.get_mut(&(0, 0)).unwrap().level.set(p, 35, 14);
        w.lit.remove(&(0, 0));
        w.ensure_light((0, 0))?;
        w.save_batch([&w.columns[&(0, 0)]])?;
        w.columns.get_mut(&(0, 0)).unwrap().level.set(glass, 20, 0);
        w.lit.remove(&(0, 0));
        w.ensure_light((0, 0))?;
        w.save_batch([&w.columns[&(0, 0)]])?;
        drop(w);
        let mut w = World::open(dir.path())?;
        assert_eq!(
            w.columns[&(0, 0)].level.extra.get("ForeignTag"),
            Some(&extra)
        );
        assert_eq!(w.block(p), (35, 14));
        assert_eq!(w.block(glass), (20, 0));
        let mut reg = Region::from_stream(File::open(w.region((0, 0)))?)?;
        assert_eq!(reg.read_chunk(1, 0)?, Some(other));
        drop(reg);
        assert!(
            !w.interact(
                Interaction {
                    target: p,
                    face: None,
                    held: (0, 0),
                    yaw: 0.,
                    feet: [8.5, 4., 8.5],
                    in_reach: true
                },
                None
            )?
            .changes
            .is_empty()
        );
        assert_eq!(w.columns[&(0, 0)].level.height_map[6], 4);
        drop(w);
        assert_eq!(World::open(dir.path())?.block(p), (0, 0));
        Ok(())
    }
}
