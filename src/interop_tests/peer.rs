use super::*;
use anyhow::Context;
use std::{collections::HashMap, io::Read};
pub(super) fn utf(out: &mut Vec<u8>, text: &str) {
    out.extend((text.encode_utf16().count() as u16).to_be_bytes());
    for c in text.encode_utf16() {
        out.extend(c.to_be_bytes());
    }
}
pub(super) async fn text(s: &mut TcpStream) -> Result<String> {
    let n = s.read_u16().await?;
    ensure!(n < 256);
    let mut units = Vec::new();
    for _ in 0..n {
        units.push(s.read_u16().await?);
    }
    Ok(String::from_utf16(&units)?)
}
async fn skip(s: &mut TcpStream, n: usize) -> Result<()> {
    s.read_exact(&mut vec![0; n]).await?;
    Ok(())
}

async fn spawner(s: &mut TcpStream) -> Result<([i32; 3], i32)> {
    let pos = [
        s.read_i32().await?,
        i32::from(s.read_i16().await?),
        s.read_i32().await?,
    ];
    assert_eq!(s.read_u8().await?, 1);
    let kind = s.read_i32().await?;
    assert_eq!(s.read_i64().await?, 0);
    Ok((pos, kind))
}
struct DropSpawn {
    stack: (i16, i8, i16),
    id: i32,
    pos: [i32; 3],
}
#[derive(Debug, Clone, PartialEq)]
pub(super) struct WireObject {
    pub id: i32,
    pub kind: u8,
    pub owner: i32,
    pub pos: [i32; 3],
    pub motion: Option<[i16; 3]>,
}
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Blast {
    pub center: [f64; 3],
    pub radius: f32,
    pub cells: Vec<[i8; 3]>,
}
pub(super) struct Peer {
    pub(super) objects: Vec<WireObject>,
    pub(super) maps: Vec<(i16, Vec<u8>)>,
    pub(super) mounts: Vec<(i32, i32)>,
    closed_windows: Vec<u8>,
    pub(super) equipment: HashMap<(i32, i16), (i16, i16)>,
    pub(super) slot_tags: HashMap<(u8, i16), Vec<u8>>,
    pub(super) properties: HashMap<(u8, i16), i16>,
    pub(super) potions: HashMap<(i32, u8), (u8, i16)>,
    pub(super) orbs: HashMap<i32, ([i32; 3], i16)>,
    pub(super) experience: Option<(f32, i16, i16)>,
    pub(super) blasts: Vec<Blast>,
    pub(super) block_actions: Vec<([i32; 3], u8, u8)>,
    pub(super) cages: HashMap<[i32; 3], i32>,
    pub(super) effects: Vec<(i32, [i32; 3], i32)>,
    pub(super) fields: HashMap<i32, HashMap<u8, i32>>,
    pub(super) text_fields: HashMap<(i32, u8), String>,
    pub(super) removed: Vec<i32>,
    drops: Vec<DropSpawn>,
    beds: Vec<(i32, [i32; 3])>,
    pub(super) animations: Vec<(i32, u8)>,
    changes: Vec<([i32; 3], u8, u8)>,
    collections: Vec<(i32, i32)>,
    pub(super) statuses: Vec<(i32, u8)>,
    name: String,
    pub(super) entity: i32,
    pub(super) socket: TcpStream,
    pub(super) signs: HashMap<[i32; 3], [String; 4]>,
    chunks: HashMap<(i32, i32), Column>,
    pub(super) mode: i32,
    dimension: i32,
    pub(super) flying: bool,
    pub(super) difficulty: u8,
    pub(super) initial_inventory: Vec<Stack>,
    pub(super) initial_time: i64,
    pub(super) weather: Vec<(u8, u8)>,
    pub(super) lightning: Vec<(i32, [i32; 3])>,
    pub(super) vitals: Option<(i16, i16, f32)>,
    pub(super) hotbar: i16,
    pub(super) hotbar_damage: i16,
    pigs: Vec<PeerMob>,
    pub(super) movement: HashMap<i32, [i32; 3]>,
    pub(super) heads: HashMap<i32, u8>,
    pub(super) looks: HashMap<i32, [u8; 2]>,
    pub(super) velocities: Vec<(i32, [i16; 3])>,
    pub(super) drop_velocity: HashMap<i32, [i8; 3]>,
    pub(super) pos: [f64; 3],
    pub(super) entry_y: f64,
    pub(super) corrections: usize,
}
impl Peer {
    pub(super) async fn identify(s: &mut TcpStream, addr: SocketAddr, name: &str) -> Result<()> {
        let mut handshake = vec![2];
        utf(&mut handshake, &format!("{name};localhost:{}", addr.port()));
        s.write_all(&handshake).await?;
        assert_eq!(s.read_u8().await?, 2);
        assert!(i64::from_str_radix(&text(s).await?, 16).is_ok());
        let mut login = vec![1, 0, 0, 0, 29];
        utf(&mut login, name);
        login.extend([0; 13]);
        s.write_all(&login).await?;
        Ok(())
    }
    pub(super) async fn join(addr: SocketAddr, name: &str) -> Result<Self> {
        Self::join_world(addr, name, "flat").await
    }
    pub(super) async fn join_world(addr: SocketAddr, name: &str, level_type: &str) -> Result<Self> {
        Self::join_dimension(addr, name, level_type, 0).await
    }
    pub(super) async fn join_dimension(
        addr: SocketAddr,
        name: &str,
        level_type: &str,
        dimension: i32,
    ) -> Result<Self> {
        let mut s = TcpStream::connect(addr).await?;
        Self::identify(&mut s, addr, name).await?;
        assert_eq!(s.read_u8().await?, 1);
        let entity = s.read_i32().await?;
        assert_eq!(text(&mut s).await?, "");
        assert_eq!(text(&mut s).await?, level_type);
        let mode = s.read_i32().await?;
        assert_eq!(s.read_i32().await?, dimension);
        let difficulty = s.read_u8().await?;
        skip(&mut s, 2).await?;
        assert_eq!(s.read_u8().await?, 6);
        skip(&mut s, 12).await?;
        assert_eq!(s.read_u8().await?, 0xca);
        let mut abilities = [0; 4];
        s.read_exact(&mut abilities).await?;
        assert!(abilities[1] <= 1);
        assert_eq!(
            abilities,
            if mode == 1 {
                [1, abilities[1], 1, 1]
            } else {
                [0, 0, 0, 0]
            }
        );
        let mut initial_time = None;
        let mut weather = Vec::new();
        let mut vitals = None;
        let mut signs = HashMap::new();
        let mut cages = HashMap::new();
        let mut chunks = HashMap::new();
        loop {
            match s.read_u8().await? {
                8 => {
                    vitals = Some((
                        s.read_i16().await?,
                        s.read_i16().await?,
                        s.read_f32().await?,
                    ))
                }
                4 => initial_time = Some(s.read_i64().await?),
                0x46 => weather.push((s.read_u8().await?, s.read_u8().await?)),
                0x84 => {
                    let (p, kind) = spawner(&mut s).await?;
                    cages.insert(p, kind);
                }
                0x32 => skip(&mut s, 9).await?,
                0x33 => {
                    let (key, col) = Column::read(&mut s).await?;
                    chunks.insert(key, col);
                }
                0x82 => {
                    let (p, lines) = sign(&mut s).await?;
                    signs.insert(p, lines);
                }
                13 => break,
                id => anyhow::bail!("unexpected initial packet {id:#x}"),
            }
        }
        let x = s.read_f64().await?;
        let stance = s.read_f64().await?;
        let y = s.read_f64().await?;
        let z = s.read_f64().await?;
        assert_eq!(
            stance,
            y + f64::from(1.62_f32),
            "client eye height must leave the feet on the floor"
        );
        skip(&mut s, 9).await?;
        let mut hotbar = -1;
        let mut hotbar_damage = 0;
        let mut slot_tags = HashMap::new();
        let mut initial_inventory = Vec::with_capacity(45);
        for slot in 0..45 {
            assert_eq!(s.read_u8().await?, 0x67);
            assert_eq!(s.read_u8().await?, 0);
            assert_eq!(s.read_i16().await?, slot);
            let (item, tag) = wire_stack(&mut s).await?;
            initial_inventory.push(item);
            if let Some(tag) = tag {
                slot_tags.insert((0, slot), tag);
            }
            if slot == 36 {
                (hotbar, hotbar_damage) = item.map_or((-1, 0), |s| (s.0, s.2));
            }
        }
        let mut peer = Self {
            slot_tags,
            initial_inventory,
            properties: HashMap::new(),
            objects: vec![],
            maps: vec![],
            mounts: vec![],
            closed_windows: vec![],
            equipment: HashMap::new(),
            potions: HashMap::new(),
            experience: None,
            orbs: HashMap::new(),
            blasts: vec![],
            block_actions: vec![],
            cages,
            effects: vec![],
            fields: HashMap::new(),
            text_fields: HashMap::new(),
            removed: vec![],
            drops: vec![],
            beds: vec![],
            animations: vec![],
            changes: vec![],
            collections: vec![],
            statuses: vec![],
            name: name.to_owned(),
            entity,
            socket: s,
            signs,
            chunks,
            mode,
            dimension,
            flying: abilities[1] != 0,
            difficulty,
            vitals,
            weather,
            lightning: Vec::new(),
            initial_time: initial_time.expect("login time packet"),
            hotbar,
            hotbar_damage,
            pigs: vec![],
            movement: HashMap::new(),
            heads: HashMap::new(),
            looks: HashMap::new(),
            velocities: vec![],
            drop_velocity: HashMap::new(),
            pos: [x, stance - f64::from(1.62_f32), z],
            entry_y: y,
            corrections: 0,
        };
        peer.step(peer.pos, false).await?;
        if (y - 5.62).abs() < 0.00001 && peer.at(x.floor() as i32, 4, z.floor() as i32).id == 0 {
            peer.step([x, 4., z], true).await?;
        } else if (1.0..=256.0).contains(&y) && y.fract().abs() < 0.00001 {
            // After echoing the entry correction, a client standing on a full floor
            // reports contact on its next movement tick. Suspended players stay airborne.
            let floor = peer.at(x.floor() as i32, (y - 1.) as u8, z.floor() as i32);
            if matches!(floor.id, 1..=5 | 7 | 12..=17 | 20 | 24 | 35 | 45 | 48 | 49 | 87 | 88 | 89 | 98 | 112 | 121)
            {
                peer.socket.write_all(&[0x0a, 1]).await?;
            }
        }
        Ok(peer)
    }
    pub(super) async fn packet(&mut self, expected: u8) -> Result<()> {
        self.packet_one_of(&[expected]).await?;
        Ok(())
    }
    async fn packet_one_of(&mut self, expected: &[u8]) -> Result<u8> {
        loop {
            let id = self.socket.read_u8().await?;
            if std::env::var_os("KOUSAKA_QA_TRACE").is_some() {
                eprintln!(
                    "{} received {id:#04x}, waiting for {expected:02x?}",
                    self.name
                );
            }
            if expected.contains(&id) {
                return Ok(id);
            }
            self.observe_packet(id).await?;
        }
    }

