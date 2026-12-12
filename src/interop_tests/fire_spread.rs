//! Two protocol peers light a hearth and inspect its neighboring chunk.
use super::*;
use crate::{config::Mode, world::World};
use environment::{held, p, supplies};

fn hearth(dir: &Path, target: u8, height: u8) -> Result<()> {
    let mut world = World::open_mode(dir, Some(Mode::Survival))?;
    world.fixture_blocks(&[
        (p(15, 4, 8), 87, 0),
        (p(16, 4, 8), 1, 0),
        (p(16, height, 8), target, 0),
        (p(14, 5, 8), 1, 0),
    ])?;
    supplies(&world, "tender", [15.5, 4., 10.5], &[(259, 1, 0)])?;
    supplies(&world, "watcher", [16.5, 4., 10.5], &[])
}

async fn light(game: &Running, seed: u64) -> Result<(Peer, Peer)> {
    let mut a = Peer::join(game.addr, "Tender").await?;
    let mut b = Peer::join(game.addr, "Watcher").await?;
    game.state.upgrade().unwrap().seed_fire(seed);
    held(&mut a, 0, 259, 0).await?;
    a.use_face(15, 4, 8, 1).await?;
    for peer in [&mut a, &mut b] {
        peer.expect_change([15, 5, 8], 51, 0).await?;
    }
    Ok((a, b))
}

