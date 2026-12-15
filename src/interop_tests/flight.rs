//! Only the flying bit is client-controlled, and only in Creative.
use super::*;
use crate::config::Mode;

#[tokio::test]
async fn personal_flight_survives_rejoin_and_restart_without_changing_game_mode() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Pilot").await?;
        let mut b = Peer::join(game.addr, "Observer").await?;
        assert!(!a.flying && !b.flying);
        a.socket.write_all(&[0xca, 1, 1, 1, 1]).await?;
        a.fence().await?;
        let id = a.entity;
        drop(a);
        b.wait_destroyed(id).await?;
        let mut reconnect = Peer::join(game.addr, "Pilot").await?;
        assert!(reconnect.flying);
        reconnect.fence().await?;
        game.stop().await?;

        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Pilot").await?;
        let b = Peer::join(game.addr, "Observer").await?;
        assert!(a.flying && !b.flying);
        a.socket.write_all(&[0xca, 1, 0, 1, 1]).await?;
        a.fence().await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut pilot = Peer::join(game.addr, "Pilot").await?;
        assert!(!pilot.flying);
        // A saved Creative flight request must not survive a mode change.
        pilot.socket.write_all(&[0xca, 1, 1, 1, 1]).await?;
        pilot.fence().await?;
        game.stop().await?;

        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Pilot").await?;
        let mut b = Peer::join(game.addr, "Observer").await?;
        assert!(!a.flying && !b.flying);
        a.socket.write_all(&[0xca, 0, 1, 0, 0]).await?;
        a.fence().await?;
        let id = a.entity;
        drop(a);
        b.wait_destroyed(id).await?;
        let a = Peer::join(game.addr, "Pilot").await?;
        assert_eq!(a.mode, 0);
        assert!(!a.flying);
        game.stop().await
    })
    .await?
}