    async fn observe_packet(&mut self, id: u8) -> Result<()> {
        match id {
            0x84 => {
                let (p, k) = spawner(&mut self.socket).await?;
                self.cages.insert(p, k);
            }
            0x83 => self.map_update().await?,
            0x36 => self.read_block_action().await?,
            0x3d => self.read_world_effect().await?,
            0x82 => {
                let (p, lines) = sign(&mut self.socket).await?;
                self.signs.insert(p, lines);
            }
            3 => {
                text(&mut self.socket).await?;
            }
            0x35 => {
                let c = self.read_change().await?;
                self.changes.push(c);
            }
            0x33 => {
                let (key, col) = Column::read(&mut self.socket).await?;
                self.chunks.insert(key, col);
            }
            0x32 => {
                let x = self.socket.read_i32().await?;
                let z = self.socket.read_i32().await?;
                if self.socket.read_u8().await? == 0 {
                    self.chunks.remove(&(x, z));
                }
            }
            0 => {
                let id = self.socket.read_i32().await?;
                let mut echo = vec![0];
                echo.extend(id.to_be_bytes());
                self.socket.write_all(&echo).await?;
            }
            8 => {
                self.vitals = Some((
                    self.socket.read_i16().await?,
                    self.socket.read_i16().await?,
                    self.socket.read_f32().await?,
                ));
            }
            0x27 => self
                .mounts
                .push((self.socket.read_i32().await?, self.socket.read_i32().await?)),
            0x26 => self
                .statuses
                .push((self.socket.read_i32().await?, self.socket.read_u8().await?)),
            0x11 => {
                let b = self.read_bed().await?;
                self.beds.push(b);
            }
            0x12 => self
                .animations
                .push((self.socket.read_i32().await?, self.socket.read_u8().await?)),
            0x0d => {
                self.corrections += 1;
                skip(&mut self.socket, 41).await?;
            }
            0x67 => {
                let w = self.socket.read_u8().await?;
                let slot = self.socket.read_i16().await?;
                self.read_slot(w, slot).await?;
            }
            0x15 => {
                let drop = self.read_drop().await?;
                self.drops.push(drop);
            }
            0x16 => self
                .collections
                .push((self.socket.read_i32().await?, self.socket.read_i32().await?)),
            0x65 => self.closed_windows.push(self.socket.read_u8().await?),
            0x69 => self.read_property().await?,
            0x47 => {
                let bolt = self.read_bolt().await?;
                self.lightning.push(bolt);
            }
            0x46 => self
                .weather
                .push((self.socket.read_u8().await?, self.socket.read_u8().await?)),
            4 => skip(&mut self.socket, 8).await?,
            0x14 => {
                let id = self.socket.read_i32().await?;
                text(&mut self.socket).await?;
                let pos = [
                    self.socket.read_i32().await?,
                    self.socket.read_i32().await?,
                    self.socket.read_i32().await?,
                ];
                self.movement.insert(id, pos);
                skip(&mut self.socket, 4).await?;
            }
            0x68 => {
                let w = self.socket.read_u8().await?;
                let n = self.socket.read_u16().await?;
                for slot in 0..n {
                    self.read_slot(w, slot as i16).await?;
                }
            }
            5 => self.read_equipment().await?,
            0x1f | 0x21 | 0x22 => {
                self.read_movement(id).await?;
            }
            0x23 => self.read_head().await?,
            0x20 => {
                let id = self.socket.read_i32().await?;
                self.read_look(id).await?;
            }
            0x1c => self.read_velocity().await?,
            0x18 => {
                let pig = self.read_mob().await?;
                self.pigs.push(pig);
            }
            0x1d => self.removed.push(self.socket.read_i32().await?),
            0x1a => self.read_orb().await?,
            0x29 => self.read_effect().await?,
            0x2a => {
                let target = self.socket.read_i32().await?;
                let effect = self.socket.read_u8().await?;
                self.potions.remove(&(target, effect));
            }
            0x2b => self.read_xp().await?,
            0x17 => self.read_object().await?,
            0x28 => self.update_fields().await?,
            0x3c => self.read_blast().await?,
            _ => anyhow::bail!("unexpected packet {id:#x}"),
        }
        Ok(())
    }
    async fn read_bolt(&mut self) -> Result<(i32, [i32; 3])> {
        let id = self.socket.read_i32().await?;
        ensure!(self.socket.read_u8().await? == 1);
        Ok((
            id,
            [
                self.socket.read_i32().await?,
                self.socket.read_i32().await?,
                self.socket.read_i32().await?,
            ],
        ))
    }

