use crate::{
    inventory::{Inventory, Item, read_item, slot_packet},
    protocol::{message, put_string, send, string},
    world::{BlockPos, World},
};
use anyhow::{Result, ensure};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite},
    sync::broadcast,
    time::{self, Instant},
};

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct Pose {
    pub pos: [f64; 3],
    pub look: [f32; 2],
}
impl Pose {
    fn correction(&self) -> Vec<u8> {
        let [x, y, z] = self.pos;
        let mut out = vec![0x0d];
        for v in [x, y + 1.62, y, z] {
            out.extend(v.to_be_bytes());
        }
        for v in self.look {
            out.extend(v.to_be_bytes());
        }
        out.push(0);
        out
    }
    fn fixed(&self, out: &mut Vec<u8>) {
        for v in self.pos {
            out.extend(((v * 32.0).floor() as i32).to_be_bytes());
        }
        for v in self.look {
            out.push((v.rem_euclid(360.) * 256. / 360.) as u8);
        }
    }
    fn reaches(&self, p: BlockPos) -> bool {
        let [x, y, z] = self.pos;
        (x - f64::from(p.x) - 0.5).powi(2)
            + (y + 1.62 - f64::from(p.y) - 0.5).powi(2)
            + (z - f64::from(p.z) - 0.5).powi(2)
            <= 36.0
    }
}
struct Avatar {
    name: String,
    pose: Pose,
    moved: bool,
}
impl Avatar {
    fn spawn(&self, id: i32) -> Vec<u8> {
        let mut out = vec![0x14];
        out.extend(id.to_be_bytes());
        put_string(&mut out, &self.name);
        self.pose.fixed(&mut out);
        out.extend([0, 0]);
        out
    }
}
#[derive(Clone)]
struct Event {
    exclude: Option<i32>,
    data: Arc<[u8]>,
}
pub struct Game {
    world: Arc<Mutex<World>>,
    avatars: Mutex<HashMap<i32, Avatar>>,
    events: broadcast::Sender<Event>,
    origin: [i32; 3],
    pub stop: tokio::sync::watch::Sender<bool>,
}
impl Game {
    pub fn new(world: World) -> Self {
        Self {
            origin: world.spawn,
            stop: tokio::sync::watch::channel(false).0,
            world: Arc::new(Mutex::new(world)),
            avatars: Mutex::default(),
            events: broadcast::channel(512).0,
        }
    }
    fn publish(&self, exclude: Option<i32>, data: Vec<u8>) {
        let _ = self.events.send(Event {
            exclude,
            data: data.into(),
        });
    }

    pub fn tick(&self, age: i64) {
        let mut avatars = self.avatars.lock().unwrap();
        for (id, avatar) in avatars.iter_mut() {
            if std::mem::take(&mut avatar.moved) {
                let mut packet = vec![0x22];
                packet.extend(id.to_be_bytes());
                avatar.pose.fixed(&mut packet);
                self.publish(Some(*id), packet);
            }
        }
        if age % 20 == 0 && !avatars.is_empty() {
            let mut packet = vec![4];
            packet.extend(age.to_be_bytes());
            self.publish(None, packet);
        }
    }

    fn valid_pose(&self, pose: &Pose) -> bool {
        let [x, y, z] = pose.pos;
        let x0 = f64::from(self.origin[0].div_euclid(16) * 16);
        let z0 = f64::from(self.origin[2].div_euclid(16) * 16);
        (x0 + 0.3..=x0 + 15.7).contains(&x)
            && (z0 + 0.3..=z0 + 15.7).contains(&z)
            && (0.0..=256.0).contains(&y)
            && pose.look.iter().all(|v| v.is_finite())
    }

    async fn build(
        &self,
        pose: Pose,
        p: BlockPos,
        face: Option<u8>,
        block: (u8, u8),
    ) -> Result<Option<Vec<u8>>> {
        let (material, meta) = block;
        let world = self.world.clone();
        let channel = self.events.clone();
        tokio::task::spawn_blocking(move || {
            let mut world = world.lock().unwrap();
            if !world.contains(p) {
                return Ok(None);
            }
            let target = match face {
                Some(f) => match p.adjacent(f) {
                    Some(t) if world.contains(t) => t,
                    _ => return Ok(None),
                },
                None => p,
            };
            let allowed =
                pose.reaches(p) && (face.is_none() || (world.block(p).0 != 0 && material != 0));
            if allowed && world.edit(target, material, meta)? {
                let _ = channel.send(Event {
                    exclude: None,
                    data: target.packet(material, meta).into(),
                });
                return Ok(None);
            }
            let (id, meta) = world.block(target);
            Ok(Some(target.packet(id as u8, meta)))
        })
        .await?
    }
}

