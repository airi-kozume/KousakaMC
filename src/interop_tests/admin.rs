//! Local moderation tested after authentication, including returns to a saved build.
use super::*;

fn settings(dir: &Path) -> Result<std::path::PathBuf> {
    let mut doc = include_str!("../../server.example.toml").parse::<toml_edit::DocumentMut>()?;
    doc["world"] = toml_edit::value(dir.join("village").to_str().unwrap());
    doc["operators"] = toml_edit::value(["Foreman"].into_iter().collect::<toml_edit::Array>());
    doc["view_distance"] = toml_edit::value(2);
    doc["spawn_protection"] = toml_edit::value(0);
    doc["spawn_animals"] = toml_edit::value(false);
    doc["spawn_monsters"] = toml_edit::value(false);
    let path = dir.join("server.toml");
    std::fs::write(&path, format!("# Harbour settings\n{doc}"))?;
    Ok(path)
}

async fn start(path: &Path) -> Result<Running> {
    Running::listen(Config::load(Some(path.to_owned()))?).await
}

async fn reply(peer: &mut Peer, command: &str, want: &str) -> Result<()> {
    peer.chat(command).await?;
    peer.packet(3).await?;
    assert_eq!(text(&mut peer.socket).await?, want, "{command}");
    Ok(())
}

async fn rejected(addr: SocketAddr, name: &str, reason: &str) -> Result<()> {
    let mut stream = TcpStream::connect(addr).await?;
    Peer::identify(&mut stream, addr, name).await?;
    assert_eq!(stream.read_u8().await?, 0xff, "{name} admission");
    assert_eq!(text(&mut stream).await?, reason);
    Ok(())
}