    pub(super) async fn bolt(&mut self, pos: [i32; 3]) -> Result<i32> {
        let fixed = pos.map(|v| v * 32);
        loop {
            if let Some(i) = self.lightning.iter().position(|(_, p)| *p == fixed) {
                return Ok(self.lightning.remove(i).0);
            }
            self.packet(0x47).await?;
            let bolt = self.read_bolt().await?;
            self.lightning.push(bolt);
        }
    }

    pub(super) async fn change(&mut self, id: u8) -> Result<()> {
        self.expect_change([9, 4, 8], id, 0).await
    }

    pub(super) async fn expect_change(&mut self, p: [i32; 3], id: u8, meta: u8) -> Result<()> {
        eprintln!("{} expects block ({id}, {meta}) at {p:?}", self.name);
        let actual = self.change_at(p, id).await?;
        assert_eq!(actual, meta, "metadata for {id} at {p:?}");
        Ok(())
    }
    pub(super) fn queued_change(&self, pos: [i32; 3], id: u8) -> bool {
        self.changes.iter().any(|c| c.0 == pos && c.1 == id)
    }
    pub(super) async fn next_block_of_kind(&mut self, id: u8) -> Result<[i32; 3]> {
        loop {
            if let Some(i) = self.changes.iter().position(|v| v.1 == id) {
                return Ok(self.changes.remove(i).0);
            }
            self.packet(0x35).await?;
            let c = self.read_change().await?;
            self.changes.push(c);
        }
    }
    pub(super) async fn change_at(&mut self, p: [i32; 3], id: u8) -> Result<u8> {
        loop {
            if let Some(i) = self.changes.iter().position(|v| v.0 == p && v.1 == id) {
                return Ok(self.changes.remove(i).2);
            }
            self.packet(0x35).await?;
            let c = self.read_change().await?;
            self.changes.push(c);
        }
    }
    async fn read_change(&mut self) -> Result<([i32; 3], u8, u8)> {
        let p = [
            self.socket.read_i32().await?,
            i32::from(self.socket.read_u8().await?),
            self.socket.read_i32().await?,
        ];
        let id = self.socket.read_u8().await?;
        let meta = self.socket.read_u8().await?;
        if let Some(column) = self
            .chunks
            .get_mut(&(p[0].div_euclid(16), p[2].div_euclid(16)))
        {
            column.edits.insert((p[0], p[1] as u8, p[2]), (id, meta));
        }
        Ok((p, id, meta))
    }
    pub(super) fn biome(&self, x: i32, z: i32) -> u8 {
        let c = &self.chunks[&(x.div_euclid(16), z.div_euclid(16))];
        c.data[c.data.len() - 256 + (16 * z.rem_euclid(16) + x.rem_euclid(16)) as usize]
    }
    pub(super) fn at(&self, x: i32, y: u8, z: i32) -> Voxel {
        self.chunks[&(x.div_euclid(16), z.div_euclid(16))].at(x, y, z)
    }
    pub(super) async fn refresh(&mut self) -> Result<()> {
        self.packet(0x33).await?;
        let (key, col) = Column::read(&mut self.socket).await?;
        self.chunks.insert(key, col);
        Ok(())
    }
    pub(super) async fn select(&mut self, id: i16, damage: i16) -> Result<()> {
        self.set_stack(36, id, 1, damage).await
    }
    pub(super) async fn set_stack(&mut self, slot: i16, id: i16, n: i8, damage: i16) -> Result<()> {
        eprintln!("{} Creative slot {slot} -> {n} of {id}:{damage}", self.name);
        let mut bytes = vec![0x6b];
        bytes.extend(slot.to_be_bytes());
        bytes.extend(id.to_be_bytes());
        bytes.push(n as u8);
        bytes.extend(damage.to_be_bytes());
        if tagged(id) {
            bytes.extend((-1i16).to_be_bytes());
        }
        self.socket.write_all(&bytes).await?;
        self.packet(0x67).await?;
        assert_eq!(self.socket.read_u8().await?, 0);
        assert_eq!(self.socket.read_i16().await?, slot);
        assert_eq!(read_stack(&mut self.socket).await?, Some((id, n, damage)));
        if slot == 36 {
            self.hotbar = id;
            self.hotbar_damage = damage;
        }
        Ok(())
    }
    pub(super) async fn use_face(&mut self, x: i32, y: u8, z: i32, face: u8) -> Result<()> {
        eprintln!(
            "{} use face {face} at {x},{y},{z}, held {}",
            self.name, self.hotbar
        );
        let mut packet = vec![15];
        packet.extend(x.to_be_bytes());
        packet.push(y);
        packet.extend(z.to_be_bytes());
        packet.push(face);
        packet.extend(self.hotbar.to_be_bytes());
        if self.hotbar >= 0 {
            packet.push(1);
            packet.extend(self.hotbar_damage.to_be_bytes());
            if tagged(self.hotbar) {
                packet.extend((-1i16).to_be_bytes());
            }
        }
        self.socket.write_all(&packet).await?;
        Ok(())
    }
    pub(super) async fn dig(&mut self, x: i32, y: u8, z: i32) -> Result<()> {
        self.dig_status(x, y, z, 0).await
    }
    pub(super) async fn dig_status(&mut self, x: i32, y: u8, z: i32, status: u8) -> Result<()> {
        let mut packet = vec![14, status];
        packet.extend(x.to_be_bytes());
        packet.push(y);
        packet.extend(z.to_be_bytes());
        packet.push(1);
        self.socket.write_all(&packet).await?;
        Ok(())
    }
}