enum Action {
    Echo(i32),
    Chat(String),
    Move(Option<[f64; 3]>, Option<[f32; 2]>),
    Dig(u8, BlockPos),
    Place(BlockPos, u8),
    Select(i16),
    Creative(i16, Option<Item>),
    InventoryClick(u8, i16),
    Exit,
    Ignore,
}
async fn block_pos(r: &mut (impl AsyncRead + Unpin)) -> Result<BlockPos> {
    Ok(BlockPos {
        x: r.read_i32().await?,
        y: r.read_u8().await?,
        z: r.read_i32().await?,
    })
}
async fn action(r: &mut (impl AsyncRead + Unpin)) -> Result<Action> {
    let id = r.read_u8().await?;
    Ok(match id {
        0 => Action::Echo(r.read_i32().await?),
        3 => Action::Chat(string(r, 100).await?),
        0x0a..=0x0d => {
            let pos = if matches!(id, 0x0b | 0x0d) {
                let x = r.read_f64().await?;
                let y = r.read_f64().await?;
                let stance = r.read_f64().await?;
                let z = r.read_f64().await?;
                ensure!(stance.is_finite(), "Invalid stance");
                Some([x, y, z])
            } else {
                None
            };
            let look = if matches!(id, 0x0c | 0x0d) {
                Some([r.read_f32().await?, r.read_f32().await?])
            } else {
                None
            };
            r.read_u8().await?;
            Action::Move(pos, look)
        }
        0x0e => {
            let status = r.read_u8().await?;
            let pos = block_pos(r).await?;
            r.read_u8().await?;
            Action::Dig(status, pos)
        }
        0x0f => {
            let pos = block_pos(r).await?;
            let face = r.read_u8().await?;
            read_item(r).await?;
            Action::Place(pos, face)
        }
        0x10 => Action::Select(r.read_i16().await?),
        0x6b => {
            let slot = r.read_i16().await?;
            Action::Creative(slot, read_item(r).await?)
        }
        0x66 => {
            let window = r.read_u8().await?;
            r.read_i16().await?;
            r.read_u8().await?;
            let seq = r.read_i16().await?;
            r.read_u8().await?;
            read_item(r).await?;
            Action::InventoryClick(window, seq)
        }
        0xfa => {
            string(r, 20).await?;
            let len = r.read_i16().await?;
            ensure!(len >= 0, "Invalid payload length");
            r.read_exact(&mut vec![0; len as usize]).await?;
            Action::Ignore
        }
        0xff => {
            string(r, 256).await?;
            Action::Exit
        }
        _ => {
            let n = match id {
                7 => 9,
                0x12 | 0x13 => 5,
                0x65 => 1,
                0x6a | 0xca => 4,
                0x6c => 2,
                _ => anyhow::bail!("Unsupported play packet {id:#04x}"),
            };
            r.read_exact(&mut [0; 9][..n]).await?;
            Action::Ignore
        }
    })
}
struct Presence<'a> {
    game: &'a Game,
    id: i32,
}
impl Drop for Presence<'_> {
    fn drop(&mut self) {
        let mut avatars = self.game.avatars.lock().unwrap();
        avatars.remove(&self.id);
        let mut out = vec![0x1d];
        out.extend(self.id.to_be_bytes());
        self.game.publish(Some(self.id), out);
    }
}

pub async fn run(
    game: &Arc<Game>,
    id: i32,
    name: &str,
    input: &mut (impl AsyncRead + Unpin),
    out: &mut (impl AsyncWrite + Unpin),
) -> Result<()> {
    let state = game.clone();
    let username = name.to_owned();
    let (init, mut events, mut pose, mut inventory) = tokio::task::spawn_blocking(move || {
        let world = state.world.lock().unwrap();
        let [x, y, z] = state.origin;
        let spawn = Pose {
            pos: [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5],
            look: [0.; 2],
        };
        let (mut pose, inventory) = world
            .player(&username.to_ascii_lowercase())?
            .unwrap_or_else(|| (spawn, Inventory::starter()));
        if !state.valid_pose(&pose) {
            pose = spawn;
        }
        let mut init = vec![6];
        for v in state.origin {
            init.extend(v.to_be_bytes());
        }
        init.extend([0xca, 1, 0, 1, 1]);
        init.extend(world.snapshot()?);
        init.extend(pose.correction());
        init.extend(inventory.packets());
        let mut avatars = state.avatars.lock().unwrap();
        let events = state.events.subscribe();
        for (other, avatar) in avatars.iter() {
            init.extend(avatar.spawn(*other));
        }
        let avatar = Avatar {
            name: username,
            pose,
            moved: false,
        };
        state.publish(Some(id), avatar.spawn(id));
        avatars.insert(id, avatar);
        Ok::<_, anyhow::Error>((init, events, pose, inventory))
    })
    .await??;
    let _presence = Presence { game, id };
    send(out, &init).await?;
    let result = play_loop(
        game,
        id,
        name,
        input,
        out,
        &mut pose,
        &mut inventory,
        &mut events,
    )
    .await;
    let world = game.world.clone();
    let key = name.to_ascii_lowercase();
    tokio::task::spawn_blocking(move || world.lock().unwrap().save_player(&key, &pose, &inventory))
        .await??;
    result
}

