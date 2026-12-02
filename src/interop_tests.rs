//! Independent protocol peer for restart, inventory and multiplayer regressions.
use crate::{
    auth::Provider,
    config::Config,
    server::{Server, serve},
};
use anyhow::{Result, ensure};
use std::{net::SocketAddr, path::Path, sync::Arc, time::Duration};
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
        Self::with_operators(world, &[]).await
    }
    async fn with_operators(world: &Path, operators: &[&str]) -> Result<Self> {
        Self::configured(world, operators, None).await
    }
    async fn configured(
        world: &Path,
        operators: &[&str],
        mode: Option<crate::config::Mode>,
    ) -> Result<Self> {
        let mut cfg: Config = toml::from_str(include_str!("../server.example.toml"))?;
        cfg.game_mode = mode;
        cfg.operators = operators.iter().map(|name| name.to_string()).collect();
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

mod courtyard;
mod peer;
mod survival;
use peer::*;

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
        assert_eq!(a.at(9, 4, 8).id, 20);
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

#[tokio::test]
async fn both_door_halves_and_light_survive_observers_rejoining_and_restart() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut builder = Peer::join(game.addr, "Builder").await?;
        let mut guest = Peer::join(game.addr, "Guest").await?;
        builder.select(324, 0).await?;
        builder.use_face(9, 3, 8, 1).await?;
        for peer in [&mut builder, &mut guest] {
            peer.expect_change([9, 4, 8], 64, 1).await?;
            peer.expect_change([9, 5, 8], 64, 8).await?;
            peer.refresh().await?;
            assert_eq!(peer.at(9, 4, 8).sky, 15);
        }
        guest.use_face(9, 5, 8, 2).await?;
        for peer in [&mut guest, &mut builder] {
            peer.expect_change([9, 4, 8], 64, 5).await?;
            peer.expect_change([9, 5, 8], 64, 8).await?;
        }
        let arriving = Peer::join(game.addr, "Arrival").await?;
        assert_eq!(arriving.at(9, 4, 8).meta, 5);
        assert_eq!(arriving.at(9, 5, 8).id, 64);
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut guest = Peer::join(game.addr, "Guest").await?;
        let mut builder = Peer::join(game.addr, "Builder").await?;
        for p in [&guest, &builder] {
            assert_eq!(
                (p.at(9, 4, 8).id, p.at(9, 4, 8).meta, p.at(9, 5, 8).meta),
                (64, 5, 8)
            );
        }
        guest.use_face(9, 4, 8, 2).await?;
        for p in [&mut guest, &mut builder] {
            p.expect_change([9, 4, 8], 64, 1).await?;
            p.expect_change([9, 5, 8], 64, 8).await?;
        }
        builder.dig(9, 5, 8).await?;
        for p in [&mut guest, &mut builder] {
            p.expect_change([9, 5, 8], 0, 0).await?;
            p.expect_change([9, 4, 8], 0, 0).await?;
            p.refresh().await?;
            assert_eq!(p.at(9, 4, 8).sky, 15);
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn skylight_under_a_roof_and_torch_light_on_first_entry() -> Result<()> {
    timeout(Duration::from_secs(10), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        for y in 4..=6 {
            a.use_face(9, y - 1, 8, 1).await?;
            a.expect_change([9, y.into(), 8], 1, 0).await?;
        }
        a.use_face(9, 6, 8, 5).await?;
        a.expect_change([10, 6, 8], 1, 0).await?;
        a.select(50, 0).await?;
        a.use_face(10, 3, 8, 1).await?;
        a.expect_change([10, 4, 8], 50, 5).await?;
        let b = Peer::join(game.addr, "NewArrival").await?;
        assert_eq!(b.at(10, 5, 8).sky, 14);
        assert_eq!(b.at(10, 4, 8).light, 14);
        assert_eq!(b.at(10, 5, 8).light, 13);
        a.dig(10, 4, 8).await?;
        a.expect_change([10, 4, 8], 0, 0).await?;
        a.refresh().await?;
        assert_eq!(a.at(10, 5, 8).light, 0);
        game.stop().await
    })
    .await?
}

mod house;

#[tokio::test]
async fn lamp_lights_the_other_side_of_a_chunk_boundary() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let game = Running::start(dir.path()).await?;
    let mut a = Peer::join(game.addr, "West").await?;
    let mut b = Peer::join(game.addr, "East").await?;
    a.travel([15.5, 4., 8.5], false).await?;
    b.travel([17.5, 4., 8.5], false).await?;
    a.select(89, 0).await?;
    a.use_face(15, 3, 8, 1).await?;
    for p in [&mut a, &mut b] {
        p.expect_change([15, 4, 8], 89, 0).await?;
        while p.at(16, 4, 8).light != 14 {
            timeout(Duration::from_secs(2), p.refresh()).await??;
        }
    }
    game.stop().await?;
    let game = Running::start(dir.path()).await?;
    let mut a = Peer::join(game.addr, "West").await?;
    assert_eq!(a.at(16, 4, 8).light, 14);
    a.dig(15, 4, 8).await?;
    a.expect_change([15, 4, 8], 0, 0).await?;
    while a.at(16, 4, 8).light != 0 {
        timeout(Duration::from_secs(2), a.refresh()).await??;
    }
    game.stop().await
}