pub(super) struct Voxel {
    pub id: u16,
    pub meta: u8,
    pub sky: u8,
    pub light: u8,
}
struct Column {
    edits: HashMap<(i32, u8, i32), (u8, u8)>,
    mask: u16,
    add: u16,
    data: Vec<u8>,
}
impl Column {
    async fn read(s: &mut TcpStream) -> Result<((i32, i32), Self)> {
        let key = (s.read_i32().await?, s.read_i32().await?);
        ensure!(s.read_u8().await? == 1);
        let mask = s.read_u16().await?;
        let add = s.read_u16().await?;
        let length = s.read_u32().await?;
        ensure!(length <= 256 * 1024);
        assert_eq!(s.read_i32().await?, 0);
        let mut compressed = vec![0; length as usize];
        s.read_exact(&mut compressed).await?;
        let mut data = Vec::new();
        flate2::read::ZlibDecoder::new(&compressed[..]).read_to_end(&mut data)?;
        assert_eq!(
            data.len(),
            mask.count_ones() as usize * 10240 + add.count_ones() as usize * 2048 + 256
        );
        Ok((
            key,
            Self {
                mask,
                add,
                data,
                edits: HashMap::new(),
            },
        ))
    }
    fn at(&self, x: i32, y: u8, z: i32) -> Voxel {
        let edit = self.edits.get(&(x, y, z)).copied();
        let bit = 1u16 << (y / 16);
        if self.mask & bit == 0 {
            return Voxel {
                id: edit.map_or(0, |(id, _)| id.into()),
                meta: edit.map_or(0, |(_, m)| m),
                sky: 15,
                light: 0,
            };
        }
        let rank = (self.mask & (bit - 1)).count_ones() as usize;
        let n = self.mask.count_ones() as usize;
        let offset =
            y as usize % 16 * 256 + z.rem_euclid(16) as usize * 16 + x.rem_euclid(16) as usize;
        let nib = |base: usize| (self.data[base + offset / 2] >> ((offset % 2) * 4)) & 15;
        let hi = if self.add & bit != 0 {
            nib(n * 10240 + (self.add & (bit - 1)).count_ones() as usize * 2048)
        } else {
            0
        };
        Voxel {
            id: edit.map_or(
                (u16::from(hi) << 8) | u16::from(self.data[rank * 4096 + offset]),
                |(id, _)| id.into(),
            ),
            meta: edit.map_or(nib(4096 * n + rank * 2048), |(_, m)| m),
            light: nib(6144 * n + rank * 2048),
            sky: nib(8192 * n + rank * 2048),
        }
    }
}

impl Peer {
    pub(super) async fn travel(&mut self, pos: [f64; 3], flying: bool) -> Result<()> {
        if flying {
            self.socket.write_all(&[0xca, 1, 1, 1, 1]).await?;
        }
        self.step(pos, !flying).await
    }
    pub(super) async fn step(&mut self, pos: [f64; 3], grounded: bool) -> Result<()> {
        let [x, y, z] = pos;
        let mut p = vec![13];
        for f in [x, y, y + f64::from(1.62_f32), z] {
            p.extend(f.to_be_bytes());
        }
        p.extend([0; 8]);
        p.push(u8::from(grounded));
        self.socket.write_all(&p).await?;
        self.pos = pos;
        Ok(())
    }
    pub(super) async fn chat(&mut self, line: &str) -> Result<()> {
        let mut p = vec![3];
        utf(&mut p, line);
        self.socket.write_all(&p).await?;
        Ok(())
    }

    async fn read_world_effect(&mut self) -> Result<()> {
        let kind = self.socket.read_i32().await?;
        let p = [
            self.socket.read_i32().await?,
            i32::from(self.socket.read_u8().await?),
            self.socket.read_i32().await?,
        ];
        let data = self.socket.read_i32().await?;
        self.effects.push((kind, p, data));
        Ok(())
    }