#[allow(clippy::too_many_arguments)]
async fn play_loop(
    game: &Game,
    id: i32,
    name: &str,
    input: &mut (impl AsyncRead + Unpin),
    out: &mut (impl AsyncWrite + Unpin),
    pose: &mut Pose,
    inventory: &mut Inventory,
    events: &mut broadcast::Receiver<Event>,
) -> Result<()> {
    let mut stop = game.stop.subscribe();
    let mut selected = 36;
    let mut timer = time::interval_at(
        Instant::now() + Duration::from_secs(10),
        Duration::from_secs(10),
    );
    timer.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
    let mut pending = None;
    let mut counter = 0i32;
    let mut window = Instant::now();
    let mut count = 0;
    loop {
        // Retain the same read future across outbound events, even in the middle of a string.
        let read = action(input);
        tokio::pin!(read);
        let incoming = loop {
            tokio::select! {
                _=async {let _=stop.wait_for(|done|*done).await;} => {send(out,&message(0xff,"Server shutting down")).await?;return Ok(());}
                v=&mut read => break v?,
                e=events.recv()=>{
                    let event=e?;
                    if event.exclude!=Some(id){send(out,&event.data).await?;}
                }
                _=timer.tick()=>{
                    ensure!(pending.is_none(),"Keepalive timed out");
                    counter=counter.wrapping_add(1);pending=Some(counter);
                    let mut packet=vec![0];packet.extend(counter.to_be_bytes());send(out,&packet).await?;
                }
            }
        };
        if window.elapsed() >= Duration::from_secs(1) {
            count = 0;
            window = Instant::now();
        }
        count += 1;
        ensure!(count <= 200, "Too many packets");
        match incoming {
            Action::Exit => break,
            Action::Echo(v) => {
                ensure!(pending == Some(v), "Unexpected keepalive");
                pending = None;
            }
            Action::Chat(s) => {
                if !s.is_empty() && !s.chars().any(char::is_control) {
                    game.publish(None, message(3, &format!("<{name}> {s}")));
                }
            }
            Action::Move(pos, look) if pos.is_some() || look.is_some() => {
                let candidate = Pose {
                    pos: pos.unwrap_or(pose.pos),
                    look: look.unwrap_or(pose.look),
                };
                if game.valid_pose(&candidate) {
                    if candidate.pos != pose.pos || candidate.look != pose.look {
                        *pose = candidate;
                        let mut avatars = game.avatars.lock().unwrap();
                        let avatar = avatars.get_mut(&id).unwrap();
                        avatar.pose = candidate;
                        avatar.moved = true;
                    }
                } else {
                    send(out, &pose.correction()).await?;
                }
            }
            Action::Select(s) => {
                ensure!((0..9).contains(&s), "Invalid hotbar slot");
                selected = 36 + s as usize;
            }
            Action::Creative(s, item) if (1..45).contains(&s) => {
                inventory.slots[s as usize] = item;
                send(out, &slot_packet(s, inventory.slots[s as usize].as_ref())).await?;
            }
            Action::InventoryClick(w, seq) => {
                let mut reject = vec![0x6a, w];
                reject.extend(seq.to_be_bytes());
                reject.push(0);
                reject.extend(inventory.packets());
                send(out, &reject).await?;
            }
            Action::Dig(0 | 2, p) => {
                if let Some(v) = game.build(*pose, p, None, (0, 0)).await? {
                    send(out, &v).await?;
                }
            }
            Action::Place(p, face) if face < 6 => {
                if let Some(v) = game
                    .build(
                        *pose,
                        p,
                        Some(face),
                        inventory.slots[selected]
                            .as_ref()
                            .and_then(Item::block)
                            .unwrap_or((0, 0)),
                    )
                    .await?
                {
                    send(out, &v).await?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}