#[tokio::test]
async fn lever_powers_iron_door_across_two_region_files() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let game = Running::start(dir.path()).await?;
    let mut a = Peer::join(game.addr, "Engineer").await?;
    let mut b = Peer::join(game.addr, "Observer").await?;
    a.travel([0.5, 4., 8.5], false).await?;
    b.travel([-0.5, 4., 8.5], false).await?;
    a.select(330, 0).await?;
    a.use_face(-1, 3, 8, 1).await?;
    for p in [&mut a, &mut b] {
        p.expect_change([-1, 4, 8], 71, 1).await?;
        p.expect_change([-1, 5, 8], 71, 8).await?;
    }
    b.select(69, 0).await?;
    b.use_face(0, 3, 8, 1).await?;
    let mount = a.change_at([0, 4, 8], 69).await?;
    assert!(matches!(mount, 5 | 6));
    b.expect_change([0, 4, 8], 69, mount).await?;
    b.use_face(0, 4, 8, 4).await?;
    for p in [&mut a, &mut b] {
        p.expect_change([-1, 4, 8], 71, 5).await?;
        p.expect_change([0, 4, 8], 69, mount | 8).await?;
    }
    game.stop().await?;
    let game = Running::start(dir.path()).await?;
    let mut b = Peer::join(game.addr, "Observer").await?;
    assert_eq!(b.at(-1, 4, 8).meta, 5);
    assert_eq!(b.at(0, 4, 8).meta, mount | 8);
    b.use_face(0, 4, 8, 4).await?;
    b.expect_change([-1, 4, 8], 71, 1).await?;
    b.expect_change([0, 4, 8], 69, mount).await?;
    game.stop().await
}

#[tokio::test]
async fn bed_straddles_region_boundary_and_both_parts_break() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let game = Running::start(dir.path()).await?;
    let mut a = Peer::join(game.addr, "Builder").await?;
    let mut b = Peer::join(game.addr, "Observer").await?;
    a.travel([8.5, 4., 0.5], false).await?;
    a.select(355, 0).await?;
    a.use_face(8, 3, -1, 1).await?;
    for p in [&mut a, &mut b] {
        p.expect_change([8, 4, -1], 26, 0).await?;
        p.expect_change([8, 4, 0], 26, 8).await?;
    }
    game.stop().await?;
    let game = Running::start(dir.path()).await?;
    let mut a = Peer::join(game.addr, "Builder").await?;
    assert_eq!(a.at(8, 4, -1).id, 26);
    assert_eq!(a.at(8, 4, 0).meta, 8);
    a.dig(8, 4, 0).await?;
    a.expect_change([8, 4, -1], 0, 0).await?;
    a.expect_change([8, 4, 0], 0, 0).await?;
    game.stop().await
}

#[tokio::test]
async fn sign_text_observed_and_loaded_from_tile_entity() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let game = Running::start(dir.path()).await?;
    let mut a = Peer::join(game.addr, "Author").await?;
    let mut b = Peer::join(game.addr, "Reader").await?;
    a.select(323, 0).await?;
    a.use_face(9, 3, 8, 1).await?;
    for p in [&mut a, &mut b] {
        p.expect_change([9, 4, 8], 63, 8).await?;
        p.refresh().await?;
        p.packet(0x82).await?;
        sign(&mut p.socket).await?;
    }
    let update = |words: [&str; 4]| {
        let mut out = vec![0x82, 0, 0, 0, 9, 0, 4, 0, 0, 0, 8];
        for word in words {
            utf(&mut out, word);
        }
        out
    };
    let lines = ["Our house", "April 2012", "§aOpen", "Welcome!"];
    a.socket.write_all(&update(lines)).await?;
    for p in [&mut a, &mut b] {
        p.packet(0x82).await?;
        assert_eq!(sign(&mut p.socket).await?.1, lines);
    }
    b.socket.write_all(&update(["Changed", "", "", ""])).await?;
    b.fence().await?;
    game.stop().await?;
    let game = Running::start(dir.path()).await?;
    let p = Peer::join(game.addr, "Reader").await?;
    assert_eq!(p.signs[&[9, 4, 8]], lines);
    game.stop().await
}