    async fn read_block_action(&mut self) -> Result<()> {
        let pos = [
            self.socket.read_i32().await?,
            i32::from(self.socket.read_i16().await?),
            self.socket.read_i32().await?,
        ];
        let action = self.socket.read_u8().await?;
        let direction = self.socket.read_u8().await?;
        self.block_actions.push((pos, action, direction));
        Ok(())
    }
    pub(super) async fn block_action(&mut self, pos: [i32; 3], action: u8, dir: u8) -> Result<()> {
        loop {
            if let Some(i) = self
                .block_actions
                .iter()
                .position(|v| *v == (pos, action, dir))
            {
                self.block_actions.remove(i);
                return Ok(());
            }
            self.packet(0x36).await?;
            self.read_block_action().await?;
        }
    }
    pub(super) async fn world_effect(
        &mut self,
        kind: i32,
        data: i32,
        at: Option<[i32; 3]>,
    ) -> Result<[i32; 3]> {
        loop {
            if let Some((_, p, _)) = self
                .effects
                .iter()
                .find(|(k, p, d)| *k == kind && *d == data && at.is_none_or(|target| target == *p))
            {
                return Ok(*p);
            }
            self.packet(0x3d).await?;
            self.read_world_effect().await?;
        }
    }

    pub(super) async fn fence(&mut self) -> Result<()> {
        // A server chat echo orders prior movement and streaming on this connection.
        let mut p = vec![3];
        utf(&mut p, "checkpoint");
        self.socket.write_all(&p).await?;
        loop {
            self.packet(3).await?;
            if text(&mut self.socket).await? == format!("<{}> checkpoint", self.name) {
                return Ok(());
            }
        }
    }
    pub(super) fn loaded(&self, key: (i32, i32)) -> bool {
        self.chunks.contains_key(&key)
    }
}

pub(super) async fn sign(s: &mut TcpStream) -> Result<([i32; 3], [String; 4])> {
    let p = [
        s.read_i32().await?,
        s.read_i16().await?.into(),
        s.read_i32().await?,
    ];
    Ok((
        p,
        [
            text(s).await?,
            text(s).await?,
            text(s).await?,
            text(s).await?,
        ],
    ))
}

pub(super) type Stack = Option<(i16, i8, i16)>;
fn tagged(id: i16) -> bool {
    matches!(id,256..=259|261|267..=279|283..=286|290..=294|298..=317|346|359)
}
pub(super) async fn read_stack(s: &mut TcpStream) -> Result<Stack> {
    Ok(wire_stack(s).await?.0)
}
async fn wire_stack(s: &mut TcpStream) -> Result<(Stack, Option<Vec<u8>>)> {
    let id = s.read_i16().await?;
    if id < 0 {
        return Ok((None, None));
    }
    let n = s.read_i8().await?;
    let damage = s.read_i16().await?;
    let mut tag = None;
    if tagged(id) {
        let size = s.read_i16().await?;
        if size >= 0 {
            let mut payload = vec![0; size as usize];
            s.read_exact(&mut payload).await?;
            tag = Some(payload);
        }
    }
    Ok((Some((id, n, damage)), tag))
}
impl Peer {
    pub(super) async fn read_property(&mut self) -> Result<()> {
        let w = self.socket.read_u8().await?;
        let key = self.socket.read_i16().await?;
        let value = self.socket.read_i16().await?;
        self.properties.insert((w, key), value);
        Ok(())
    }
    async fn read_slot(&mut self, w: u8, slot: i16) -> Result<Stack> {
        let (stack, tag) = wire_stack(&mut self.socket).await?;
        if let Some(tag) = tag {
            self.slot_tags.insert((w, slot), tag);
        } else {
            self.slot_tags.remove(&(w, slot));
        }
        Ok(stack)
    }
    pub(super) async fn click(
        &mut self,
        window: u8,
        slot: i16,
        seq: i16,
        predicted: Stack,
        right: bool,
    ) -> Result<(bool, Vec<Stack>, Stack)> {
        self.click_mode(window, slot, seq, predicted, right, false)
            .await
    }
    pub(super) async fn click_mode(
        &mut self,
        window: u8,
        slot: i16,
        seq: i16,
        predicted: Stack,
        right: bool,
        shift: bool,
    ) -> Result<(bool, Vec<Stack>, Stack)> {
        eprintln!(
            "{} click window {window} slot {slot} transaction {seq}, predicted {predicted:?}, right {right}",
            self.name
        );
        let mut p = vec![0x66, window];
        p.extend(slot.to_be_bytes());
        p.push(u8::from(right));
        p.extend(seq.to_be_bytes());
        p.push(u8::from(shift));
        if let Some((id, n, m)) = predicted {
            p.extend(id.to_be_bytes());
            p.push(n as u8);
            p.extend(m.to_be_bytes());
            if tagged(id) {
                if let Some(tag) = self.slot_tags.get(&(window, slot)) {
                    p.extend((tag.len() as i16).to_be_bytes());
                    p.extend(tag);
                } else {
                    p.extend((-1i16).to_be_bytes());
                }
            }
        } else {
            p.extend((-1i16).to_be_bytes());
        }
        self.socket.write_all(&p).await?;
        self.packet(0x6a).await?;
        assert_eq!(self.socket.read_u8().await?, window);
        assert_eq!(self.socket.read_i16().await?, seq);
        let accepted = self.socket.read_u8().await? != 0;
        self.packet(0x68).await?;
        let contents = self.contents(window).await?;
        self.packet(0x67).await?;
        assert_eq!(self.socket.read_u8().await?, 255);
        assert_eq!(self.socket.read_i16().await?, -1);
        Ok((accepted, contents, self.read_slot(255, -1).await?))
    }
    pub(super) async fn contents(&mut self, window: u8) -> Result<Vec<Stack>> {
        assert_eq!(self.socket.read_u8().await?, window);
        let len = self.socket.read_u16().await?;
        assert!(len < 100);
        let mut items = Vec::new();
        for slot in 0..len {
            items.push(self.read_slot(window, slot as i16).await?);
        }
        Ok(items)
    }
}

impl Peer {
    pub(super) async fn open_container(
        &mut self,
        p: [i32; 3],
        kind: u8,
        size: u8,
    ) -> Result<(u8, Vec<Stack>)> {
        self.use_face(p[0], p[1] as u8, p[2], 1).await?;
        self.packet(0x64).await?;
        let w = self.socket.read_u8().await?;
        assert_eq!(self.socket.read_u8().await?, kind);
        text(&mut self.socket).await?;
        assert_eq!(self.socket.read_u8().await?, size);
        self.packet(0x68).await?;
        Ok((w, self.contents(w).await?))
    }
}

