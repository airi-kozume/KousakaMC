//! Local moderation tested after authentication, including returns to a saved build.
use super::*;

fn settings(dir: &Path) -> Result<std::path::PathBuf> {
    let mut doc = include_str!("../../server.example.toml").parse::<toml_edit::DocumentMut>()?;
    doc["world"] = toml_edit::value(dir.join("village").to_str().unwrap());
    doc["operators"] = toml_edit::value(["Foreman"].into_iter().collect::<toml_edit::Array>());
    doc["view_distance"] = toml_edit::value(2);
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