#[tokio::test]
async fn craft_species_planks_split_stack_and_correct_stale_click() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let game = Running::start(dir.path()).await?;
    let mut a = Peer::join(game.addr, "Crafter").await?;
    let mut b = Peer::join(game.addr, "Witness").await?;
    a.select(17, 2).await?;
    let log = Some((17, 1, 2));
    let output = Some((5, 4, 2));
    assert_eq!(a.click(0, 36, 1, log, false).await?.2, log);
    let (accepted, items, _) = a.click(0, 1, 2, None, false).await?;
    assert!(accepted);
    assert_eq!(items[0], output);
    assert_eq!(a.click(0, 0, 3, output, false).await?.2, output);
    let (accepted, items, cursor) = a.click(0, 36, 4, None, true).await?;
    assert!(accepted);
    assert_eq!(items[36], Some((5, 1, 2)));
    assert_eq!(cursor, Some((5, 3, 2)));
    let (accepted, _, cursor) = a.click(0, 36, 5, Some((4, 1, 0)), false).await?;
    assert!(!accepted);
    assert_eq!(cursor, Some((5, 3, 2)));
    a.socket.write_all(&[0x6a, 0, 0, 5, 1]).await?;
    assert!(a.click(0, 36, 6, Some((5, 1, 2)), false).await?.0);
    timeout(Duration::from_secs(3), async {
        loop {
            b.packet(5).await?;
            b.socket.read_i32().await?;
            let slot = b.socket.read_i16().await?;
            let id = b.socket.read_i16().await?;
            let damage = b.socket.read_i16().await?;
            if (slot, id, damage) == (0, 5, 2) {
                break;
            }
        }
        Ok::<(), anyhow::Error>(())
    })
    .await??;
    game.stop().await?;
    let game = Running::start(dir.path()).await?;
    let mut a = Peer::join(game.addr, "Crafter").await?;
    assert_eq!(a.click(0, 36, 1, output, false).await?.2, output);
    game.stop().await
}

