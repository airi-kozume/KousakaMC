//! Two clients observe zombie pursuit in an enclosed lane at night.
use super::*;
use crate::{config::Mode, world::World};
use environment::p;
use fastnbt::Value;

fn lane(dir: &Path, hp: i16) -> Result<()> {
    encounters::seed_entities(
        dir,
        vec![encounters::native_mob(
            "Villager",
            [7.5, 4., 4.5],
            &[("Health", Value::Short(hp))],
        )],
    )?;
    let mut w = World::open(dir)?;
    let mut walls = vec![(p(7, 4, 3), 1, 0), (p(7, 5, 3), 1, 0)];
    for z in 4..=15 {
        for x in [6, 8] {
            for y in [4, 5] {
                walls.push((p(x, y, z), 1, 0));
            }
        }
        walls.push((p(7, 6, z), 1, 0));
    }
    w.fixture_blocks(&walls)?;
    w.save_time(18000)?;
    environment::supplies(&w, "keeper", [9.5, 4., 9.5], &[])?;
    environment::supplies(&w, "witness", [10.5, 4., 9.5], &[])?;
    Ok(())
}

#[tokio::test]
async fn zombie_hits_villagers_for_four_and_knocks_back_survivors() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        for hp in [4, 5] {
            let dir = tempfile::tempdir()?;
            lane(dir.path(), hp)?;
            let game = Running::configured(dir.path(), &[], Some(Mode::Creative)).await?;
            let mut a = Peer::join(game.addr, "Keeper").await?;
            let mut b = Peer::join(game.addr, "Witness").await?;
            let villager = a.mob().await?;
            assert_eq!((villager.kind, villager.id), (120, b.mob().await?.id));
            a.select(383, 54).await?;
            a.use_face(7, 3, 11, 1).await?;
            let zombie = a.mob().await?;
            assert_eq!((zombie.kind, zombie.id), (54, b.mob().await?.id));
            for peer in [&mut a, &mut b] {
                peer.mob_position(zombie.id, |pos| pos[2] < 8 * 32).await?;
                peer.status(villager.id, 2).await?;
                if hp == 5 {
                    let [_, y, z] = peer.velocity(villager.id).await?;
                    assert!(y > 0 && z < 0, "velocity {y} {z}");
                    peer.status(villager.id, 2).await?;
                }
                peer.status(villager.id, 3).await?;
                peer.fence().await?;
                assert!(!peer.statuses.contains(&(villager.id, 2)));
            }
            game.stop().await?;
        }
        Ok::<_, anyhow::Error>(())
    })
    .await?
}

async fn survival(dir: &Path, difficulty: u8) -> Result<Running> {
    let mut cfg: Config = toml::from_str(include_str!("../../server.example.toml"))?;
    cfg.spawn_protection = 0;
    cfg.spawn_animals = false;
    cfg.spawn_monsters = false;
    cfg.game_mode = Some(Mode::Survival);
    cfg.world = dir.to_owned();
    cfg.view_distance = 2;
    cfg.difficulty = difficulty;
    Running::listen(cfg).await
}

async fn close_during_chase(difficulty: u8, door: u8) -> Result<()> {
    let dir = tempfile::tempdir()?;
    lane(dir.path(), 20)?;
    encounters::seed_entities(
        dir.path(),
        vec![encounters::native_mob("Zombie", [7.5, 4., 14.5], &[])],
    )?;
    {
        let mut w = World::open(dir.path())?;
        w.fixture_blocks(&[
            (p(7, 4, 6), door, 1),
            (p(7, 5, 6), door, 8),
            (p(8, 4, 6), 69, 5),
            // Imported attachment on the upper half. Exercise detachment
            // and relighting even though players cannot mount one here.
            (p(6, 5, 6), 50, 2),
            (p(7, 4, 15), 1, 0),
            (p(7, 5, 15), 1, 0),
        ])?;
        environment::supplies(&w, "runner", [7.5, 4., 4.5], &[])?;
    }
    let game = survival(dir.path(), difficulty).await?;
    let mut observer = Peer::join(game.addr, "Witness").await?;
    let mut runner = Peer::join(game.addr, "Runner").await?;
    let z = runner.mob().await?;
    assert_eq!((z.kind, z.id), (54, observer.mob().await?.id));
    let lower = [7, 4, 6];
    let upper = [7, 5, 6];
    runner.use_face(8, 4, 6, 1).await?;
    for peer in [&mut runner, &mut observer] {
        peer.expect_change(lower, door, 5).await?;
        peer.mob_position(z.id, |pos| pos[2] < 12 * 32).await?;
    }
    runner.use_face(8, 4, 6, 1).await?;
    for peer in [&mut runner, &mut observer] {
        peer.expect_change(lower, door, 1).await?;
        if door == 64 {
            peer.world_effect(1010, 0, Some(upper)).await?;
        }
    }
    let breach = difficulty == 3 && door == 64;
    if breach {
        let start = std::time::Instant::now();
        for peer in [&mut runner, &mut observer] {
            peer.expect_change(lower, 0, 0).await?;
            peer.expect_change(upper, 0, 0).await?;
            peer.world_effect(1012, 0, Some(upper)).await?;
            peer.world_effect(2001, 64, Some(upper)).await?;
            peer.expect_drops(324, 1).await?;
            peer.expect_change([6, 5, 6], 0, 0).await?;
            peer.expect_drops(50, 1).await?;
        }
        assert!(start.elapsed() >= Duration::from_secs(10));
        observer.status(runner.entity, 2).await?;
    } else {
        tokio::time::sleep(Duration::from_secs(14)).await;
        for peer in [&mut runner, &mut observer] {
            peer.expect_drops(324, 0).await?;
            assert_eq!(peer.at(7, 4, 6).meta, 1);
            assert_eq!(peer.at(7, 5, 6).meta, 8);
            assert!(
                !peer
                    .effects
                    .iter()
                    .any(|(kind, _, _)| *kind == 1012 || door == 71 && *kind == 1010)
            );
        }
    }
    game.stop().await?;
    let game = survival(dir.path(), difficulty).await?;
    let peer = Peer::join(game.addr, "Witness").await?;
    let torch = peer.at(6, 5, 6);
    assert_eq!(
        (torch.id, torch.light),
        if breach { (0, 0) } else { (50, 14) }
    );
    for y in [4, 5] {
        assert_eq!(
            peer.at(7, y, 6).id,
            if breach { 0 } else { u16::from(door) }
        );
    }
    game.stop().await
}

#[tokio::test]
async fn hard_zombie_breaks_wood_and_drops_one_door_after_a_chase() -> Result<()> {
    timeout(Duration::from_secs(29), close_during_chase(3, 64)).await?
}
#[tokio::test]
async fn normal_zombie_knocks_but_spares_the_wooden_door() -> Result<()> {
    timeout(Duration::from_secs(29), close_during_chase(2, 64)).await?
}
#[tokio::test]
async fn hard_zombie_cannot_break_iron() -> Result<()> {
    timeout(Duration::from_secs(29), close_during_chase(3, 71)).await?
}
