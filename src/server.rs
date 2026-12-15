use crate::{
    auth::{self, Provider},
    config::Config,
    protocol::{login, message, send, string},
};
use anyhow::{Result, ensure};
use std::{
    net::IpAddr,
    sync::{
        Arc, Mutex,
        atomic::{AtomicI32, Ordering},
    },
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, BufReader},
    net::{TcpListener, TcpStream},
    sync::Semaphore,
    time::timeout,
};

type Realms = [tokio::sync::OnceCell<Arc<crate::play::Game>>; 2];

pub struct Server<P> {
    pub cfg: Config,
    game: Arc<crate::play::Game>,
    realms: Arc<Realms>,
    provider: P,
    next_id: AtomicI32,
}
impl<P> Server<P> {
    pub fn new(cfg: Config, provider: P) -> Result<Self> {
        let game = crate::play::Game::new(
            crate::world::World::open_generated(
                &cfg.world,
                cfg.game_mode,
                cfg.world_generator,
                cfg.world_seed,
            )?,
            &cfg,
            None,
        );
        use crate::world::Dimension::{End, Nether};
        let realms: Arc<Realms> = Arc::default();
        for ((dimension, path), cell) in [(Nether, "DIM-1"), (End, "DIM1")]
            .into_iter()
            .zip(realms.iter())
        {
            if cfg.world.join(path).join("kousaka-pending").is_dir() {
                let world = crate::world::World::open_realm(&cfg.world, cfg.game_mode, dimension)?;
                let _ = cell.set(crate::play::Game::new(world, &cfg, Some(&game)));
            }
        }
        Ok(Self {
            game,
            realms,
            cfg,
            provider,
            next_id: AtomicI32::new(1),
        })
    }

    #[cfg(test)]
    pub(crate) fn pause_ground_updates(&self, actor: i32) {
        self.game
            .paused_ground_viewer
            .store(actor, std::sync::atomic::Ordering::Relaxed);
    }

    #[cfg(test)]
    pub(crate) fn replay_lava(&self, cells: &[crate::world::BlockPos]) -> Result<()> {
        self.game.replay_lava(cells)
    }

    #[cfg(test)]
    pub(crate) fn seed_lava(&self, seed: u64) {
        self.game.seed_lava(seed);
    }

    #[cfg(test)]
    pub(crate) fn seed_pasture(&self, seed: u64) {
        self.game.seed_pasture(seed);
    }

    #[cfg(test)]
    pub(crate) fn seed_food(&self, seed: u64) {
        self.game.seed_food(seed);
    }
    #[cfg(test)]
    pub(crate) fn seed_equipment_loot(&self, seed: u64) {
        self.game.seed_equipment_loot(seed);
    }
    #[cfg(test)]
    pub(crate) fn piston_tick_budget(&self, ticks: Option<i32>) {
        self.game.piston_tick_budget(ticks);
    }

    #[cfg(test)]
    pub(crate) fn seed_fishing(&self, seed: u64) {
        self.game.seed_fishing(seed);
    }

    #[cfg(test)]
    pub(crate) fn seed_sieges(&self, seed: u64) {
        self.game.seed_sieges(seed);
    }

    #[cfg(test)]
    pub(crate) fn seed_roses(&self, seed: u64) {
        self.game.seed_roses(seed);
    }

    #[cfg(test)]
    pub(crate) fn seed_carry(&self, seed: u64) {
        self.game.seed_carry(seed);
    }

    #[cfg(test)]
    pub(crate) fn seed_colony(&self, seed: u64) {
        self.game.seed_colony(seed);
    }

    #[cfg(test)]
    pub(crate) fn seed_scatter(&self, seed: u64) {
        self.game.seed_scatter(seed);
    }

    #[cfg(test)]
    pub(crate) fn seed_fire(&self, seed: u64) {
        self.game.seed_fire(seed);
    }

    #[cfg(test)]
    pub(crate) fn seed_pets(&self, seed: u64) {
        self.game.seed_pets(seed);
    }

