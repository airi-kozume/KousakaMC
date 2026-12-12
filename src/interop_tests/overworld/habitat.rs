//! Native mushroom-biome controls for natural births and active spawners.
use super::*;

#[tokio::test]
async fn island_squid_start_outside_the_biome_and_cross_its_shore() -> Result<()> {
    timeout(Duration::from_secs(80), async {
        for biome in [14, 15, 1] {
            let dir = tempfile::tempdir()?;
            {
                let mut w = World::open_generated(
                    dir.path(),
                    Some(Mode::Survival),
                    Generator::Overworld,
                    Some(SEED),
                )?;
                w.fixture_blocks(&[(environment::p(8, 63, 392), 5, 0)])?;
                for x in -2..=2 {
                    for z in 22..=26 {
                        let area = match biome {
                            1 if (x, z) == (-2, 22) => 1,
                            1 if x == -2 => 15,
                            1 => 14,
                            n => n,
                        };
                        w.fixture_biome((x, z), area)?;
                    }
                }
                for name in ["scout", "tracker"] {
                    environment::supplies(&w, name, [8.5, 64., 392.5], &[])?;
                }
            }
            let game = start(dir.path()).await?;
            let mut a = join(&game, "Scout").await?;
            let mut b = join(&game, "Tracker").await?;
            game.state.upgrade().unwrap().replay_aquatic(328)?;
            let mut first = None;
            for p in [&mut a, &mut b] {
                p.fence().await?;
                assert_eq!(p.biome(-19, 366), biome);
                assert_eq!(p.at(-19, 56, 366).id, 9);
                if biome != 1 {
                    assert!(timeout(Duration::from_millis(200), p.mob()).await.is_err());
                    continue;
                }
                let mut school = std::collections::BTreeMap::new();
                for _ in 0..4 {
                    let m = p.mob().await?;
                    let [x, y, z] = m.pos.map(|n| n.div_euclid(32));
                    assert_eq!((m.kind, y, p.at(x, 56, z).id), (94, 56, 9));
                    school.insert(m.id, (x, z, p.biome(x, z)));
                }
                let mut positions: Vec<_> = school.values().copied().collect();
                positions.sort();
                assert_eq!(
                    positions,
                    [(-24, 369, 15), (-21, 363, 1), (-19, 366, 1), (-15, 363, 14)]
                );
                assert_eq!(*first.get_or_insert_with(|| school.clone()), school);
            }
            game.stop().await?;
            assert_eq!(
                pets::native_pets(dir.path(), "Squid")?.len(),
                if biome == 1 { 4 } else { 0 }
            );
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn island_dungeon_admits_a_cage_spawn_inside_a_dark_mushroom_cave() -> Result<()> {
    timeout(Duration::from_secs(90), async {
        for biome in [14, 15] {
            let dir = tempfile::tempdir()?;
            let cage = [-11, 29, -281];
            {
                let mut w = World::open_generated(
                    dir.path(),
                    Some(Mode::Survival),
                    Generator::Overworld,
                    Some(SEED),
                )?;
                for x in -3..=2 {
                    for z in -20..=-16 {
                        w.fixture_biome((x, z), biome)?;
                    }
                }
                if let Some(dest) = std::env::var_os("KOUSAKA_QA_ISLAND_CAGE") {
                    w.view(1, (-1, -18), 2, &Default::default())?;
                    export_region_fixture(dir.path(), &Path::new(&dest).join(format!("{biome}")))?;
                }
                let mut tunnel = vec![];
                for x in -5..=9 {
                    for z in -281..=-280 {
                        tunnel.push((environment::p(x, 28, z), 1, 0));
                        for y in 29..=30 {
                            tunnel.push((environment::p(x, y, z), 0, 0));
                        }
                    }
                }
                w.fixture_blocks(&tunnel)?;
                for (name, z) in [("scout", -280.5), ("tracker", -279.5)] {
                    environment::supplies(&w, name, [8.5, 29., z], &[])?;
                }
            }
            let mut cfg: Config = toml::from_str(include_str!("../../../server.overworld.toml"))?;
            cfg.world = dir.path().to_owned();
            cfg.view_distance = 2;
            cfg.spawn_animals = false;
            cfg.spawn_monsters = true;
            let game = Running::listen(cfg).await?;
            let mut a = join(&game, "Scout").await?;
            let mut b = join(&game, "Tracker").await?;
            for seed in 0..4 {
                game.state.upgrade().unwrap().replay_hostile_spawns(seed)?;
            }
            for p in [&mut a, &mut b] {
                p.fence().await?;
                assert_eq!(p.biome(-11, -281), biome);
                assert_eq!(p.cages.get(&cage), Some(&54));
                let room = p.at(-11, 29, -281);
                assert_eq!((room.id, room.light, room.sky), (52, 0, 0));
            }
            for x in (0..8).rev() {
                a.step([f64::from(x) + 0.5, 29., -280.5], true).await?;
                b.step([f64::from(x) + 0.5, 29., -279.5], true).await?;
            }
            let mut first = None;
            for p in [&mut a, &mut b] {
                let m = loop {
                    let m = p.mob().await?;
                    let [x, y, z] = m.pos.map(|v| v.div_euclid(32));
                    if (x + 11).abs() <= 5 && (z + 281).abs() <= 5 && (y - 29).abs() <= 2 {
                        break m;
                    }
                };
                assert_eq!(m.kind, 54);
                let id = *first.get_or_insert(m.id);
                if id != m.id {
                    while p.mob().await?.id != id {}
                }
                p.world_effect(2004, 0, Some(cage)).await?;
            }
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn dark_cave_mushroom_biomes_exclude_the_same_natural_spider_attempt() -> Result<()> {
    timeout(Duration::from_secs(50), async {
        for biome in [14, 15, 1] {
            let dir = tempfile::tempdir()?;
            {
                let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
                let roof: Vec<_> = (-9..=9)
                    .flat_map(|x| (-29..=-11).map(move |z| (environment::p(x, 8, z), 1, 0)))
                    .collect();
                w.fixture_blocks(&roof)?;
                for x in -2..=2 {
                    for z in -2..=2 {
                        w.fixture_biome((x, z), biome)?;
                    }
                }
                w.save_time(6000)?;
                for name in ["scout", "tracker"] {
                    environment::supplies(&w, name, [8.5, 4., 8.5], &[])?;
                }
            }
            let game = Running::start(dir.path()).await?;
            let mut a = Peer::join(game.addr, "Scout").await?;
            let mut b = Peer::join(game.addr, "Tracker").await?;
            game.state.upgrade().unwrap().replay_hostile_spawns(9)?;
            let mut id = None;
            for p in [&mut a, &mut b] {
                p.fence().await?;
                let air = p.at(0, 4, -20);
                assert_eq!(p.biome(0, -20), biome);
                assert_eq!(air.id, 0);
                assert!(air.light.max(air.sky) <= 7);
                if biome == 1 {
                    let m = p.mob().await?;
                    assert_eq!((m.kind, m.pos.map(|n| n.div_euclid(32))), (52, [0, 4, -20]));
                    assert_eq!(*id.get_or_insert(m.id), m.id);
                } else {
                    assert!(timeout(Duration::from_millis(200), p.mob()).await.is_err());
                }
            }
            game.stop().await?;
            assert_eq!(
                pets::native_pets(dir.path(), "Spider")?.len(),
                usize::from(biome == 1)
            );
        }
        Ok(())
    })
    .await?
}
