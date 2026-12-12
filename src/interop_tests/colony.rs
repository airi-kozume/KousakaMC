use super::{
    environment::{p, supplies},
    *,
};
use crate::{config::Mode, world::World};

async fn chamber(dir: &Path, host: u8, variant: u8, enabled: bool) -> Result<Running> {
    {
        let mut w = World::open_mode(dir, Some(Mode::Creative))?;
        w.fixture_blocks(&[
            (p(16, 4, 8), host, variant),
            (p(15, 4, 7), 20, 0),
            (p(15, 4, 9), 20, 0),
            (p(14, 4, 8), 20, 0),
            (p(15, 5, 8), 20, 0),
        ])?;
        supplies(&w, "keeper", [13.5, 4., 8.5], &[])?;
        supplies(&w, "witness", [18.5, 4., 8.5], &[])?;
    }
    let mut cfg: Config = toml::from_str(include_str!("../../server.example.toml"))?;
    cfg.world = dir.to_owned();
    cfg.view_distance = 2;
    cfg.spawn_protection = 0;
    cfg.spawn_monsters = false;
    cfg.spawn_animals = false;
    cfg.silverfish_blocks = enabled;
    let g = Running::listen(cfg).await?;
    g.state.upgrade().unwrap().seed_colony(394);
    Ok(g)
}

async fn spawn(g: &Running) -> Result<(Peer, Peer, i32)> {
    let mut a = Peer::join(g.addr, "Keeper").await?;
    let mut b = Peer::join(g.addr, "Witness").await?;
    a.select(383, 60).await?;
    a.use_face(15, 3, 8, 1).await?;
    let (m, n) = tokio::try_join!(a.mob(), b.mob())?;
    assert_eq!((m.kind, m.id), (60, n.id));
    Ok((a, b, m.id))
}

#[tokio::test]
async fn silverfish_hide_across_chunk_boundary_and_preserve_their_host_on_restart() -> Result<()> {
    timeout(Duration::from_secs(60), async {
        for (host, variant, data, enabled) in [
            (1, 0, 0, true),
            (4, 0, 1, true),
            (98, 0, 2, true),
            (98, 1, 2, true),
            (5, 0, 0, true),
            (1, 0, 0, false),
        ] {
            let dir = tempfile::tempdir()?;
            let g = chamber(dir.path(), host, variant, enabled).await?;
            let (mut a, mut b, id) = spawn(&g).await?;
            let hides = enabled && host != 5;
            if hides {
                for peer in [&mut a, &mut b] {
                    peer.wait_destroyed(id).await?;
                    peer.expect_change([16, 4, 8], 97, data).await?;
                    assert!(!peer.saw_drop(host.into()));
                }
            } else {
                tokio::time::sleep(Duration::from_millis(1500)).await;
            }
            g.stop().await?;
            let g = Running::start(dir.path()).await?;
            let mut c = Peer::join(g.addr, "Witness").await?;
            let cell = c.at(16, 4, 8);
            if hides {
                assert_eq!((cell.id, cell.meta), (97, data));
            } else {
                assert_eq!(cell.id, u16::from(host));
                assert_eq!(c.mob().await?.kind, 60);
            }
            g.stop().await?;
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn silverfish_wake_a_neighbor_after_a_hit_but_not_while_idle() -> Result<()> {
    timeout(Duration::from_secs(30), async {
        let dir = tempfile::tempdir()?;
        let g = chamber(dir.path(), 97, 1, true).await?;
        let (mut a, mut b, id) = spawn(&g).await?;
        tokio::time::sleep(Duration::from_millis(1350)).await;
        a.fence().await?;
        assert!(!a.queued_change([16, 4, 8], 0));
        let start = tokio::time::Instant::now();
        a.attack(id).await?;
        for peer in [&mut a, &mut b] {
            peer.status(id, 2).await?;
            peer.expect_change([16, 4, 8], 0, 0).await?;
            assert!(!peer.saw_drop(97));
        }
        assert!(start.elapsed() >= Duration::from_millis(700));
        let (m, n) = tokio::try_join!(a.mob(), b.mob())?;
        assert_ne!(m.id, id);
        assert_eq!((m.kind, m.id, m.pos), (60, n.id, [528, 128, 272]));
        g.stop().await?;
        let g = Running::start(dir.path()).await?;
        let mut c = Peer::join(g.addr, "Keeper").await?;
        assert_eq!(c.at(16, 4, 8).id, 0);
        for _ in 0..2 {
            assert_eq!(c.mob().await?.kind, 60);
        }
        g.stop().await
    })
    .await?
}

#[tokio::test]
async fn silverfish_alarm_reaches_ten_blocks_but_not_eleven() -> Result<()> {
    timeout(Duration::from_secs(35), async {
        for (distance, enabled) in [(10, true), (11, true), (10, false)] {
            let dir = tempfile::tempdir()?;
            let g = chamber(dir.path(), 20, 0, enabled).await?;
            let (mut a, mut b, id) = spawn(&g).await?;
            let x = 15 + distance;
            b.travel([22.5, 4., 8.5], false).await?;
            redstone::place(&mut b, 97, [x, 3, 8], 1).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([x, 4, 8], 97, 0).await?;
            }
            a.attack(id).await?;
            for peer in [&mut a, &mut b] {
                peer.status(id, 2).await?;
            }
            let wakes = enabled && distance == 10;
            if wakes {
                for peer in [&mut a, &mut b] {
                    peer.expect_change([x, 4, 8], 0, 0).await?;
                }
                let (m, n) = tokio::try_join!(a.mob(), b.mob())?;
                assert_eq!((m.kind, m.id, m.pos), (60, n.id, [x * 32 + 16, 128, 272]));
            } else {
                tokio::time::sleep(Duration::from_millis(1600)).await;
                for peer in [&mut a, &mut b] {
                    peer.fence().await?;
                    assert!(!peer.queued_change([x, 4, 8], 0));
                }
            }
            g.stop().await?;
            let g = Running::start(dir.path()).await?;
            let c = Peer::join(g.addr, "Witness").await?;
            assert_eq!(c.at(x, 4, 8).id, if wakes { 0 } else { 97 });
            g.stop().await?;
        }
        Ok(())
    })
    .await?
}
