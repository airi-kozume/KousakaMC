//! Two-player water lily placement, support loss and harvest.
use super::*;
use crate::{config::Mode, world::World};
use environment::{aim_bucket, held, p, supplies};

fn pond(dir: &Path, mode: Mode) -> Result<()> {
    let mut w = World::open_mode(dir, Some(mode))?;
    w.fixture_blocks(&[
        (p(16, 4, 8), 9, 0),
        (p(17, 4, 8), 9, 1),
        (p(16, 4, 7), 79, 0),
    ])?;
    supplies(&w, "picker", [15.5, 4., 8.5], &[(111, 3, 0), (1, 1, 0)])?;
    supplies(&w, "watcher", [13.5, 4., 10.5], &[])
}

async fn settled(a: &mut Peer, x: i32) -> Result<()> {
    // Adjacent flow can immediately wake a settling cell. Check the latest
    // state after a packet fence rather than consuming an older transition.
    loop {
        tokio::time::sleep(Duration::from_millis(80)).await;
        a.fence().await?;
        let tile = a.at(x, 4, 8);
        if tile.id == 9 {
            assert_eq!(tile.meta, (x - 16) as u8);
            return Ok(());
        }
    }
}

#[tokio::test]
async fn lilies_need_source_water_and_drop_when_its_replaced_in_creative() -> Result<()> {
    timeout(Duration::from_secs(16), async {
        let dir = tempfile::tempdir()?;
        pond(dir.path(), Mode::Creative)?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Creative)).await?;
        let mut a = Peer::join(game.addr, "Picker").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        a.select(111, 0).await?;
        a.use_face(16, 3, 9, 1).await?;
        a.use_face(16, 4, 7, 1).await?;

        aim_bucket(&mut a, 18., 111).await?;
        a.fence().await?;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            for (x, y, z) in [(16, 4, 9), (16, 5, 7), (17, 5, 8), (16, 5, 8)] {
                assert_eq!(peer.at(x, y, z).id, 0);
            }
        }
        settled(&mut a, 16).await?;
        a.use_face(16, 4, 8, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([16, 5, 8], 111, 0).await?;
        }
        a.select(325, 0).await?;
        aim_bucket(&mut a, 32., 325).await?;
        a.fence().await?;
        assert_eq!(a.at(16, 5, 8).id, 111);
        a.select(1, 0).await?;
        a.use_face(16, 3, 8, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([16, 4, 8], 1, 0).await?;
            peer.expect_change([16, 5, 8], 0, 0).await?;
            peer.spawned_item((111, 1, 0)).await?;
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn survival_lilies_place_by_aim_persist_and_harvest_on_first_strike() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        pond(dir.path(), Mode::Survival)?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Picker").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        aim_bucket(&mut a, 32., 111).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([16, 5, 8], 111, 0).await?;
        }
        aim_bucket(&mut a, 32., 111).await?;
        a.fence().await?;
        game.stop().await?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Picker").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        assert_eq!(a.initial_inventory[36], Some((111, 2, 0)));
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            assert_eq!(peer.at(16, 5, 8).id, 111);
        }
        held(&mut a, 1, 1, 0).await?;
        a.dig(16, 5, 8).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([16, 5, 8], 0, 0).await?;
            peer.spawned_item((111, 1, 0)).await?;
            assert!(matches!(peer.at(16, 4, 8).id, 8 | 9));
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn protected_water_rejects_aimed_lilies_until_promotion() -> Result<()> {
    timeout(Duration::from_secs(16), async {
        let dir = tempfile::tempdir()?;
        pond(dir.path(), Mode::Creative)?;
        let mut cfg: Config = toml::from_str(include_str!("../../server.example.toml"))?;
        cfg.source = dir.path().join("settings.toml");
        let mut doc =
            include_str!("../../server.example.toml").parse::<toml_edit::DocumentMut>()?;
        doc["operators"] = toml_edit::value(["Watcher"].into_iter().collect::<toml_edit::Array>());
        std::fs::write(&cfg.source, doc.to_string())?;
        cfg.spawn_protection = 16;
        cfg.spawn_animals = false;
        cfg.spawn_monsters = false;
        cfg.view_distance = 2;
        cfg.operators = vec!["Watcher".to_owned()];
        cfg.world = dir.path().to_owned();
        cfg.game_mode = Some(Mode::Creative);
        let game = Running::listen(cfg).await?;
        let mut a = Peer::join(game.addr, "Picker").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        a.select(111, 0).await?;
        aim_bucket(&mut a, 32., 111).await?;
        a.fence().await?;
        b.fence().await?;
        assert_eq!(b.at(16, 5, 8).id, 0);
        b.chat("/op Picker").await?;
        b.packet(3).await?;
        assert_eq!(text(&mut b.socket).await?, "Opping Picker");
        aim_bucket(&mut a, 32., 111).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([16, 5, 8], 111, 0).await?;
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn direct_click_on_settled_shallow_water_lasts_until_a_neighbor_changes() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let dir = tempfile::tempdir()?;
        pond(dir.path(), Mode::Creative)?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Creative)).await?;
        let mut a = Peer::join(game.addr, "Picker").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        a.select(111, 0).await?;
        settled(&mut a, 17).await?;
        a.use_face(17, 4, 8, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([17, 5, 8], 111, 0).await?;
        }
        a.select(1, 0).await?;
        a.use_face(17, 5, 8, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([17, 6, 8], 1, 0).await?;
            peer.expect_change([17, 5, 8], 0, 0).await?;
            peer.spawned_item((111, 1, 0)).await?;
        }
        game.stop().await
    })
    .await?
}
