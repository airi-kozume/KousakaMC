//! A midnight siege can spawn in an illuminated village without using
//! the normal low-light spawning rules. Only enabled in dedicated tests.
use super::{
    encounters::{native_mob, seed_column_entities, seed_entities},
    environment::{p, supplies},
    *,
};
use crate::world::World;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Plot {
    Active,
    Roof,
    South,
    Corner,
    Loft,
    Rim,
    Outer,
    Default,
    MonstersOff,
    Peaceful,
    Sparse,
    FewDoors,
}

fn stage(dir: &Path, plot: Plot) -> Result<Config> {
    let mut cfg: Config = toml::from_str(include_str!("../../server.example.toml"))?;
    assert!(!cfg.village_sieges);
    cfg.world = dir.to_owned();
    cfg.view_distance = 2;
    cfg.spawn_protection = 0;
    cfg.operators = vec!["Builder".to_owned()];
    cfg.village_sieges = plot != Plot::Default;
    cfg.spawn_animals = false;
    cfg.spawn_monsters = plot != Plot::MonstersOff;
    cfg.difficulty = u8::from(plot != Plot::Peaceful);
    let people = if plot == Plot::Sparse { 19 } else { 20 };
    seed_entities(
        dir,
        (0..people)
            .map(|i| {
                native_mob(
                    "Villager",
                    [5.5 + (i % 5) as f64, 4., 8.5 + (i / 5) as f64],
                    &[],
                )
            })
            .collect(),
    )?;
    let mut w = World::open(dir)?;
    let mut blocks = vec![];
    for x in 3..=12 {
        if x == 12 && plot == Plot::FewDoors {
            continue;
        }
        blocks.extend([(p(x, 4, 5), 64, 1), (p(x, 5, 5), 64, 8), (p(x, 7, 4), 1, 0)]);
    }
    for x in 4..=10 {
        for z in 7..=12 {
            if x == 4 || x == 10 || z == 7 || z == 12 {
                for y in 4..=5 {
                    blocks.push((p(x, y, z), 20, 0));
                }
            }
        }
    }
    // Seed 299 selects (32,4,8). The roof lights all candidate feet.
    for x in 24..40 {
        for z in 0..16 {
            blocks.push((p(x, 7, z), 89, 0));
            if x >= 37 {
                blocks.push((p(x, 3, z), 20, 0));
            }
            if x == 26 {
                blocks.push((p(x, 5, z), 1, 0));
            }
        }
    }
    // The ten entrances average to (7, 4, 5). Both observers share
    // the same side of the test radius, including at balcony height.
    let (x, y, z) = match plot {
        Plot::Roof => (7, 14, 2),
        Plot::South => (7, 4, 36),
        Plot::Corner => (33, 4, 31),
        Plot::Rim => (7, 4, 37),
        Plot::Outer => (7, 4, 38),
        Plot::Loft => (7, 14, 36),
        _ => (7, 4, 2),
    };
    if y == 14 {
        for u in x..=x + 1 {
            blocks.push((p(u, 13, z), 20, 0));
        }
    }
    w.fixture_blocks(&blocks)?;
    w.save_time(6000)?;
    for (name, u) in [("builder", x), ("watcher", x + 1)] {
        supplies(
            &w,
            name,
            [f64::from(u) + 0.5, f64::from(y), f64::from(z) + 0.5],
            &[],
        )?;
    }
    Ok(cfg)
}

fn waves(peer: &Peer) -> BTreeMap<i32, [i32; 3]> {
    peer.queued_mobs()
        .iter()
        .filter(|m| m.kind == 54 && m.pos[0] % 32 == 0 && m.pos[2] % 32 == 0)
        .map(|m| (m.id, m.pos))
        .collect()
}