#[tokio::test]
async fn a_banned_builder_returns_to_the_same_glasswork_after_a_pardon() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let path = settings(temp.path())?;
    timeout(Duration::from_secs(22), async {
        let game = start(&path).await?;
        let mut op = Peer::join(game.addr, "Foreman").await?;
        let mut b = Peer::join(game.addr, "Glazier").await?;
        let mut witness = Peer::join(game.addr, "Witness").await?;
        for cmd in [
            "/ban Foreman",
            "/op Glazier",
            "/whitelist on",
            "/ban-ip 127.0.0.1",
        ] {
            reply(&mut b, cmd, "Permission denied").await?;
        }
        b.select(20, 0).await?;
        b.use_face(9, 3, 8, 1).await?;
        witness.expect_change([9, 4, 8], 20, 0).await?;
        reply(&mut op, "/ban GLAZIER", "Banning GLAZIER").await?;
        b.packet(0xff).await?;
        assert_eq!(text(&mut b.socket).await?, "Banned by admin");
        rejected(game.addr, "gLaZiEr", "You are banned from this server!").await?;
        reply(&mut op, "/op witness", "Opping witness").await?;
        reply(&mut witness, "/ban Offline", "Banning Offline").await?;
        game.stop().await?;

        let game = start(&path).await?;
        rejected(game.addr, "Glazier", "You are banned from this server!").await?;
        rejected(game.addr, "OFFLINE", "You are banned from this server!").await?;
        let mut witness = Peer::join(game.addr, "Witness").await?;
        reply(&mut witness, "/pardon glazier", "Pardoning glazier").await?;
        let mut b = Peer::join(game.addr, "GLAZIER").await?;
        assert_eq!(b.hotbar, 20);
        assert_eq!(b.at(9, 4, 8).id, 20);
        b.dig(9, 4, 8).await?;
        witness.expect_change([9, 4, 8], 0, 0).await?;
        let mut op = Peer::join(game.addr, "Foreman").await?;
        reply(&mut op, "/deop witness", "De-opping witness").await?;
        reply(&mut witness, "/pardon Offline", "Permission denied").await?;
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn whitelist_membership_roles_and_ip_admission_follow_independent_restart_rules() -> Result<()>
{
    let temp = tempfile::tempdir()?;
    let path = settings(temp.path())?;
    let denied = "You are not white-listed on this server!";
    let ip_denied = "Your IP address is banned from this server!";
    timeout(Duration::from_secs(22), async {
        let game = start(&path).await?;
        let mut op = Peer::join(game.addr, "Foreman").await?;
        reply(&mut op, "/whitelist add Mason", "Added mason to white-list").await?;
        reply(&mut op, "/whitelist on", "Whitelist on after restart").await?;
        let _visitor = Peer::join(game.addr, "Visitor").await?;
        game.stop().await?;
        let game = start(&path).await?;
        rejected(game.addr, "Visitor", denied).await?;
        let mut op = Peer::join(game.addr, "Foreman").await?;
        let mut mason = Peer::join(game.addr, "Mason").await?;
        reply(
            &mut op,
            "/whitelist remove Mason",
            "Removed mason from white-list",
        )
        .await?;
        mason.select(5, 0).await?;
        mason.use_face(9, 3, 8, 1).await?;
        op.expect_change([9, 4, 8], 5, 0).await?;
        reply(&mut op, "/op Visitor", "Opping Visitor").await?;
        let mut visitor = Peer::join(game.addr, "Visitor").await?;
        reply(&mut visitor, "/ban-ip 127.0.0.1", "Banning ip 127.0.0.1").await?;
        rejected(game.addr, "Newcomer", ip_denied).await?;
        reply(&mut op, "/whitelist off", "Whitelist off after restart").await?;
        game.stop().await?;

        let game = start(&path).await?;
        rejected(game.addr, "Visitor", ip_denied).await?;
        game.state.upgrade().unwrap().console("pardon-ip 127.0.0.1");
        let mut visitor = Peer::join(game.addr, "Visitor").await?;
        let mut mason = Peer::join(game.addr, "Mason").await?;
        assert_eq!(mason.at(9, 4, 8).id, 5);
        reply(&mut visitor, "/deop Visitor", "De-opping Visitor").await?;
        reply(&mut visitor, "/op Visitor", "Permission denied").await?;
        reply(&mut mason, "/whitelist list", "Permission denied").await?;
        assert!(std::fs::read_to_string(&path)?.contains("# Harbour settings"));
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_failed_ban_preserves_the_session_and_reload_only_updates_whitelist_membership()
-> Result<()> {
    let temp = tempfile::tempdir()?;
    let path = settings(temp.path())?;
    let mut doc = std::fs::read_to_string(&path)?.parse::<toml_edit::DocumentMut>()?;
    doc["whitelist_enabled"] = toml_edit::value(true);
    doc["whitelist"] = toml_edit::value(["Witness"].into_iter().collect::<toml_edit::Array>());
    std::fs::write(&path, doc.to_string())?;
    timeout(Duration::from_secs(15), async {
        let game = start(&path).await?;
        let mut op = Peer::join(game.addr, "Foreman").await?;
        let mut witness = Peer::join(game.addr, "Witness").await?;
        let moved = path.with_extension("bak");
        std::fs::rename(&path, &moved)?;
        op.chat("/ban Witness").await?;
        op.packet(3).await?;
        assert!(
            text(&mut op.socket)
                .await?
                .starts_with("Could not apply command:")
        );
        witness.select(20, 0).await?;
        witness.use_face(9, 3, 8, 1).await?;
        op.expect_change([9, 4, 8], 20, 0).await?;
        doc["whitelist"] = toml_edit::value(["Visitor"].into_iter().collect::<toml_edit::Array>());
        doc["operators"] = toml_edit::value(["Visitor"].into_iter().collect::<toml_edit::Array>());
        std::fs::write(&path, doc.to_string())?;
        rejected(
            game.addr,
            "Visitor",
            "You are not white-listed on this server!",
        )
        .await?;
        reply(&mut op, "/whitelist reload", "Reloaded white-list").await?;
        reply(&mut op, "/whitelist list", "White-listed players:").await?;
        op.packet(3).await?;
        assert_eq!(text(&mut op.socket).await?, "visitor");
        let mut visitor = Peer::join(game.addr, "Visitor").await?;
        assert_eq!(visitor.at(9, 4, 8).id, 20);
        reply(&mut visitor, "/ban Foreman", "Permission denied").await?;
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn protected_spawn_uses_the_clicked_square_and_live_operator_status() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let path = settings(temp.path())?;
    let mut doc = std::fs::read_to_string(&path)?.parse::<toml_edit::DocumentMut>()?;
    doc["spawn_protection"] = toml_edit::value(16);
    std::fs::write(&path, doc.to_string())?;
    timeout(Duration::from_secs(20), async {
        let game = start(&path).await?;
        let mut op = Peer::join(game.addr, "Foreman").await?;
        let mut b = Peer::join(game.addr, "Builder").await?;
        for peer in [&mut op, &mut b] {
            peer.select(1, 0).await?;
            for x in [12, 16, 20, 24] {
                peer.travel([x as f64 + 0.5, 4., x as f64 - 1.5], false)
                    .await?;
            }
        }
        let corner = [24, 4, 24];
        b.use_face(24, 3, 24, 1).await?;
        b.expect_change(corner, 0, 0).await?;
        op.fence().await?;
        assert!(!op.queued_change(corner, 1));
        op.use_face(24, 3, 24, 1).await?;
        b.expect_change(corner, 1, 0).await?;
        b.dig(24, 4, 24).await?;
        b.expect_change(corner, 1, 0).await?;
        op.fence().await?;
        assert!(!op.queued_change(corner, 0));

        b.use_face(25, 3, 23, 1).await?;
        op.expect_change([25, 4, 23], 1, 0).await?;
        b.use_face(25, 4, 23, 4).await?;
        op.expect_change([24, 4, 23], 1, 0).await?;
        b.dig(25, 4, 23).await?;
        op.expect_change([25, 4, 23], 0, 0).await?;
        reply(&mut op, "/op Builder", "Opping Builder").await?;
        b.dig(24, 4, 24).await?;
        op.expect_change(corner, 0, 0).await?;
        reply(&mut op, "/deop Builder", "De-opping Builder").await?;
        reply(&mut op, "/deop Foreman", "De-opping Foreman").await?;
        op.dig(24, 4, 23).await?;
        op.expect_change([24, 4, 23], 1, 0).await?;
        game.stop().await?;
        let game = start(&path).await?;
        let late = Peer::join(game.addr, "Builder").await?;
        assert_eq!(late.at(24, 4, 23).id, 1);
        assert_eq!(late.at(24, 4, 24).id, 0);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_demoted_survival_miner_keeps_the_block_and_inventory_at_spawn() -> Result<()> {
    use crate::{config::Mode, world::World};
    let temp = tempfile::tempdir()?;
    let path = settings(temp.path())?;
    let mut cfg = Config::load(Some(path.clone()))?;
    cfg.spawn_protection = 16;
    cfg.game_mode = Some(Mode::Survival);
    let dir = cfg.world.clone();
    {
        let mut w = World::open_mode(&dir, cfg.game_mode)?;
        w.fixture_blocks(&[(environment::p(10, 4, 8), 17, 0)])?;
        environment::supplies(&w, "miner", [8.5, 4., 8.5], &[(20, 2, 0)])?;
    }
    timeout(Duration::from_secs(14), async {
        let game = Running::listen(cfg).await?;
        let mut op = Peer::join(game.addr, "Foreman").await?;
        let mut miner = Peer::join(game.addr, "Miner").await?;
        miner.use_face(9, 3, 8, 1).await?;
        miner.expect_change([9, 4, 8], 0, 0).await?;
        reply(&mut op, "/op Miner", "Opping Miner").await?;
        miner.dig(10, 4, 8).await?;
        miner.dig_status(10, 4, 8, 2).await?;
        // The early finish produces a correction and schedules completion.
        miner.expect_change([10, 4, 8], 17, 0).await?;
        reply(&mut op, "/deop Miner", "De-opping Miner").await?;
        miner.expect_change([10, 4, 8], 17, 0).await?;
        op.fence().await?;
        assert!(!op.queued_change([10, 4, 8], 0));
        assert!(!op.queued_change([9, 4, 8], 20));
        game.stop().await?;
        let w = World::open(&dir)?;
        assert_eq!(
            w.player("miner")?.unwrap().1.slots[36]
                .as_ref()
                .map(|i| (i.id, i.count)),
            Some((20, 2))
        );
        Ok::<_, anyhow::Error>(())
    })
    .await?
}

#[tokio::test]
async fn a_protected_farm_reopens_with_its_melon_stem_and_tuned_bell() -> Result<()> {
    use crate::{config::Mode, world::World};
    use environment::{held, p, supplies};
    let temp = tempfile::tempdir()?;
    let path = settings(temp.path())?;
    let mut doc = std::fs::read_to_string(&path)?.parse::<toml_edit::DocumentMut>()?;
    doc["spawn_protection"] = toml_edit::value(16);
    doc["game_mode"] = toml_edit::value("survival");
    std::fs::write(&path, doc.to_string())?;
    let dir = temp.path().join("village");
    {
        let mut world = World::open_mode(&dir, Some(Mode::Survival))?;
        world.fixture_blocks(&[
            (p(15, 3, 8), 60, 7),
            (p(15, 3, 7), 9, 0),
            (p(16, 3, 8), 5, 0),
        ])?;
        supplies(
            &world,
            "foreman",
            [17.5, 4., 10.5],
            &[(25, 1, 0), (351, 1, 15)],
        )?;
        supplies(&world, "grower", [14.5, 4., 10.5], &[(362, 1, 0)])?;
    }
    timeout(Duration::from_secs(18), async {
        let game = start(&path).await?;
        let mut op = Peer::join(game.addr, "Foreman").await?;
        let mut b = Peer::join(game.addr, "Grower").await?;
        let note = [16, 4, 8];
        let stem = [15, 4, 8];
        op.use_face(16, 3, 8, 1).await?;
        b.expect_change(note, 25, 0).await?;
        b.use_face(15, 3, 8, 1).await?;
        b.expect_change(stem, 0, 0).await?;
        b.use_face(16, 4, 8, 1).await?;
        b.expect_change(note, 25, 0).await?;
        b.dig(16, 4, 8).await?;
        b.expect_change(note, 25, 0).await?;
        op.use_face(16, 4, 8, 1).await?;
        for peer in [&mut op, &mut b] {
            peer.block_action(note, 4, 1).await?;
            assert!(peer.block_actions.is_empty());
        }
        reply(&mut op, "/op Grower", "Opping Grower").await?;
        b.use_face(15, 3, 8, 1).await?;
        for peer in [&mut op, &mut b] {
            peer.expect_change(stem, 105, 0).await?;
        }
        held(&mut op, 1, 351, 15).await?;
        op.use_face(15, 4, 8, 1).await?;
        b.expect_change(stem, 105, 7).await?;
        game.stop().await?;
        let game = start(&path).await?;
        let mut b = Peer::join(game.addr, "Grower").await?;
        let mut c = Peer::join(game.addr, "Visitor").await?;
        assert_eq!(c.at(15, 4, 8).meta, 7);
        assert_eq!(c.at(15, 4, 8).id, 105);
        b.dig(16, 4, 8).await?;
        b.dig_status(16, 4, 8, 1).await?;
        for peer in [&mut b, &mut c] {
            peer.block_action(note, 4, 1).await?;
        }
        game.stop().await?;
        let w = World::open(&dir)?;
        assert!(w.player("grower")?.unwrap().1.slots[36].is_none());
        Ok::<_, anyhow::Error>(())
    })
    .await?
}

#[tokio::test]
async fn public_actions_and_directed_messages_reach_only_the_expected_players() -> Result<()> {
    timeout(Duration::from_secs(25), async {
        let dir = tempfile::tempdir()?;
        let game = start(&settings(dir.path())?).await?;
        let mut a = Peer::join(game.addr, "QA").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        let mut c = Peer::join(game.addr, "Bystander").await?;
        for (line, expected) in [
            ("/me waves", [Some("* Watcher waves"); 3]),
            (
                "/tell qA a secret",
                [Some("§7Watcher whispers a secret"), None, None],
            ),
            (
                "/tell watcher myself",
                [None, Some("§7Watcher whispers myself"), None],
            ),
            (
                "/tell Missing quiet",
                [None, Some("§cThere's no player by that name online."), None],
            ),
            ("/tell QA", [None; 3]),
            ("/TELL QA Hi", [Some("§7Watcher whispers Hi"), None, None]),
            ("/ME nods", [Some("* Watcher nods"); 3]),
            ("/me", [None; 3]),
        ] {
            b.chat(line).await?;
            b.chat("done").await?;
            for (peer, want) in [&mut a, &mut b, &mut c].into_iter().zip(expected) {
                if let Some(want) = want {
                    peer.packet(3).await?;
                    assert_eq!(text(&mut peer.socket).await?, want, "{line}");
                }
                peer.packet(3).await?;
                assert_eq!(text(&mut peer.socket).await?, "<Watcher> done", "{line}");
            }
        }
        game.stop().await
    })
    .await?
}