#[tokio::test]
async fn two_players_trade_through_a_double_chest_without_duplicate_pickup() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Sender").await?;
        let mut b = Peer::join(game.addr, "Receiver").await?;
        a.select(54, 0).await?;
        for x in [9, 10] {
            a.use_face(x, 3, 8, 1).await?;
            for p in [&mut a, &mut b] {
                p.expect_change([x, 4, 8], 54, 2).await?;
            }
        }
        a.select(264, 0).await?;
        let diamond = Some((264, 1, 0));
        let (wa, slots) = a.open_container([9, 4, 8], 0, 54).await?;
        let (wb, _) = b.open_container([10, 4, 8], 0, 54).await?;
        assert_eq!(slots[81], diamond);
        assert_eq!(a.click(wa, 81, 1, diamond, false).await?.2, diamond);
        assert!(a.click(wa, 29, 2, None, false).await?.0);
        loop {
            b.packet(0x68).await?;
            if b.contents(wb).await?[29] == diamond {
                break;
            }
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Sender").await?;
        let mut b = Peer::join(game.addr, "Receiver").await?;
        let (wa, sa) = a.open_container([9, 4, 8], 0, 54).await?;
        let (wb, sb) = b.open_container([10, 4, 8], 0, 54).await?;
        assert_eq!(sa[29], diamond);
        assert_eq!(sb[29], diamond);
        assert_eq!(sa[81], None);
        let (a1, b1) = tokio::try_join!(
            a.click(wa, 29, 1, diamond, false),
            b.click(wb, 29, 1, diamond, false)
        )?;
        assert_ne!(a1.0, b1.0);
        assert_eq!(
            usize::from(a1.2 == diamond) + usize::from(b1.2 == diamond),
            1
        );
        let (winner, w) = if a1.0 { (&mut a, wa) } else { (&mut b, wb) };
        assert!(winner.click(w, 54, 2, None, false).await?.0);
        winner.socket.write_all(&[0x65, w]).await?;
        winner.fence().await?;
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn two_players_fire_a_furnace_and_resume_smelting_after_restart() -> Result<()> {
    timeout(Duration::from_secs(30), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Glazier").await?;
        let mut b = Peer::join(game.addr, "Stoker").await?;
        let pos = [9, 4, 8];
        a.select(61, 0).await?;
        a.use_face(9, 3, 8, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change(pos, 61, 2).await?;
        }
        a.select(12, 0).await?;
        b.select(263, 0).await?;
        let (wa, _) = a.open_container(pos, 2, 3).await?;
        let (wb, _) = b.open_container(pos, 2, 3).await?;
        let sand = Some((12, 1, 0));
        let coal = Some((263, 1, 0));
        let glass = Some((20, 1, 0));
        assert_eq!(a.click(wa, 30, 1, sand, false).await?.2, sand);
        assert!(a.click(wa, 0, 2, None, false).await?.0);
        assert_eq!(b.click(wb, 30, 1, coal, false).await?.2, coal);
        assert!(b.click(wb, 1, 2, None, false).await?.0);
        for peer in [&mut a, &mut b] {
            peer.expect_change(pos, 62, 2).await?;
            loop {
                peer.packet(0x69).await?;
                let _window = peer.socket.read_u8().await?;
                let property = peer.socket.read_i16().await?;
                let value = peer.socket.read_i16().await?;
                if property == 0 && value > 0 {
                    assert!(value < 200);
                    break;
                }
            }
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Glazier").await?;
        let mut b = Peer::join(game.addr, "Stoker").await?;
        for peer in [&a, &b] {
            assert_eq!(
                (
                    peer.at(9, 4, 8).id,
                    peer.at(9, 4, 8).meta,
                    peer.at(10, 4, 8).light
                ),
                (62, 2, 12)
            );
        }
        let (wa, sa) = a.open_container(pos, 2, 3).await?;
        let (wb, sb) = b.open_container(pos, 2, 3).await?;
        assert_eq!(&sa[..3], &[sand, None, None]);
        assert_eq!(&sa[..3], &sb[..3]);
        for (peer, w) in [(&mut a, wa), (&mut b, wb)] {
            loop {
                peer.packet(0x68).await?;
                if peer.contents(w).await?[..3] == [None, None, glass] {
                    break;
                }
            }
        }
        assert_eq!(b.click(wb, 2, 1, glass, false).await?.2, glass);
        let (ok, _, cursor) = b.click(wb, 2, 2, None, false).await?;
        assert!(!ok);
        assert_eq!(cursor, glass);
        loop {
            a.packet(0x68).await?;
            if a.contents(wa).await?[2].is_none() {
                break;
            }
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn local_operator_controls_time_and_disconnects_a_saved_player() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        let game = Running::with_operators(dir.path(), &["foreman"]).await?;
        let mut guest = Peer::join(game.addr, "Builder").await?;
        let mut op = Peer::join(game.addr, "Foreman").await?;
        guest.select(20, 0).await?;
        for cmd in ["/kick Foreman", "/time set 11000", "/stop"] {
            guest.chat(cmd).await?;
            guest.packet(3).await?;
            assert_eq!(text(&mut guest.socket).await?, "Permission denied");
        }
        op.chat("/list").await?;
        op.packet(3).await?;
        assert_eq!(text(&mut op.socket).await?, "2 player(s) online");
        op.packet(3).await?;
        assert_eq!(text(&mut op.socket).await?, "Builder, Foreman");
        op.chat("/time set 12000").await?;
        loop {
            guest.packet(4).await?;
            if guest.socket.read_i64().await? == 12000 {
                break;
            }
        }
        op.chat("/say Closing time").await?;
        guest.packet(3).await?;
        assert_eq!(text(&mut guest.socket).await?, "[Foreman] Closing time");
        op.chat("/kick BUILDER Test complete").await?;
        guest.packet(0xff).await?;
        assert_eq!(text(&mut guest.socket).await?, "Test complete");
        assert_eq!(guest.socket.read(&mut [0]).await?, 0);
        op.chat("/stop").await?;
        game.task.await??;
        let game = Running::start(dir.path()).await?;
        let guest = Peer::join(game.addr, "Builder").await?;
        assert_eq!(guest.hotbar, 20);
        assert!((12000..12100).contains(&guest.initial_time));
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_timed_button_and_two_people_on_one_plate_operate_an_iron_door() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let door = [9, 4, 8];
        let switch = [10, 4, 8];
        let mut a = Peer::join(game.addr, "Electrician").await?;
        let mut b = Peer::join(game.addr, "Visitor").await?;
        a.select(330, 0).await?;
        a.use_face(9, 3, 8, 1).await?;
        for p in [&mut a, &mut b] {
            p.expect_change(door, 71, 1).await?;
            p.expect_change([9, 5, 8], 71, 8).await?;
        }
        a.select(1, 0).await?;
        a.use_face(10, 3, 9, 1).await?;
        for p in [&mut a, &mut b] {
            p.expect_change([10, 4, 9], 1, 0).await?;
        }
        a.select(77, 0).await?;
        a.use_face(10, 4, 9, 2).await?;
        for p in [&mut a, &mut b] {
            p.expect_change(switch, 77, 4).await?;
        }
        b.use_face(10, 4, 8, 2).await?;
        for p in [&mut a, &mut b] {
            p.expect_change(switch, 77, 12).await?;
            p.expect_change(door, 71, 5).await?;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Electrician").await?;
        let mut b = Peer::join(game.addr, "Visitor").await?;
        for p in [&mut a, &mut b] {
            assert_eq!(p.at(10, 4, 8).meta, 12);
            p.expect_change(switch, 77, 4).await?;
            p.expect_change(door, 71, 1).await?;
        }
        b.dig(10, 4, 8).await?;
        for p in [&mut a, &mut b] {
            p.expect_change(switch, 0, 0).await?;
        }
        a.select(70, 0).await?;
        a.use_face(10, 3, 8, 1).await?;
        for p in [&mut a, &mut b] {
            p.expect_change(switch, 70, 0).await?;
        }
        a.travel([10.4, 4.0, 8.5], false).await?;
        for p in [&mut a, &mut b] {
            p.expect_change(switch, 70, 1).await?;
            p.expect_change(door, 71, 5).await?;
        }
        b.travel([10.6, 4.0, 8.5], false).await?;
        b.fence().await?;
        a.travel([7.5, 4.0, 8.5], false).await?;
        tokio::time::sleep(Duration::from_millis(1150)).await;
        let mut guest = Peer::join(game.addr, "Inspector").await?;
        assert_eq!((guest.at(10, 4, 8).meta, guest.at(9, 4, 8).meta), (1, 5));
        b.travel([8.5, 4.0, 8.5], false).await?;
        for p in [&mut a, &mut b, &mut guest] {
            p.expect_change(switch, 70, 0).await?;
            p.expect_change(door, 71, 1).await?;
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn loose_items_survive_restart_and_chest_destruction_and_reach_one_inventory() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut donor = Peer::join(game.addr, "Donor").await?;
        let mut receiver = Peer::join(game.addr, "Carrier").await?;
        receiver.travel([14.5, 4., 8.5], false).await?;
        let diamond = (264, 1, 0);
        donor.select(264, 0).await?;
        donor
            .socket
            .write_all(&[0x0e, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])
            .await?;
        donor.packet(0x67).await?;
        assert_eq!(donor.socket.read_u8().await?, 0);
        assert_eq!(donor.socket.read_i16().await?, 36);
        assert_eq!(donor.socket.read_i16().await?, -1);
        donor.travel([5.5, 4., 8.5], false).await?;
        let first = donor.spawned_item(diamond).await?;
        assert_eq!(receiver.spawned_item(diamond).await?.0, first.0);
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut donor = Peer::join(game.addr, "Donor").await?;
        let mut receiver = Peer::join(game.addr, "Carrier").await?;
        let mut watch = Peer::join(game.addr, "Watcher").await?;
        watch.travel([5.5, 4., 8.5], false).await?;
        let item = donor.spawned_item(diamond).await?;
        assert!(item.1[2] >= first.1[2]);
        assert_eq!(receiver.spawned_item(diamond).await?.0, item.0);
        assert_eq!(watch.spawned_item(diamond).await?.0, item.0);
        tokio::time::sleep(Duration::from_millis(2200)).await;
        watch.fence().await?;
        let landing = watch.movement[&item.0];
        assert_eq!(landing[1], 132);
        receiver
            .travel(
                [landing[0] as f64 / 32., 4., landing[2] as f64 / 32.],
                false,
            )
            .await?;
        let actor = receiver.entity;
        for p in [&mut donor, &mut receiver, &mut watch] {
            p.collected(item.0, actor).await?;
        }
        receiver.packet(0x68).await?;
        assert_eq!(receiver.contents(0).await?[41], Some(diamond));
        receiver.travel([10.5, 4., 9.5], false).await?;
        receiver.select(54, 0).await?;
        receiver.use_face(10, 3, 9, 1).await?;
        for p in [&mut receiver, &mut donor, &mut watch] {
            p.expect_change([10, 4, 9], 54, 2).await?;
        }
        let (w, _) = receiver.open_container([10, 4, 9], 0, 27).await?;
        assert_eq!(
            receiver.click(w, 59, 1, Some(diamond), false).await?.2,
            Some(diamond)
        );
        assert!(receiver.click(w, 0, 2, None, false).await?.0);
        receiver.socket.write_all(&[0x65, w]).await?;
        receiver.dig(10, 4, 9).await?;
        for p in [&mut receiver, &mut donor, &mut watch] {
            p.expect_change([10, 4, 9], 0, 0).await?;
        }
        receiver.travel([14.5, 4., 9.5], false).await?;
        let freed = watch.spawned_item(diamond).await?;
        assert_eq!((freed.1[0], freed.1[2]), (336, 304));
        assert!((132..=136).contains(&freed.1[1]));
        assert_eq!(donor.spawned_item(diamond).await?.0, freed.0);
        assert_eq!(receiver.spawned_item(diamond).await?.0, freed.0);
        donor.travel([10.5, 4., 9.5], false).await?;
        let actor = donor.entity;
        for p in [&mut donor, &mut receiver, &mut watch] {
            p.collected(freed.0, actor).await?;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let donor = Peer::join(game.addr, "Donor").await?;
        assert_eq!(donor.hotbar, 264);
        let mut receiver = Peer::join(game.addr, "Carrier").await?;
        assert!(receiver.click(0, 41, 1, None, false).await?.0);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn survival_players_harvest_craft_and_build_with_finite_stacks() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        let setup = Running::start(dir.path()).await?;
        let mut gardener = Peer::join(setup.addr, "Gardener").await?;
        gardener.select(17, 0).await?;
        gardener.use_face(9, 3, 8, 1).await?;
        gardener.expect_change([9, 4, 8], 17, 0).await?;
        setup.stop().await?;
        let game =
            Running::configured(dir.path(), &[], Some(crate::config::Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Lumberjack").await?;
        let mut b = Peer::join(game.addr, "Carpenter").await?;
        assert_eq!((a.mode, b.mode, a.hotbar, b.hotbar), (0, 0, -1, -1));
        b.travel([13.5, 4., 8.5], false).await?;
        a.socket.write_all(&[0x6b, 0, 36, 0, 20, 64, 0, 0]).await?;
        a.packet(0x67).await?;
        assert_eq!(a.socket.read_u8().await?, 0);
        assert_eq!(a.socket.read_i16().await?, 36);
        assert_eq!(a.socket.read_i16().await?, -1);
        let log = [9, 4, 8];
        for status in [0, 1, 2] {
            a.dig_status(9, 4, 8, status).await?;
        }
        a.expect_change(log, 17, 0).await?;
        for status in [0, 2] {
            a.dig_status(9, 4, 8, status).await?;
        }
        a.expect_change(log, 17, 0).await?;
        a.dig(9, 4, 8).await?;
        tokio::time::sleep(Duration::from_millis(3050)).await;
        a.dig_status(9, 4, 8, 2).await?;
        for p in [&mut a, &mut b] {
            p.expect_change(log, 0, 0).await?;
        }
        let loose = a.spawned_item((17, 1, 0)).await?;
        assert_eq!(b.spawned_item((17, 1, 0)).await?.0, loose.0);
        let owner = a.entity;
        for p in [&mut a, &mut b] {
            p.collected(loose.0, owner).await?;
        }
        a.packet(0x68).await?;
        assert_eq!(a.contents(0).await?[36], Some((17, 1, 0)));
        assert!(a.click(0, 36, 1, Some((17, 1, 0)), false).await?.0);
        assert!(a.click(0, 1, 2, None, false).await?.0);
        assert_eq!(
            a.click(0, 0, 3, Some((5, 4, 0)), false).await?.2,
            Some((5, 4, 0))
        );
        assert!(a.click(0, 36, 4, None, false).await?.0);
        a.hotbar = 5;
        for (y, count) in [(4, 3), (5, 2)] {
            a.use_face(9, y - 1, 9, 1).await?;
            a.packet(0x67).await?;
            assert_eq!(a.socket.read_u8().await?, 0);
            assert_eq!(a.socket.read_i16().await?, 36);
            assert_eq!(a.socket.read_i16().await?, 5);
            assert_eq!(a.socket.read_i8().await?, count);
            assert_eq!(a.socket.read_i16().await?, 0);
            for peer in [&mut a, &mut b] {
                peer.expect_change([9, y.into(), 9], 5, 0).await?;
            }
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Lumberjack").await?;
        let b = Peer::join(game.addr, "Carpenter").await?;
        assert_eq!(a.mode, 0);
        assert_eq!(b.at(9, 5, 9).id, 5);
        assert_eq!(
            a.click(0, 36, 1, Some((5, 2, 0)), false).await?.2,
            Some((5, 2, 0))
        );
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn workbench_players_craft_a_wooden_pick_and_mine_stone() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Toolmaker").await?;
        let mut b = Peer::join(game.addr, "Apprentice").await?;
        let bench = [9, 4, 8];
        for (x, id) in [(9, 58), (10, 1)] {
            a.select(id, 0).await?;
            a.use_face(x, 3, 8, 1).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([x, 4, 8], id as u8, 0).await?;
            }
        }
        a.set_stack(36, 5, 3, 0).await?;
        a.set_stack(37, 280, 2, 0).await?;
        b.select(264, 0).await?;
        let (wa, _) = a.open_container(bench, 1, 9).await?;
        let (wb, _) = b.open_container(bench, 1, 9).await?;
        assert_eq!(
            a.click(wa, 37, 1, Some((5, 3, 0)), false).await?.2,
            Some((5, 3, 0))
        );
        for (seq, slot, right) in [(2, 1, true), (3, 2, true), (4, 3, false)] {
            assert!(a.click(wa, slot, seq, None, right).await?.0);
        }
        assert_eq!(
            a.click(wa, 38, 5, Some((280, 2, 0)), false).await?.2,
            Some((280, 2, 0))
        );
        assert!(a.click(wa, 5, 6, None, true).await?.0);
        let (ok, grid, _) = a.click(wa, 8, 7, None, false).await?;
        let pick = Some((270, 1, 0));
        assert!(ok);
        assert_eq!(grid[0], pick);
        let (ok, grid, _) = b.click(wb, 37, 1, Some((264, 1, 0)), false).await?;
        assert!(ok);
        assert!(grid[..10].iter().all(Option::is_none));
        assert!(b.click(wb, 5, 2, None, false).await?.0);
        assert_eq!(a.click(wa, 0, 8, pick, false).await?.2, pick);
        assert!(a.click(wa, 37, 9, None, false).await?.0);
        b.socket.write_all(&[0x65, wb]).await?;
        a.socket.write_all(&[0x65, wa]).await?;
        let returned = a.spawned_item((264, 1, 0)).await?;
        assert_eq!(b.spawned_item((264, 1, 0)).await?.0, returned.0);
        game.stop().await?;
        let game =
            Running::configured(dir.path(), &[], Some(crate::config::Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Toolmaker").await?;
        let mut b = Peer::join(game.addr, "Inspector").await?;
        assert_eq!(a.hotbar, 270);
        b.travel([14.5, 4., 8.5], false).await?;
        a.travel([10.5, 4., 7.5], false).await?;
        a.dig(10, 4, 8).await?;
        tokio::time::sleep(Duration::from_millis(1250)).await;
        a.dig_status(10, 4, 8, 2).await?;
        a.packet(0x67).await?;
        assert_eq!(a.socket.read_u8().await?, 0);
        assert_eq!(a.socket.read_i16().await?, 36);
        assert_eq!(read_stack(&mut a.socket).await?, Some((270, 1, 1)));
        for peer in [&mut a, &mut b] {
            peer.expect_change([10, 4, 8], 0, 0).await?;
        }
        let rock = a.spawned_item((4, 1, 0)).await?;
        assert_eq!(b.spawned_item((4, 1, 0)).await?.0, rock.0);
        let owner = a.entity;
        for peer in [&mut a, &mut b] {
            peer.collected(rock.0, owner).await?;
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn cutting_and_repairing_a_powered_wire_across_a_chunk_seam() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Wireman").await?;
        let mut b = Peer::join(game.addr, "Inspector").await?;
        a.travel([16.5, 4., 8.5], false).await?;
        b.travel([16.5, 4., 9.5], false).await?;
        a.select(330, 0).await?;
        a.use_face(14, 3, 8, 1).await?;
        for p in [&mut a, &mut b] {
            p.expect_change([14, 4, 8], 71, 1).await?;
            p.expect_change([14, 5, 8], 71, 8).await?;
        }
        a.select(331, 0).await?;
        for x in 15..=17 {
            a.use_face(x, 3, 8, 1).await?;
            for p in [&mut a, &mut b] {
                p.expect_change([x, 4, 8], 55, 0).await?;
            }
        }
        b.select(69, 0).await?;
        b.use_face(18, 3, 8, 1).await?;
        let mount = a.change_at([18, 4, 8], 69).await?;
        b.expect_change([18, 4, 8], 69, mount).await?;
        b.use_face(18, 4, 8, 1).await?;
        for p in [&mut a, &mut b] {
            p.expect_change([18, 4, 8], 69, mount | 8).await?;
            for x in 15..=17 {
                p.expect_change([x, 4, 8], 55, (x - 2) as u8).await?;
            }
            p.expect_change([14, 4, 8], 71, 5).await?;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Wireman").await?;
        let mut b = Peer::join(game.addr, "Inspector").await?;
        for p in [&a, &b] {
            assert_eq!(p.at(14, 4, 8).meta, 5);
            for x in 15..=17 {
                assert_eq!(p.at(x, 4, 8).meta, (x - 2) as u8);
            }
        }
        b.dig(16, 4, 8).await?;
        for p in [&mut a, &mut b] {
            p.expect_change([16, 4, 8], 0, 0).await?;
            p.expect_change([15, 4, 8], 55, 0).await?;
            p.expect_change([14, 4, 8], 71, 1).await?;
        }
        a.select(331, 0).await?;
        a.use_face(16, 3, 8, 1).await?;
        for p in [&mut a, &mut b] {
            p.expect_change([16, 4, 8], 55, 0).await?;
            p.expect_change([16, 4, 8], 55, 14).await?;
            p.expect_change([15, 4, 8], 55, 13).await?;
            p.expect_change([14, 4, 8], 71, 5).await?;
        }
        let guest = Peer::join(game.addr, "LateGuest").await?;
        assert_eq!((guest.at(14, 4, 8).meta, guest.at(16, 4, 8).meta), (5, 14));
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn thrown_stack_crosses_region_in_flight_then_lands_and_is_collected() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut thrower = Peer::join(game.addr, "Pitcher").await?;
        let mut watch = Peer::join(game.addr, "Umpire").await?;
        thrower.travel([8.5, 14., -1.5], true).await?;
        thrower.travel([8.5, 24., -1.5], true).await?;
        watch.travel([12.5, 14., -0.5], true).await?;
        watch.travel([12.5, 24., -0.5], true).await?;
        watch.fence().await?;
        thrower.select(264, 0).await?;
        thrower
            .socket
            .write_all(&[14, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])
            .await?;
        let stack = (264, 1, 0);
        let shot = watch.spawned_item(stack).await?;
        let actor = thrower.spawned_item(stack).await?;
        assert_eq!(shot.0, actor.0);
        for peer in [&watch, &thrower] {
            assert!(peer.drop_velocity[&shot.0][2] > 25);
        }
        assert!((24 * 32..26 * 32).contains(&shot.1[1]));
        game.stop().await?;

        let game = Running::start(dir.path()).await?;
        let mut watch = Peer::join(game.addr, "Umpire").await?;
        let mut thrower = Peer::join(game.addr, "Pitcher").await?;
        let item = watch.spawned_item(stack).await?;
        assert_eq!(item.0, thrower.spawned_item(stack).await?.0);
        assert!(item.1[1] > 20 * 32);
        tokio::time::sleep(Duration::from_millis(4500)).await;
        for peer in [&mut watch, &mut thrower] {
            peer.fence().await?;
        }
        let landing = watch.movement[&item.0];
        assert_eq!(thrower.movement[&item.0], landing);
        assert_eq!(landing[1], 4 * 32 + 4);
        assert!(landing[2] > 0);
        game.stop().await?;

        let game = Running::start(dir.path()).await?;
        let mut watch = Peer::join(game.addr, "Umpire").await?;
        let saved = watch.spawned_item(stack).await?;
        assert_eq!(saved.1, landing);
        assert_eq!(watch.drop_velocity[&saved.0], [0; 3]);
        let mut visitor = Peer::join(game.addr, "Outfielder").await?;
        visitor
            .travel(
                [landing[0] as f64 / 32., 4., landing[2] as f64 / 32.],
                false,
            )
            .await?;
        assert_eq!(visitor.spawned_item(stack).await?, saved);
        let id = visitor.entity;
        watch.collected(saved.0, id).await?;
        visitor.collected(saved.0, id).await?;
        visitor.packet(0x68).await?;
        assert!(visitor.contents(0).await?.contains(&Some(stack)));
        game.stop().await
    })
    .await?
}
