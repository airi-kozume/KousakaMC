//! Independent protocol peer for restart, inventory and multiplayer regressions.
use crate::{
    auth::Provider,
    config::Config,
    server::{Server, serve},
};
use anyhow::{Result, ensure};
use std::{io::Read, net::SocketAddr, path::Path, sync::Arc, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::oneshot,
    task::JoinHandle,
    time::timeout,
};

struct Joined;
impl Provider for Joined {
    async fn verify(&self, _: &str, challenge: &str) -> Result<bool> {
        Ok(i64::from_str_radix(challenge, 16).is_ok())
    }
}
struct Running {
    addr: SocketAddr,
    stop: oneshot::Sender<()>,
    task: JoinHandle<Result<()>>,
}
impl Running {
    async fn start(world: &Path) -> Result<Self> {
        let mut cfg: Config = toml::from_str(include_str!("../server.example.toml"))?;
        cfg.world = world.to_owned();
        let state = Arc::new(Server::new(cfg, Joined)?);
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;
        let (stop, rx) = oneshot::channel();
        let task = tokio::spawn(serve(listener, state, async {
            let _ = rx.await;
        }));
        Ok(Self { addr, stop, task })
    }
    async fn stop(self) -> Result<()> {
        self.stop.send(()).unwrap();
        self.task.await?
    }
}