async fn midnight(plot: Plot) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let cfg = stage(dir.path(), plot)?;
    let game = Running::listen(cfg).await?;
    let mut a = Peer::join(game.addr, "Builder").await?;
    let mut b = Peer::join(game.addr, "Watcher").await?;
    tokio::time::sleep(Duration::from_millis(300)).await;
    for peer in [&mut a, &mut b] {
        peer.fence().await?;
        assert!(waves(peer).is_empty());
        assert_eq!(
            peer.queued_mobs().iter().filter(|m| m.kind == 120).count(),
            if plot == Plot::Sparse { 19 } else { 20 }
        );
    }
    game.state.upgrade().unwrap().seed_sieges(299);
    a.chat("/time set 17996").await?;
    tokio::time::sleep(Duration::from_millis(if plot == Plot::Active {
        4400
    } else {
        1800
    }))
    .await;
    tokio::try_join!(a.fence(), b.fence())?;
    let births = waves(&a);
    assert_eq!(births, waves(&b));
    eprintln!("{plot:?} siege {births:?}");
    if matches!(plot, Plot::Roof | Plot::South | Plot::Loft | Plot::Rim) {
        assert!(!births.is_empty(), "{plot:?}");
        return game.stop().await;
    }
    if plot != Plot::Active {
        assert!(births.is_empty(), "{plot:?}");
        return game.stop().await;
    }
    assert!((3..=20).contains(&births.len()));
    assert!(births.values().any(|p| p[0] < 1024));
    assert!(births.values().any(|p| p[0] >= 1024));
    for pos in births.values() {
        let [x, y, z] = pos.map(|n| n / 32);
        assert_eq!(y, 4);
        assert!((24..37).contains(&x) && x != 26 && (0..16).contains(&z));
        for p in [&a, &b] {
            assert_eq!(p.at(x, 3, z).id, 2);
            assert_eq!(p.at(x, 5, z).id, 0);
            assert!(p.at(x, 4, z).light > 7);
        }
    }
    // Rewinding the same midnight should not roll again.
    game.state.upgrade().unwrap().seed_sieges(299);
    a.chat("/time set 17996").await?;
    tokio::time::sleep(Duration::from_millis(1200)).await;
    tokio::try_join!(a.fence(), b.fence())?;
    assert_eq!(births, waves(&a));
    assert_eq!(births, waves(&b));
    game.stop().await?;
    // Runtime IDs are reassigned on load. Compare the saved population
    // and coordinates to the new observer instead of reusing old IDs.
    let mut saved = {
        let mut w = World::open(dir.path())?;
        // Lighting loads an extra border. Only streamed chunks send spawns.
        let (view, _) = w.view(1, (0, 0), 2, &Default::default())?.unwrap();
        w.mobs(&view, Default::default())
            .into_iter()
            .filter(|m| m.kind == 54)
            .map(|m| m.fixed().0)
            .collect::<Vec<_>>()
    };
    assert!(saved.len() >= births.len());
    for id in births.keys() {
        let seen = a.movement[id];
        assert!(
            saved
                .iter()
                .any(|pos| (0..3).all(|i| pos[i].abs_diff(seen[i]) <= 32)),
            "missing at shutdown {id} {seen:?}"
        );
    }
    let game = Running::start(dir.path()).await?;
    let mut c = Peer::join(game.addr, "Watcher").await?;
    eprintln!("Restart zombie positions {saved:?}");
    while !saved.is_empty() {
        let m = timeout(Duration::from_secs(5), c.mob())
            .await
            .unwrap_or_else(|_| {
                panic!("Missing zombie spawn packets after restart at {saved:?}")
            })?;
        if m.kind != 54 {
            continue;
        }
        let best = saved
            .iter()
            .enumerate()
            .min_by_key(|(_, p)| (0..3).map(|i| (p[i] - m.pos[i]).pow(2)).sum::<i32>())
            .unwrap()
            .0;
        let previous = saved.swap_remove(best);
        assert!(
            (0..3).all(|i| m.pos[i].abs_diff(previous[i]) <= 32),
            "{previous:?} {:?}",
            m.pos
        );
    }
    game.stop().await
}

#[tokio::test]
async fn a_bright_siege_crosses_a_chunk_seam_and_survivors_reload() -> Result<()> {
    timeout(Duration::from_secs(24), midnight(Plot::Active)).await?
}

#[tokio::test]
async fn no_wave_on_default_peaceful_monsters_off_or_small_settlement() -> Result<()> {
    for plot in [
        Plot::Default,
        Plot::MonstersOff,
        Plot::Peaceful,
        Plot::Sparse,
        Plot::FewDoors,
    ] {
        timeout(Duration::from_secs(15), midnight(plot)).await??;
    }
    let cfg: Config =
        toml::from_str("bind='127.0.0.1:25565'\nmotd='old'\nmax_players=5\nworld='test'")?;
    assert!(!cfg.village_sieges);
    Ok(())
}

#[tokio::test]
async fn village_observers_above_the_roofs_and_near_the_radius() -> Result<()> {
    for plot in [
        Plot::Roof,
        Plot::South,
        Plot::Corner,
        Plot::Loft,
        Plot::Rim,
        Plot::Outer,
    ] {
        timeout(Duration::from_secs(15), midnight(plot)).await??;
    }
    Ok(())
}

#[tokio::test]
async fn lighting_border_zombie_only_reaches_the_observer_in_range() -> Result<()> {
    let dir = tempfile::tempdir()?;
    {
        let mut w = World::open(dir.path())?;
        // The western edge of the first view is X -32. Confine the
        // zombie one block beyond it so it cannot wander across mid-test.
        let mut blocks = vec![(p(-33, 6, -8), 1, 0)];
        for (x, z) in [(-34, -8), (-32, -8), (-33, -9), (-33, -7)] {
            for y in [4, 5] {
                blocks.push((p(x, y, z), 20, 0));
            }
        }
        w.fixture_blocks(&blocks)?;
        supplies(&w, "watcher", [8.5, 4., 2.5], &[])?;
        supplies(&w, "scout", [-8.5, 4., 2.5], &[])?;
    }
    seed_column_entities(
        dir.path(),
        (-3, -1),
        vec![native_mob("Zombie", [-32.5, 4., -7.5], &[])],
    )?;
    {
        let mut w = World::open(dir.path())?;
        let (view, _) = w.view(1, (0, 0), 2, &Default::default())?.unwrap();
        assert!(w.loaded_mobs().any(|m| m.kind == 54));
        assert!(w.mobs(&view, Default::default()).is_empty());
    }
    let game = Running::start(dir.path()).await?;
    let mut watcher = Peer::join(game.addr, "Watcher").await?;
    let mut scout = Peer::join(game.addr, "Scout").await?;
    let zombie = timeout(Duration::from_secs(5), scout.mob()).await??;
    assert_eq!(zombie.kind, 54);
    assert_eq!(zombie.pos[0].div_euclid(512), -3);
    watcher.fence().await?;
    assert!(watcher.queued_mobs().is_empty());
    game.stop().await
}
