//! A Survival bucket lights a wooden bank across a chunk seam.
use super::*;
use crate::{config::Mode, world::World};
use environment::{aim_bucket, p, supplies};

fn settings(dir: &Path, spread: bool) -> Result<Config> {
    let mut cfg: Config = toml::from_str(include_str!("../../server.example.toml"))?;
    cfg.world = dir.to_owned();
    cfg.view_distance = 2;
    cfg.spawn_animals = false;
    cfg.spawn_monsters = false;
    cfg.spawn_protection = 0;
    cfg.fire_spread = spread;
    Ok(cfg)
}

async fn channel(dir: &Path, spread: bool) -> Result<Running> {
    {
        let mut w = World::open_mode(dir, Some(Mode::Survival))?;
        w.fixture_blocks(&[
            (p(14, 4, 8), 1, 0),
            (p(15, 4, 7), 1, 0),
            (p(15, 4, 9), 1, 0),
            (p(16, 4, 8), 5, 0),
        ])?;
        supplies(&w, "smith", [14.5, 5., 8.5], &[(327, 1, 0)])?;
        supplies(&w, "watcher", [16.5, 4., 11.5], &[])?;
    }
    let game = Running::listen(settings(dir, spread)?).await?;
    let mut a = Peer::join(game.addr, "Smith").await?;
    let mut b = Peer::join(game.addr, "Watcher").await?;
    aim_bucket(&mut a, 55., 327).await?;
    for peer in [&mut a, &mut b] {
        peer.expect_change([15, 4, 8], 10, 0).await?;
    }
    game.stop().await?;
    Running::listen(settings(dir, spread)?).await
}

async fn pour(spread: bool) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let game = channel(dir.path(), spread).await?;
    let mut a = Peer::join(game.addr, "Smith").await?;
    let mut b = Peer::join(game.addr, "Watcher").await?;
    assert_eq!(a.initial_inventory[36], Some((325, 1, 0)));
    for peer in [&mut a, &mut b] {
        if peer.at(15, 4, 8).id != 11 {
            peer.expect_change([15, 4, 8], 11, 0).await?;
        }
    }
    let server = game.state.upgrade().unwrap();
    server.seed_fire(54);
    server.replay_plant_ticks(12562)?;
    if spread {
        for peer in [&mut a, &mut b] {
            peer.expect_change([16, 5, 8], 51, 0).await?;
            peer.fence().await?;
            let fire = peer.at(16, 5, 8);
            assert_eq!((fire.id, fire.meta, fire.light), (51, 0, 15));
            assert_eq!(peer.at(16, 4, 8).id, 5);
        }
        for peer in [&mut a, &mut b] {
            peer.expect_change([16, 4, 8], 0, 0).await?;
            peer.fence().await?;
            assert_eq!(peer.at(16, 5, 8).id, 0);
            peer.expect_change([16, 4, 8], 10, 2).await?;
        }
    } else {
        for seed in 12529..12729 {
            server.replay_plant_ticks(seed)?;
        }
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            assert_eq!(peer.at(16, 5, 8).id, 0);
            assert_eq!(peer.at(16, 4, 8).id, 5);
        }
    }
    drop(server);
    game.stop().await
}

#[tokio::test]
async fn lava_lights_air_above_the_saved_plank_and_fills_the_burned_gap() -> Result<()> {
    timeout(Duration::from_secs(18), pour(true)).await?
}

#[tokio::test]
async fn spread_disabled_preserves_the_wooden_bank_of_a_lava_channel() -> Result<()> {
    timeout(Duration::from_secs(12), pour(false)).await?
}

#[tokio::test]
async fn two_miners_open_a_stone_lid_and_watch_the_wool_above_the_lava_catch() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            let mut blocks = Vec::new();
            for (x, y) in [(7, 6), (11, 8), (15, 7)] {
                blocks.extend([(p(x, 4, 8), 10, 0), (p(x, y, 8), 35, 0)]);
                for face in 2..=5 {
                    blocks.push((p(x, 4, 8).adjacent(face).unwrap(), 1, 0));
                }
            }
            for x in 6..=8 {
                for z in 7..=9 {
                    blocks.push((p(x, 5, z), 1, 0));
                }
            }
            w.fixture_blocks(&blocks)?;
            supplies(&w, "miner", [7.5, 4., 10.5], &[(278, 1, 0)])?;
            supplies(&w, "watcher", [14.5, 4., 10.5], &[])?;
        }
        let game = Running::listen(settings(dir.path(), true)?).await?;
        let mut a = Peer::join(game.addr, "Miner").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        for peer in [&mut a, &mut b] {
            for x in [7, 11, 15] {
                if peer.at(x, 4, 8).id != 11 {
                    peer.expect_change([x, 4, 8], 11, 0).await?;
                }
            }
        }
        let server = game.state.upgrade().unwrap();
        // One recorded random-tick pass per pool, from west to east.
        for seed in [13919, 12551, 13093] {
            server.replay_plant_ticks(seed)?;
        }
        for peer in [&mut a, &mut b] {
            peer.expect_change([15, 6, 8], 51, 0).await?;
            peer.fence().await?;
            assert_eq!(peer.at(11, 7, 8).id, 0);
            assert_eq!(peer.at(11, 8, 8).id, 35);
            assert_eq!(peer.at(7, 5, 8).id, 1);
            assert_eq!(peer.at(7, 6, 8).id, 35);
        }
        environment::held(&mut a, 0, 278, 0).await?;
        a.dig(7, 5, 8).await?;
        tokio::time::sleep(Duration::from_millis(450)).await;
        a.dig_status(7, 5, 8, 2).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([7, 5, 8], 0, 0).await?;
            peer.expect_change([7, 4, 8], 10, 0).await?;
            peer.expect_change([7, 4, 8], 11, 0).await?;
        }
        server.replay_plant_ticks(13919)?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([7, 5, 8], 51, 0).await?;
        }
        drop(server);
        game.stop().await
    })
    .await?
}