#[tokio::test]
async fn a_saved_hearth_consumes_wool_across_a_chunk_and_both_peers_put_it_out() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        hearth(dir, 35, 5)?;
        let game = Running::start(dir).await?;
        let (_a, _b) = light(&game, 31).await?;
        game.stop().await?;
        let game = Running::start(dir).await?;
        game.state.upgrade().unwrap().seed_fire(31);
        let mut a = Peer::join(game.addr, "Tender").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        for peer in [&mut a, &mut b] {
            assert_eq!(peer.at(16, 5, 8).id, 35);
            peer.expect_change([16, 5, 8], 51, 1).await?;
            peer.fence().await?;
            let fire = peer.at(16, 5, 8);
            assert_eq!((fire.id, fire.meta, fire.light), (51, 1, 15));
            assert_eq!(peer.at(14, 5, 8).id, 1);
        }
        let mut c = Peer::join(game.addr, "Late").await?;
        c.fence().await?;
        assert_eq!(c.at(16, 5, 8).light, 15);
        b.dig(16, 4, 8).await?;
        a.dig(15, 4, 8).await?;
        for peer in [&mut a, &mut b, &mut c] {
            for x in [15, 16] {
                peer.expect_change([x, 5, 8], 0, 0).await?;
            }
            peer.fence().await?;
            assert_eq!(peer.at(16, 5, 8).light, 0);
        }
        game.stop().await?;
        let mut w = World::open(dir)?;
        w.load((1, 0))?;
        assert_eq!(w.block(p(16, 5, 8)), (0, 0));
        assert_eq!(w.block(p(16, 4, 8)), (1, 0));
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn floating_wool_catches_from_below_but_a_higher_control_stays_cold() -> Result<()> {
    timeout(Duration::from_secs(14), async {
        let tmp = tempfile::tempdir()?;
        hearth(tmp.path(), 35, 10)?;
        World::open(tmp.path())?.fixture_blocks(&[(p(14, 11, 8), 35, 0)])?;
        let game = Running::start(tmp.path()).await?;
        let (mut a, mut b) = light(&game, 6).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([16, 9, 8], 51, 1).await?;
            peer.fence().await?;
            assert_eq!(peer.at(16, 9, 8).light, 15);
            assert_eq!(peer.at(16, 10, 8).id, 35);
            assert_eq!(peer.at(14, 10, 8).id, 0);
            assert_eq!(peer.at(14, 11, 8).id, 35);
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn rain_stops_the_stone_fire_but_netherrack_still_consumes_touching_wool() -> Result<()> {
    timeout(Duration::from_secs(17), async {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        hearth(dir, 35, 5)?;
        weather::prepare(dir, false, 6000)?;
        let mut w = World::open(dir)?;
        for x in 0..=1 {
            w.fixture_biome((x, 0), 1)?;
        }
        w.fixture_blocks(&[
            (p(15, 4, 12), 1, 0),
            (p(16, 4, 12), 1, 0),
            (p(16, 5, 12), 5, 0),
        ])?;
        drop(w);
        let game = Running::start(dir).await?;
        let (mut a, mut b) = light(&game, 31).await?;
        a.hotbar_damage += 1;
        a.use_face(15, 4, 12, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([15, 5, 12], 51, 0).await?;
            peer.expect_change([15, 5, 12], 0, 0).await?;
            peer.expect_change([16, 5, 8], 0, 0).await?;
            peer.fence().await?;
            assert_eq!(peer.at(16, 5, 12).id, 5);
            assert_eq!(peer.at(15, 5, 8).id, 51);
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_hearth_primes_tnt_and_both_players_see_one_explosion() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let tmp = tempfile::tempdir()?;
        hearth(tmp.path(), 46, 5)?;
        let game = Running::start(tmp.path()).await?;
        let (mut a, mut b) = light(&game, 31).await?;
        let charge = a.object_at(50, [528, 176, 272]).await?;
        assert_eq!(b.object(50, 0).await?, charge);
        a.travel([8.5, 4., 14.5], false).await?;
        b.travel([22.5, 4., 14.5], false).await?;
        let blast = a.blast().await?;
        assert_eq!(b.blast().await?, blast);
        assert_eq!(blast.radius, 4.);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn omitted_spread_setting_protects_existing_wooden_builds() -> Result<()> {
    timeout(Duration::from_secs(14), async {
        let tmp = tempfile::tempdir()?;
        hearth(tmp.path(), 5, 5)?;
        let settings = include_str!("../../server.example.toml")
            .replace("fire_spread = true", "")
            .replace("spawn_protection = 16", "");
        let mut cfg: Config = toml::from_str(&settings)?;
        assert!(!cfg.fire_spread);
        assert_eq!(cfg.spawn_protection, 0);
        cfg.world = tmp.path().to_owned();
        cfg.view_distance = 2;
        cfg.spawn_animals = false;
        cfg.spawn_monsters = false;
        let game = Running::listen(cfg).await?;
        let (mut a, mut b) = light(&game, 31).await?;
        tokio::time::sleep(Duration::from_millis(2500)).await;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            assert_eq!(peer.at(15, 5, 8).id, 51);
            assert_eq!(peer.at(16, 5, 8).id, 5);
        }
        game.stop().await
    })
    .await?
}

#[test]
fn first_moderation_save_keeps_implicit_fire_protection() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut cfg: Config = toml::from_str(&Config::implicit_settings()?)?;
    assert!(!cfg.fire_spread);
    cfg.source = dir.path().join("server.toml");
    cfg.using_defaults = true;
    let mut access = crate::access::Access::new(&cfg);
    access.command(None, "op", "Tender").unwrap();
    let saved = Config::load(Some(cfg.source))?;
    assert!(saved.operators.iter().any(|name| name == "tender"));
    assert!(!saved.fire_spread);
    Ok(())
}

#[tokio::test]
async fn flames_consume_wool_but_leave_the_crop_row_intact() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        for fruit in [86, 103] {
            let tmp = tempfile::tempdir()?;
            let dir = tmp.path();
            hearth(dir, 35, 5)?;
            World::open(dir)?.fixture_blocks(&[
                (p(15, 4, 7), 60, 0),
                (p(15, 5, 7), 104, 7),
                (p(15, 4, 9), 60, 0),
                (p(15, 5, 9), 105, 7),
                (p(14, 5, 8), fruit, 0),
            ])?;
            let game = Running::start(dir).await?;
            let (mut a, mut b) = light(&game, 31).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([16, 5, 8], 51, 1).await?;
                peer.fence().await?;
                for (x, z, id, stage) in [
                    (15, 7, 104, 7),
                    (15, 9, 105, 7),
                    (14, 8, u16::from(fruit), 0),
                ] {
                    let cell = peer.at(x, 5, z);
                    assert_eq!((cell.id, cell.meta), (id, stage));
                }
            }
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn flame_ages_arrive_in_late_snapshots_and_native_saves_without_live_age_packets()
-> Result<()> {
    timeout(Duration::from_secs(17), async {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        {
            let mut w = World::open_mode(dir, Some(Mode::Survival))?;
            w.fixture_blocks(&[(p(10, 4, 8), 87, 0), (p(12, 4, 8), 1, 0)])?;
            supplies(&w, "tender", [10.5, 4., 10.5], &[(259, 1, 0)])?;
            supplies(&w, "watcher", [12.5, 4., 10.5], &[])?;
        }
        let game = Running::start(dir).await?;
        let mut a = Peer::join(game.addr, "Tender").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        held(&mut a, 0, 259, 0).await?;
        game.state.upgrade().unwrap().seed_fire(12);
        for x in [10, 12] {
            a.use_face(x, 4, 8, 1).await?;
            a.hotbar_damage += 1;
            for peer in [&mut a, &mut b] {
                peer.expect_change([x, 5, 8], 51, 0).await?;
            }
        }
        tokio::time::sleep(Duration::from_millis(2170)).await;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            for x in [10, 12] {
                assert!(!peer.queued_change([x, 5, 8], 51));
                assert_eq!(peer.at(x, 5, 8).meta, 0);
            }
        }
        let late = Peer::join(game.addr, "Visitor").await?;
        for (x, age) in [(10, 1), (12, 0)] {
            let flame = late.at(x, 5, 8);
            assert_eq!((flame.id, flame.meta, flame.light), (51, age, 15));
        }
        game.stop().await?;
        {
            let mut w = World::open(dir)?;
            w.load((0, 0))?;
            assert_eq!(w.block(p(10, 5, 8)), (51, 1));
            assert_eq!(w.block(p(12, 5, 8)), (51, 0));
        }
        let game = Running::start(dir).await?;
        game.state.upgrade().unwrap().seed_fire(3691);
        let mut a = Peer::join(game.addr, "Tender").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        for peer in [&mut a, &mut b] {
            assert_eq!(peer.at(10, 5, 8).meta, 1);
            peer.expect_change([12, 5, 8], 0, 0).await?;
            peer.fence().await?;
            assert_eq!(peer.at(10, 5, 8).id, 51);
            assert!(!peer.queued_change([10, 5, 8], 51));
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn charges_spend_on_occupied_faces_and_light_the_adjacent_space() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[(p(15, 4, 8), 87, 0), (p(17, 4, 8), 46, 0)])?;
            supplies(&w, "tender", [15.5, 4., 10.5], &[(385, 5, 0)])?;
            supplies(&w, "watcher", [16.5, 4., 10.5], &[])?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Tender").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        held(&mut a, 0, 385, 0).await?;
        for (x, y, face, left, lit) in [
            (15, 4, 1, 4, Some([15, 5, 8])),
            (15, 4, 1, 3, None),
            (15, 3, 1, 2, None),
            (15, 4, 3, 1, Some([15, 4, 9])),
            (17, 4, 1, 0, Some([17, 5, 8])),
        ] {
            a.use_face(x, y, 8, face).await?;
            a.packet(0x67).await?;
            assert_eq!(a.socket.read_u8().await?, 0);
            assert_eq!(a.socket.read_i16().await?, 36);
            assert_eq!(
                read_stack(&mut a.socket).await?,
                (left > 0).then_some((385, left, 0))
            );
            if let Some(pos) = lit {
                b.expect_change(pos, 51, 0).await?;
            }
        }
        a.fence().await?;
        assert_eq!(a.at(17, 4, 8).id, 46);
        assert_eq!(a.at(17, 5, 8).id, 51);
        game.stop().await?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let a = Peer::join(game.addr, "Tender").await?;
        assert_eq!(a.hotbar, -1);
        assert_eq!(a.at(15, 5, 8).id, 51);
        game.stop().await
    })
    .await?
}