impl Peer {
    async fn read_drop(&mut self) -> Result<DropSpawn> {
        let id = self.socket.read_i32().await?;
        let stack = (
            self.socket.read_i16().await?,
            self.socket.read_i8().await?,
            self.socket.read_i16().await?,
        );
        let pos = [
            self.socket.read_i32().await?,
            self.socket.read_i32().await?,
            self.socket.read_i32().await?,
        ];
        let velocity = [
            self.socket.read_i8().await?,
            self.socket.read_i8().await?,
            self.socket.read_i8().await?,
        ];
        self.drop_velocity.insert(id, velocity);
        self.movement.entry(id).or_insert(pos);
        Ok(DropSpawn { id, stack, pos })
    }
    pub(super) async fn spawned_item(&mut self, stack: (i16, i8, i16)) -> Result<(i32, [i32; 3])> {
        loop {
            if let Some(i) = self.drops.iter().position(|v| v.stack == stack) {
                let found = self.drops.remove(i);
                return Ok((found.id, found.pos));
            }
            self.packet(0x15).await?;
            let found = self.read_drop().await?;
            self.drops.push(found);
        }
    }
    pub(super) fn saw_drop(&self, item: i16) -> bool {
        self.drops.iter().any(|d| d.stack.0 == item)
    }
    pub(super) async fn drop_of_kind(&mut self, id: i16) -> Result<(i32, (i16, i8, i16))> {
        self.drop_in_range(id..=id).await
    }
    pub(super) async fn drop_in_range(
        &mut self,
        ids: std::ops::RangeInclusive<i16>,
    ) -> Result<(i32, (i16, i8, i16))> {
        loop {
            if let Some(i) = self.drops.iter().position(|d| ids.contains(&d.stack.0)) {
                let d = self.drops.remove(i);
                return Ok((d.id, d.stack));
            }
            self.packet(0x15).await?;
            let d = self.read_drop().await?;
            self.drops.push(d);
        }
    }
    pub(super) async fn collected(&mut self, item: i32, actor: i32) -> Result<()> {
        loop {
            if let Some(i) = self.collections.iter().position(|v| *v == (item, actor)) {
                self.collections.remove(i);
                return Ok(());
            }
            self.packet(0x16).await?;
            self.collections
                .push((self.socket.read_i32().await?, self.socket.read_i32().await?));
        }
    }
}

impl Peer {
    pub(super) async fn health(&mut self) -> Result<(i16, i16, f32)> {
        self.packet(8).await?;
        let values = (
            self.socket.read_i16().await?,
            self.socket.read_i16().await?,
            self.socket.read_f32().await?,
        );
        self.vitals = Some(values);
        Ok(values)
    }
    pub(super) async fn use_entity(&mut self, target: i32) -> Result<()> {
        let mut packet = vec![7];
        packet.extend(self.entity.to_be_bytes());
        packet.extend(target.to_be_bytes());
        packet.push(0);
        self.socket.write_all(&packet).await?;
        Ok(())
    }
    pub(super) async fn mounted(&mut self, cart: i32) -> Result<()> {
        while !self.mounts.contains(&(self.entity, cart)) {
            self.packet(0x27).await?;
            self.mounts
                .push((self.socket.read_i32().await?, self.socket.read_i32().await?));
        }
        Ok(())
    }
    pub(super) async fn closed(&mut self, window: u8) -> Result<()> {
        while !self.closed_windows.contains(&window) {
            self.packet(0x65).await?;
            self.closed_windows.push(self.socket.read_u8().await?);
        }
        self.closed_windows.retain(|w| *w != window);
        Ok(())
    }
    pub(super) async fn attack(&mut self, target: i32) -> Result<()> {
        let mut pkt = vec![7];
        pkt.extend(self.entity.to_be_bytes());
        pkt.extend(target.to_be_bytes());
        pkt.push(1);
        self.socket.write_all(&pkt).await?;
        Ok(())
    }
    pub(super) async fn status(&mut self, target: i32, expected: u8) -> Result<()> {
        loop {
            if let Some(i) = self.statuses.iter().position(|v| *v == (target, expected)) {
                self.statuses.remove(i);
                return Ok(());
            }
            self.packet(0x26).await?;
            self.statuses
                .push((self.socket.read_i32().await?, self.socket.read_u8().await?));
        }
    }
}