fn utf(out: &mut Vec<u8>, text: &str) {
    out.extend((text.encode_utf16().count() as u16).to_be_bytes());
    for c in text.encode_utf16() {
        out.extend(c.to_be_bytes());
    }
}
async fn text(s: &mut TcpStream) -> Result<String> {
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

struct Peer {
    socket: TcpStream,
    blocks: Vec<u8>,
    hotbar: i16,
    pos: [f64; 3],
}
impl Peer {
    async fn join(addr: SocketAddr, name: &str) -> Result<Self> {
        let mut s = TcpStream::connect(addr).await?;
        let mut handshake = vec![2];
        utf(&mut handshake, &format!("{name};localhost:{}", addr.port()));
        s.write_all(&handshake).await?;
        assert_eq!(s.read_u8().await?, 2);
        assert!(i64::from_str_radix(&text(&mut s).await?, 16).is_ok());
        let mut login = vec![1, 0, 0, 0, 29];
        utf(&mut login, name);
        login.extend([0; 13]);
        s.write_all(&login).await?;
        assert_eq!(s.read_u8().await?, 1);
        s.read_i32().await?;
        assert_eq!(text(&mut s).await?, "");
        assert_eq!(text(&mut s).await?, "flat");
        skip(&mut s, 11).await?;
        assert_eq!(s.read_u8().await?, 6);
        skip(&mut s, 12).await?;
        assert_eq!(s.read_u8().await?, 0xca);
        skip(&mut s, 4).await?;
        assert_eq!(s.read_u8().await?, 0x32);
        skip(&mut s, 9).await?;
        assert_eq!(s.read_u8().await?, 0x33);
        skip(&mut s, 9).await?;
        assert_eq!(s.read_u16().await?, 1);
        assert_eq!(s.read_u16().await?, 0);
        let n = s.read_u32().await?;
        assert!(n < 65536);
        assert_eq!(s.read_i32().await?, 0);
        let mut compressed = vec![0; n as usize];
        s.read_exact(&mut compressed).await?;
        let mut blocks = Vec::new();
        flate2::read::ZlibDecoder::new(&compressed[..]).read_to_end(&mut blocks)?;
        assert_eq!(blocks.len(), 4096 + 3 * 2048 + 256);
        assert_eq!(s.read_u8().await?, 13);
        let x = s.read_f64().await?;
        let stance = s.read_f64().await?;
        let y = s.read_f64().await?;
        let z = s.read_f64().await?;
        assert!((stance - y - 1.62).abs() < 0.001);
        skip(&mut s, 9).await?;
        let mut hotbar = -1;
        for slot in 0..45 {
            assert_eq!(s.read_u8().await?, 0x67);
            assert_eq!(s.read_u8().await?, 0);
            assert_eq!(s.read_i16().await?, slot);
            let item = s.read_i16().await?;
            if item >= 0 {
                skip(&mut s, 3).await?;
            }
            if slot == 36 {
                hotbar = item;
            }
        }
        Ok(Self {
            socket: s,
            blocks,
            hotbar,
            pos: [x, y, z],
        })
    }
    async fn packet(&mut self, expected: u8) -> Result<()> {
        loop {
            let id = self.socket.read_u8().await?;
            if id == expected {
                return Ok(());
            }
            match id {
                4 => skip(&mut self.socket, 8).await?,
                0x14 => {
                    skip(&mut self.socket, 4).await?;
                    text(&mut self.socket).await?;
                    skip(&mut self.socket, 16).await?;
                }
                0x22 => skip(&mut self.socket, 18).await?,
                0x1d => skip(&mut self.socket, 4).await?,
                _ => anyhow::bail!("unexpected packet {id:#x}"),
            }
        }
    }
    async fn change(&mut self, id: u8) -> Result<()> {
        self.packet(0x35).await?;
        assert_eq!(self.socket.read_i32().await?, 9);
        assert_eq!(self.socket.read_u8().await?, 4);
        assert_eq!(self.socket.read_i32().await?, 8);
        assert_eq!(self.socket.read_u8().await?, id);
        assert_eq!(self.socket.read_u8().await?, 0);
        Ok(())
    }
}

#[tokio::test]
async fn creative_glass_visible_to_peer_and_persistent_after_restart() -> Result<()> {
    timeout(Duration::from_secs(8), async {
        let tmp = tempfile::tempdir()?;
        let game = Running::start(tmp.path()).await?;
        let mut a = Peer::join(game.addr, "Alice").await?;
        let mut b = Peer::join(game.addr, "Bob").await?;
        let mut place = vec![0x0f, 0, 0, 0, 9, 3, 0, 0, 0, 8, 1, 0, 20, 64, 0, 0];
        // Select plain glass in the first Creative hotbar slot.
        a.socket.write_all(&[0x6b, 0, 36, 0, 20, 64, 0, 0]).await?;
        a.packet(0x67).await?;
        let mut ack = [0; 8];
        a.socket.read_exact(&mut ack).await?;
        assert_eq!(ack, [0, 0, 36, 0, 20, 64, 0, 0]);
        a.socket.write_all(&place).await?;
        a.change(20).await?;
        b.change(20).await?;
        a.socket
            .write_all(&[14, 0, 0, 0, 0, 9, 4, 0, 0, 0, 8, 1])
            .await?;
        a.change(0).await?;
        b.change(0).await?;
        let mut position = vec![11];
        for f in [9.5_f64, 5., 6.62, 8.5] {
            position.extend(f.to_be_bytes());
        }
        position.push(1);
        position.append(&mut place);
        a.socket.write_all(&position).await?;
        a.change(20).await?;
        b.change(20).await?;
        let mut chat = vec![3];
        utf(&mut chat, "glass house");
        a.socket.write_all(&chat).await?;
        b.packet(3).await?;
        assert_eq!(text(&mut b.socket).await?, "<Alice> glass house");
        game.stop().await?;
        let game = Running::start(tmp.path()).await?;
        let a = Peer::join(game.addr, "Alice").await?;
        assert_eq!(a.blocks[4 * 256 + 8 * 16 + 9], 20);
        assert_eq!(a.hotbar, 20);
        assert_eq!(a.pos, [9.5, 5., 8.5]);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn stalled_and_truncated_login_release_connection() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let game = Running::start(tmp.path()).await?;
    let mut c = TcpStream::connect(game.addr).await?;
    let mut handshake = vec![2];
    utf(&mut handshake, "Alice;host:25565");
    c.write_all(&handshake).await?;
    assert_eq!(c.read_u8().await?, 2);
    text(&mut c).await?;
    c.write_all(&[1, 0]).await?;
    tokio::time::pause();
    tokio::time::advance(Duration::from_secs(31)).await;
    tokio::time::resume();
    assert_eq!(c.read_u8().await?, 255);
    assert_eq!(text(&mut c).await?, "Login timed out");
    let mut c = TcpStream::connect(game.addr).await?;
    c.write_all(&[2, 0, 4, 0, 65]).await?;
    c.shutdown().await?;
    assert_eq!(c.read_u8().await?, 255);
    let _ = Peer::join(game.addr, "Alice").await?;
    game.stop().await
}

#[tokio::test]
async fn keepalive_echo_survives_fragmented_chat_and_missing_echo_expires() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let game = Running::start(tmp.path()).await?;
    let mut a = Peer::join(game.addr, "Alice").await?;
    a.socket.write_all(&[3, 0, 2, 0]).await?;
    tokio::time::pause();
    tokio::time::advance(Duration::from_secs(11)).await;
    tokio::time::resume();
    a.packet(0).await?;
    let n = a.socket.read_i32().await?;
    let mut tail = vec![65, 0, 66, 0];
    tail.extend(n.to_be_bytes());
    a.socket.write_all(&tail).await?;
    a.packet(3).await?;
    assert_eq!(text(&mut a.socket).await?, "<Alice> AB");
    tokio::time::pause();
    tokio::time::advance(Duration::from_secs(10)).await;
    tokio::time::resume();
    a.packet(0).await?;
    a.socket.read_i32().await?;
    tokio::time::pause();
    tokio::time::advance(Duration::from_secs(11)).await;
    tokio::time::resume();
    a.packet(255).await?;
    text(&mut a.socket).await?;
    game.stop().await
}