    #[cfg(test)]
    pub(crate) fn replay_winter(&self, ticks: i32, seed: u64) -> Result<()> {
        self.game.replay_winter(ticks, seed)
    }

    #[cfg(test)]
    pub(crate) fn replay_lightning(&self, seed: u64) -> Result<()> {
        self.game.replay_lightning(seed)
    }

    #[cfg(test)]
    pub(crate) fn replay_plant_ticks(&self, seed: u64) -> Result<()> {
        self.game.replay_plant_ticks(seed)
    }

    #[cfg(test)]
    pub(crate) fn replay_hostile_spawns(&self, seed: u64) -> Result<()> {
        self.game.replay_group(seed, true)
    }

    #[cfg(test)]
    pub(crate) fn replay_village_pair(&self, seed: u64) -> Result<bool> {
        self.game.replay_village_pair(seed)
    }
    #[cfg(test)]
    pub(crate) fn replay_guardians(&self, seed: u64) -> Result<bool> {
        self.game.replay_guardians(seed)
    }
    #[cfg(test)]
    pub(crate) fn replay_aquatic(&self, seed: u64) -> Result<()> {
        self.game.replay_aquatic(seed)
    }
    #[cfg(test)]
    pub(crate) fn replay_passive_spawns(&self, seed: u64) -> Result<()> {
        self.game.replay_group(seed, false)
    }

    async fn dimension(
        &self,
        dimension: crate::world::Dimension,
    ) -> Result<Arc<crate::play::Game>> {
        use crate::world::Dimension::*;
        let i = match dimension {
            Overworld => return Ok(self.game.clone()),
            Nether => 0,
            End => 1,
        };
        self.realms[i]
            .get_or_try_init(|| async {
                let path = self.cfg.world.clone();
                let mode = self.cfg.game_mode;
                let world = tokio::task::spawn_blocking(move || {
                    crate::world::World::open_realm(&path, mode, dimension)
                })
                .await??;
                Ok::<_, anyhow::Error>(crate::play::Game::new(world, &self.cfg, Some(&self.game)))
            })
            .await
            .cloned()
    }

    pub fn console(&self, line: &str) {
        for reply in self.game.command(None, line.trim_start_matches('/')) {
            eprintln!("{reply}");
        }
    }

    fn admit(&self, name: &str, ip: IpAddr) -> Result<Admission<'_>, &'static str> {
        self.game
            .access
            .lock()
            .unwrap()
            .admit(name, ip, self.cfg.max_players)?;
        Ok(Admission {
            access: &self.game.access,
            key: name.to_ascii_lowercase(),
        })
    }
}
struct Admission<'a> {
    access: &'a Mutex<crate::access::Access>,
    key: String,
}
impl Drop for Admission<'_> {
    fn drop(&mut self) {
        self.access.lock().unwrap().leave(&self.key);
    }
}