#[derive(Debug)]
pub(super) struct PeerMob {
    pub id: i32,
    pub kind: u8,
    pub pos: [i32; 3],
    pub meta: HashMap<u8, i32>,
}
impl Peer {
    async fn read_fields(&mut self, id: i32) -> Result<HashMap<u8, i32>> {
        let mut meta = HashMap::new();
        loop {
            let header = self.socket.read_u8().await?;
            if header == 127 {
                break;
            }
            let val = match header >> 5 {
                0 => i32::from(self.socket.read_i8().await?),
                1 => i32::from(self.socket.read_i16().await?),
                2 => self.socket.read_i32().await?,
                4 => {
                    let value = text(&mut self.socket).await?;
                    let length = value.len() as i32;
                    self.text_fields.insert((id, header & 31), value);
                    length
                }
                t => anyhow::bail!("unexpected mob metadata type {t}"),
            };
            meta.insert(header & 31, val);
        }
        Ok(meta)
    }
    async fn update_fields(&mut self) -> Result<()> {
        let id = self.socket.read_i32().await?;
        let fields = self.read_fields(id).await?;
        self.fields.entry(id).or_default().extend(fields);
        Ok(())
    }
    pub(super) async fn field(&mut self, id: i32, index: u8, value: i32) -> Result<()> {
        self.field_matches(id, index, |v| v == value).await
    }
    pub(super) async fn field_matches(
        &mut self,
        id: i32,
        index: u8,
        accept: impl Fn(i32) -> bool,
    ) -> Result<()> {
        while self
            .fields
            .get(&id)
            .and_then(|f| f.get(&index))
            .is_none_or(|v| !accept(*v))
        {
            self.packet(0x28).await?;
            self.update_fields().await?;
        }
        Ok(())
    }
    async fn read_effect(&mut self) -> Result<()> {
        let target = self.socket.read_i32().await?;
        let kind = self.socket.read_u8().await?;
        let strength = self.socket.read_u8().await?;
        let duration = self.socket.read_i16().await?;
        self.potions.insert((target, kind), (strength, duration));
        Ok(())
    }
    pub(super) async fn active_potion(&mut self, kind: u8) -> Result<(u8, i16)> {
        loop {
            if let Some(active) = self.potions.get(&(self.entity, kind)) {
                return Ok(*active);
            }
            self.packet(0x29).await?;
            self.read_effect().await?;
        }
    }
    pub(super) async fn read_orb(&mut self) -> Result<()> {
        let id = self.socket.read_i32().await?;
        let pos = [
            self.socket.read_i32().await?,
            self.socket.read_i32().await?,
            self.socket.read_i32().await?,
        ];
        self.orbs.insert(id, (pos, self.socket.read_i16().await?));
        self.movement.insert(id, pos);
        Ok(())
    }
    pub(super) async fn read_xp(&mut self) -> Result<()> {
        self.experience = Some((
            self.socket.read_f32().await?,
            self.socket.read_i16().await?,
            self.socket.read_i16().await?,
        ));
        Ok(())
    }
    pub(super) async fn read_object(&mut self) -> Result<()> {
        let id = self.socket.read_i32().await?;
        let kind = self.socket.read_u8().await?;
        let mut pos = [0; 3];
        for n in &mut pos {
            *n = self.socket.read_i32().await?;
        }
        let owner = self.socket.read_i32().await?;
        let motion = if owner > 0 {
            Some([
                self.socket.read_i16().await?,
                self.socket.read_i16().await?,
                self.socket.read_i16().await?,
            ])
        } else {
            None
        };
        self.movement.insert(id, pos);
        self.objects.push(WireObject {
            id,
            kind,
            owner,
            pos,
            motion,
        });
        Ok(())
    }
    pub(super) async fn object(&mut self, kind: u8, owner: i32) -> Result<WireObject> {
        loop {
            if let Some(o) = self
                .objects
                .iter()
                .find(|o| o.kind == kind && o.owner == owner)
            {
                return Ok(o.clone());
            }
            self.packet(0x17).await?;
            self.read_object().await?;
        }
    }
    pub(super) async fn object_at(&mut self, kind: u8, pos: [i32; 3]) -> Result<WireObject> {
        loop {
            if let Some(o) = self
                .objects
                .iter()
                .find(|o| o.kind == kind && o.pos == pos && !self.removed.contains(&o.id))
            {
                return Ok(o.clone());
            }
            self.packet(0x17).await?;
            self.read_object().await?;
        }
    }
    async fn read_blast(&mut self) -> Result<()> {
        let mut center = [0.; 3];
        for n in &mut center {
            *n = self.socket.read_f64().await?;
        }
        let radius = self.socket.read_f32().await?;
        let n = self.socket.read_i32().await?;
        ensure!((0..=65536).contains(&n));
        let mut cells = Vec::new();
        for _ in 0..n {
            cells.push([
                self.socket.read_i8().await?,
                self.socket.read_i8().await?,
                self.socket.read_i8().await?,
            ]);
        }
        self.blasts.push(Blast {
            center,
            radius,
            cells,
        });
        Ok(())
    }
    pub(super) async fn blast(&mut self) -> Result<Blast> {
        if self.blasts.is_empty() {
            self.packet(0x3c).await?;
            self.read_blast().await?;
        }
        Ok(self.blasts.remove(0))
    }
    async fn read_mob(&mut self) -> Result<PeerMob> {
        let id = self.socket.read_i32().await?;
        let kind = self.socket.read_u8().await?;
        let pos = [
            self.socket.read_i32().await?,
            self.socket.read_i32().await?,
            self.socket.read_i32().await?,
        ];
        self.read_look(id).await?;
        let head = self.socket.read_u8().await?;
        self.heads.insert(id, head);
        let meta = self.read_fields(id).await?;
        self.fields.insert(id, meta.clone());
        self.movement.insert(id, pos);
        Ok(PeerMob {
            id,
            kind,
            pos,
            meta,
        })
    }
    pub(super) fn queued_mobs(&self) -> &[PeerMob] {
        &self.pigs
    }
    pub(super) async fn mob(&mut self) -> Result<PeerMob> {
        if self.pigs.is_empty() {
            self.packet(0x18).await?;
            let p = self.read_mob().await?;
            self.pigs.push(p);
        }
        Ok(self.pigs.remove(0))
    }
    async fn read_equipment(&mut self) -> Result<()> {
        let id = self.socket.read_i32().await?;
        let slot = self.socket.read_i16().await?;
        let item = self.socket.read_i16().await?;
        let wear = self.socket.read_i16().await?;
        self.equipment.insert((id, slot), (item, wear));
        Ok(())
    }
    pub(super) async fn equipped(&mut self, id: i32, slot: i16, item: (i16, i16)) -> Result<()> {
        while self.equipment.get(&(id, slot)) != Some(&item) {
            self.packet(5).await?;
            self.read_equipment().await?;
        }
        Ok(())
    }
    pub(super) async fn read_velocity(&mut self) -> Result<()> {
        let id = self.socket.read_i32().await?;
        let v = [
            self.socket.read_i16().await?,
            self.socket.read_i16().await?,
            self.socket.read_i16().await?,
        ];
        self.velocities.push((id, v));
        Ok(())
    }
    pub(super) async fn velocity(&mut self, id: i32) -> Result<[i16; 3]> {
        loop {
            if let Some(i) = self.velocities.iter().position(|(target, _)| *target == id) {
                return Ok(self.velocities.remove(i).1);
            }
            self.packet(0x1c).await?;
            self.read_velocity().await?;
        }
    }
    pub(super) async fn mob_position(
        &mut self,
        id: i32,
        ready: impl Fn([i32; 3]) -> bool,
    ) -> Result<[i32; 3]> {
        loop {
            if let Some(&pos) = self.movement.get(&id)
                && ready(pos)
            {
                return Ok(pos);
            }
            // A first sighting can already carry the requested position.
            let packet = self.socket.read_u8().await?;
            self.observe_packet(packet).await?;
        }
    }
    async fn read_look(&mut self, id: i32) -> Result<()> {
        self.looks.insert(
            id,
            [self.socket.read_u8().await?, self.socket.read_u8().await?],
        );
        Ok(())
    }
    async fn read_head(&mut self) -> Result<()> {
        let id = self.socket.read_i32().await?;
        let yaw = self.socket.read_u8().await?;
        self.heads.insert(id, yaw);
        Ok(())
    }
    pub(super) async fn head_toward(&mut self, id: i32, expected: u8) -> Result<u8> {
        loop {
            if let Some(&yaw) = self.heads.get(&id)
                && (yaw.wrapping_sub(expected) as i8).unsigned_abs() <= 20
            {
                return Ok(yaw);
            }
            self.packet(0x23).await?;
            self.read_head().await?;
        }
    }
    pub(super) async fn next_movement(&mut self) -> Result<(u8, i32, [i32; 3])> {
        let packet = self.packet_one_of(&[0x1f, 0x21, 0x22]).await?;
        self.read_movement(packet).await
    }
    async fn read_movement(&mut self, packet: u8) -> Result<(u8, i32, [i32; 3])> {
        let id = self.socket.read_i32().await?;
        let mut pos = [0; 3];
        if packet == 0x22 {
            for n in &mut pos {
                *n = self.socket.read_i32().await?;
            }
        } else {
            pos = *self
                .movement
                .get(&id)
                .context("relative movement before spawn")?;
            for n in &mut pos {
                *n += i32::from(self.socket.read_i8().await?);
            }
        }
        if packet != 0x1f {
            self.read_look(id).await?;
        }
        self.movement.insert(id, pos);
        Ok((packet, id, pos))
    }
    pub(super) async fn east_of(&mut self, id: i32, x: i32) -> Result<()> {
        while !self.movement.get(&id).is_some_and(|p| p[0] >= x) {
            self.next_movement().await?;
        }
        Ok(())
    }
    // Chat orders requests, but a new viewer can receive the chat echo
    // before the first tick that publishes ground entities to that viewer.
    pub(super) async fn expect_drops(
        &mut self,
        kind: i16,
        count: usize,
    ) -> Result<Vec<(i32, i8, [i32; 3])>> {
        while self.drops.iter().filter(|d| d.stack.0 == kind).count() < count {
            self.packet(0x15).await?;
            let drop = self.read_drop().await?;
            self.drops.push(drop);
        }
        let drops = self.observed_drops(kind).await?;
        ensure!(
            drops.len() == count,
            "{} expected {count} drops of {kind}, observed {drops:?}",
            self.name
        );
        Ok(drops)
    }
    pub(super) async fn observed_drops(&mut self, kind: i16) -> Result<Vec<(i32, i8, [i32; 3])>> {
        self.fence().await?;
        let mut found: Vec<_> = self
            .drops
            .iter()
            .filter(|d| d.stack.0 == kind)
            .map(|d| (d.id, d.stack.1, d.pos))
            .collect();
        found.sort_by_key(|d| d.0);
        Ok(found)
    }
}

impl Peer {
    async fn read_bed(&mut self) -> Result<(i32, [i32; 3])> {
        let id = self.socket.read_i32().await?;
        assert_eq!(self.socket.read_u8().await?, 0);
        Ok((
            id,
            [
                self.socket.read_i32().await?,
                i32::from(self.socket.read_u8().await?),
                self.socket.read_i32().await?,
            ],
        ))
    }
    pub(super) async fn sleeping_at(&mut self, id: i32, p: [i32; 3]) -> Result<()> {
        loop {
            if let Some(i) = self.beds.iter().position(|v| *v == (id, p)) {
                self.beds.remove(i);
                return Ok(());
            }
            self.packet(0x11).await?;
            let b = self.read_bed().await?;
            self.beds.push(b);
        }
    }
    pub(super) async fn woke(&mut self, id: i32) -> Result<()> {
        self.animation(id, 3).await
    }
    pub(super) async fn animation(&mut self, id: i32, action: u8) -> Result<()> {
        loop {
            if let Some(i) = self.animations.iter().position(|v| *v == (id, action)) {
                self.animations.remove(i);
                return Ok(());
            }
            self.packet(0x12).await?;
            self.animations
                .push((self.socket.read_i32().await?, self.socket.read_u8().await?));
        }
    }
}

impl Peer {
    pub(super) async fn wait_player(&mut self, entity: i32) -> Result<()> {
        while !self.movement.contains_key(&entity) {
            self.packet(0x14).await?;
            self.observe_packet(0x14).await?;
        }
        Ok(())
    }

    pub(super) async fn wait_destroyed(&mut self, entity: i32) -> Result<()> {
        while !self.removed.contains(&entity) {
            self.packet(0x1d).await?;
            self.removed.push(self.socket.read_i32().await?);
        }
        Ok(())
    }
}

impl Peer {
    pub(super) async fn respawn_header(&mut self) -> Result<()> {
        let expected = if self.mode == 1 { [1, 0, 1, 1] } else { [0; 4] };
        self.packet(0xca).await?;
        let mut fields = [0; 4];
        self.socket.read_exact(&mut fields).await?;
        assert_eq!(fields, expected);
        assert_eq!(self.socket.read_u8().await?, 0xca);
        self.socket.read_exact(&mut fields).await?;
        assert_eq!(fields, expected);
        assert_eq!(self.socket.read_u8().await?, 9);
        self.flying = false;
        Ok(())
    }

    pub(super) async fn arrive(&mut self, dimension: i32, kind: &str) -> Result<()> {
        if self.dimension == 1 && dimension == 0 {
            self.respawn_header().await?;
        } else {
            self.packet(9).await?;
        }
        assert_eq!(self.socket.read_i32().await?, dimension);
        assert_eq!(self.socket.read_u8().await?, self.difficulty);
        assert_eq!(i32::from(self.socket.read_u8().await?), self.mode);
        assert_eq!(self.socket.read_u16().await?, 256);
        assert_eq!(text(&mut self.socket).await?, kind);
        self.chunks.clear();
        self.changes.clear();
        self.signs.clear();
        self.cages.clear();
        self.movement.clear();
        self.objects.clear();
        self.orbs.clear();
        self.pigs.clear();
        self.drops.clear();
        self.fields.clear();
        self.removed.clear();
        self.dimension = dimension;
        self.packet(0x0d).await?;
        let x = self.socket.read_f64().await?;
        let stance = self.socket.read_f64().await?;
        let feet = self.socket.read_f64().await?;
        let z = self.socket.read_f64().await?;
        skip(&mut self.socket, 9).await?;
        assert_eq!(stance, feet + f64::from(1.62_f32));
        assert!(
            self.loaded((
                (x.floor() as i32).div_euclid(16),
                (z.floor() as i32).div_euclid(16)
            )),
            "terrain before camera"
        );
        self.step([x, feet, z], true).await?;
        self.fence().await
    }
}