pub async fn serve<P: Provider>(
    listener: TcpListener,
    state: Arc<Server<P>>,
    stop: impl Future<Output = ()>,
) -> Result<()> {
    let limit = Arc::new(Semaphore::new(usize::from(state.cfg.max_players) + 32));
    let mut clients = tokio::task::JoinSet::new();
    let mut clock = tokio::time::interval(Duration::from_millis(50));
    clock.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let (heat, mut batches) = tokio::sync::mpsc::channel::<i64>(1);
    let simulation = state.game.clone();
    let realms = Arc::clone(&state.realms);
    let worker = tokio::task::spawn_blocking(move || {
        let mut previous = 0;
        let mut last_heat = 0;
        while let Some(age) = batches.blocking_recv() {
            let heat = if age - last_heat >= 10 {
                let elapsed = age - last_heat;
                last_heat = age;
                elapsed as u32
            } else {
                0
            };
            simulation.simulate((age - previous) as i32, heat, age);
            for realm in realms.iter().filter_map(|cell| cell.get()) {
                realm.simulate((age - previous) as i32, heat, age);
            }
            previous = age;
        }
    });
    let mut age = 0i64;
    let mut requested = state.game.stop.subscribe();
    tokio::pin!(stop);
    loop {
        let (stream, addr) = tokio::select! {
            _=&mut stop=>break,
            _=requested.wait_for(|v|*v)=>break,
            _=clock.tick()=>{age=age.wrapping_add(1);state.game.tick(age);for realm in state.realms.iter().filter_map(|cell|cell.get()){realm.tick(age);}let _=heat.try_send(age);continue;}
            Some(_)=clients.join_next(),if !clients.is_empty()=>continue,
            res=listener.accept()=>res?,
        };
        let Ok(permit) = limit.clone().try_acquire_owned() else {
            continue;
        };
        let state = state.clone();
        clients.spawn(async move {
            let _permit = permit;
            if let Err(e) = connection(stream, addr.ip(), state).await {
                eprintln!("Connection from {} closed: {e}", addr.ip());
            }
        });
    }
    drop(listener);
    state.game.stop.send_replace(true);
    while clients.join_next().await.is_some() {}
    let _ = heat.send(age).await;
    drop(heat);
    worker.await?;
    let game = state.game.clone();
    let realms = state.realms.clone();
    tokio::task::spawn_blocking(move || {
        for realm in realms.iter().filter_map(|cell| cell.get()) {
            realm.save_time()?;
        }
        game.save_time()
    })
    .await?
}

async fn connection<P: Provider>(
    stream: TcpStream,
    ip: IpAddr,
    state: Arc<Server<P>>,
) -> Result<()> {
    stream.set_nodelay(true)?;
    let (input, mut output) = stream.into_split();
    let mut input = BufReader::new(input);
    let negotiation = async {
        match input.read_u8().await? {
            0xfe => {
                let online = state.game.access.lock().unwrap().count();
                let reply = format!("{}§{}§{}", state.cfg.motd, online, state.cfg.max_players);
                send(&mut output, &message(0xff, &reply)).await?;
                return Ok(None);
            }
            2 => (),
            _ => anyhow::bail!("Expected handshake"),
        }
        let handshake = string(&mut input, 255).await?;
        let name = handshake.split(';').next().unwrap_or("");
        ensure!(crate::access::player_name(name), "Invalid player name");
        let challenge = auth::challenge()?;
        send(&mut output, &message(2, &challenge)).await?;
        ensure!(input.read_u8().await? == 1, "Expected login");
        ensure!(
            input.read_i32().await? == 29,
            "Requires Minecraft 1.2.5 (protocol 29)"
        );
        ensure!(string(&mut input, 16).await? == name, "Login name changed");
        string(&mut input, 16).await?;
        let mut unused = [0; 11];
        input.read_exact(&mut unused).await?;
        match state.provider.verify(name, &challenge).await {
            Ok(true) => Ok(Some(name.to_owned())),
            Ok(false) => anyhow::bail!("Ely.by did not verify this session"),
            Err(_) => anyhow::bail!("Ely.by session service unavailable"),
        }
    };
    let mut stop = state.game.stop.subscribe();
    let negotiation_result = tokio::select! { _=stop.wait_for(|done|*done)=>return Ok(()), result=timeout(Duration::from_secs(30),negotiation)=>result };
    let name = match negotiation_result {
        Ok(Ok(Some(name))) => name,
        Ok(Ok(None)) => return Ok(()),
        Ok(Err(e)) => {
            send(&mut output, &message(0xff, &e.to_string())).await?;
            return Ok(());
        }
        Err(_) => {
            send(&mut output, &message(0xff, "Login timed out")).await?;
            return Ok(());
        }
    };
    let _admission = match state.admit(&name, ip) {
        Ok(slot) => slot,
        Err(reason) => return send(&mut output, &message(0xff, reason)).await,
    };
    let entity = state.next_id.fetch_add(1, Ordering::Relaxed);
    let root_game = state.game.clone();
    let key = name.to_ascii_lowercase();
    let realms = state.realms.clone();
    let saved = tokio::task::spawn_blocking(move || {
        for realm in realms.iter().filter_map(|cell| cell.get()) {
            realm.flush_pending()?;
        }
        root_game.saved_dimension(&key)
    })
    .await??;
    let mut game = state.dimension(saved).await?;
    send(
        &mut output,
        &login(
            entity,
            state.cfg.max_players,
            game.creative,
            game.level_type,
            game.dimension,
            game.difficulty,
        ),
    )
    .await?;
    eprintln!("Verified {name} joined as entity {entity}");
    let result = async {
        let mut arrival = None;
        let mut keepalive = crate::play::Keepalive::default();
        while let Some(transfer) = crate::play::run(
            &game,
            entity,
            &name,
            &mut input,
            &mut output,
            arrival,
            &mut keepalive,
        )
        .await?
        {
            game = state.dimension(transfer.dimension).await?;
            arrival = Some(transfer);
        }
        Ok(())
    }
    .await;
    if result.is_err() {
        let _ = send(&mut output, &message(0xff, "Play session ended")).await;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Session(bool);
    impl Provider for Session {
        async fn verify(&self, name: &str, challenge: &str) -> Result<bool> {
            assert_eq!(name, "Probe");
            assert!(i64::from_str_radix(challenge, 16).is_ok());
            Ok(self.0)
        }
    }

    async fn endpoint(accept: bool) -> (std::net::SocketAddr, tokio::task::JoinHandle<Result<()>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let mut cfg: Config = toml::from_str(include_str!("../server.example.toml")).unwrap();
        let dir = tempfile::tempdir().unwrap();
        cfg.world = dir.path().join("world");
        (
            addr,
            tokio::spawn(async move {
                let _dir = dir;
                serve(
                    listener,
                    Arc::new(Server::new(cfg, Session(accept))?),
                    std::future::pending(),
                )
                .await
            }),
        )
    }

    #[tokio::test]
    async fn fragmented_handshake_and_coalesced_login() {
        for accept in [true, false] {
            let (addr, task) = endpoint(accept).await;
            let mut client = TcpStream::connect(addr).await.unwrap();
            // The second half of the handshake and the complete login share one write.
            let mut bytes = message(2, "Probe;localhost:25565");
            send(&mut client, &bytes[..2]).await.unwrap();
            bytes.drain(..2);
            bytes.extend([1, 0, 0, 0, 29]);
            crate::protocol::put_string(&mut bytes, "Probe");
            bytes.extend([0; 13]);
            send(&mut client, &bytes).await.unwrap();
            assert_eq!(client.read_u8().await.unwrap(), 2);
            let challenge = string(&mut client, 17).await.unwrap();
            assert_ne!(challenge, "-");
            assert_eq!(
                client.read_u8().await.unwrap(),
                if accept { 1 } else { 0xff }
            );
            task.abort();
        }
    }

    #[tokio::test]
    async fn ping_and_reject_bad_version() {
        let (addr, task) = endpoint(false).await;
        let mut c = TcpStream::connect(addr).await.unwrap();
        send(&mut c, &[0xfe]).await.unwrap();
        assert_eq!(c.read_u8().await.unwrap(), 0xff);
        assert_eq!(string(&mut c, 64).await.unwrap(), "KousakaMC§0§20");
        let mut c = TcpStream::connect(addr).await.unwrap();
        send(&mut c, &message(2, "Probe;host:1")).await.unwrap();
        assert_eq!(c.read_u8().await.unwrap(), 2);
        string(&mut c, 17).await.unwrap();
        send(&mut c, &[1, 0, 0, 0, 30]).await.unwrap();
        assert_eq!(c.read_u8().await.unwrap(), 255);
        assert!(string(&mut c, 100).await.unwrap().contains("protocol 29"));
        task.abort();
    }
}
