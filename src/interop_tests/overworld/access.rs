//! Observe unedited village entrances with residents already indoors and
//! new villagers placed on the street by two Creative players at night.
use super::*;
use std::collections::BTreeMap;

type Cell = [i32; 2];

async fn night_world(
    seed: i64,
    y: u8,
    spots: [Cell; 2],
) -> Result<(tempfile::TempDir, Running, Peer, Peer)> {
    let dir = tempfile::tempdir()?;
    {
        let mut w = World::open_generated(
            dir.path(),
            Some(Mode::Creative),
            Generator::Overworld,
            Some(seed),
        )?;
        w.save_time(15000)?;
        for (name, spot) in ["reader", "baker"].into_iter().zip(spots) {
            let [x, z] = spot;
            environment::supplies(&w, name, [x as f64 + 0.5, y as f64, z as f64 + 0.5], &[])?;
        }
    }
    let mut cfg: Config = toml::from_str(include_str!("../../../server.overworld.toml"))?;
    cfg.world = dir.path().to_owned();
    cfg.view_distance = 3;
    cfg.game_mode = Some(Mode::Creative);
    cfg.spawn_animals = false;
    cfg.spawn_monsters = false;
    let game = Running::listen(cfg).await?;
    let a = join(&game, "Reader").await?;
    let b = join(&game, "Baker").await?;
    Ok((dir, game, a, b))
}

async fn survey(
    seed: i64,
    y: u8,
    population: usize,
    roads: [Cell; 2],
    entrances: &[(Cell, Cell)],
) -> Result<()> {
    let (_dir, game, mut a, mut b) = night_world(seed, y, roads).await?;
    let mut residents = BTreeMap::new();
    for peer in [&mut a, &mut b] {
        assert!((15000..16000).contains(&peer.initial_time.rem_euclid(24000)));
        let mut recorded = BTreeMap::new();
        for _ in 0..population {
            let m = peer.mob().await?;
            assert_eq!(m.kind, 120);
            recorded.insert(m.id, m.meta[&16]);
        }
        if residents.is_empty() {
            residents = recorded;
        } else {
            assert_eq!(recorded, residents);
        }
        peer.fence().await?;
        for &([x, z], _) in entrances {
            assert_eq!(peer.at(x, y, z).id, 64);
            assert_eq!(peer.at(x, y + 1, z).id, 64);
        }
        for [x, z] in roads {
            assert_eq!(peer.at(x, y - 1, z).id, 13);
        }
    }
    for (owner, road) in [&mut a, &mut b].into_iter().zip(roads) {
        owner.select(383, 120).await?;
        let [x, z] = road;
        owner.use_face(x, y - 1, z, 1).await?;
    }
    let mut visitors = BTreeMap::new();
    for peer in [&mut a, &mut b] {
        let mut observed = BTreeMap::new();
        for _ in roads {
            let m = peer.mob().await?;
            assert_eq!(m.kind, 120);
            let [x, h, z] = m.pos.map(|v| v.div_euclid(32));
            assert_eq!(h, i32::from(y));
            observed.insert([x, z], m.id);
        }
        if visitors.is_empty() {
            visitors = observed;
        } else {
            assert_eq!(observed, visitors);
        }
    }

    // Check the actual entry and then occupancy past route expiry. Initial
    // residents can climb furniture, so look for roofs above their current feet.
    let start = std::time::Instant::now();
    let mut arrivals = BTreeMap::new();
    for peer in [&mut a, &mut b] {
        let mut seen = BTreeMap::new();
        timeout(Duration::from_secs(15), async {
            while seen.len() < visitors.len() {
                let (_, id, pos) = peer.next_movement().await?;
                if visitors.values().any(|&v| v == id) {
                    let [x, h, z] = pos.map(|v| v.div_euclid(32));
                    if h == i32::from(y)
                        && let Some(&(door, _)) =
                            entrances.iter().find(|(_, inside)| *inside == [x, z])
                    {
                        seen.entry(id).or_insert(door);
                    }
                }
            }
            Ok::<_, anyhow::Error>(())
        })
        .await
        .unwrap_or_else(|_| {
            panic!(
                "seed {seed}: arrivals {seen:?}, positions {:?}",
                peer.movement
            )
        })?;
        if arrivals.is_empty() {
            arrivals = seen;
        } else {
            assert_eq!(seen, arrivals);
        }
    }
    tokio::time::sleep(Duration::from_millis(1250)).await;
    for second in [10, 16] {
        tokio::time::sleep(Duration::from_secs(second).saturating_sub(start.elapsed())).await;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            for &id in residents.keys().chain(visitors.values()) {
                let [x, h, z] = peer.movement[&id].map(|q| q.div_euclid(32));
                let h = u8::try_from(h)?;
                let roof =
                    (h + 2..=h + 10).any(|level| matches!(peer.at(x, level, z).id, 4 | 5 | 53));
                // The chapel's indoor ladder passes through its roof.
                let ladder = (h..=h + 8).all(|level| peer.at(x, level, z).id == 65);
                assert!(
                    roof || ladder,
                    "seed {seed} second {second}: resident {id} outside at {x} {h} {z}"
                );
            }
            for road in roads {
                let id = visitors[&road];
                let [x, z] = arrivals[&id];
                assert_eq!(peer.at(x, y, z).meta & 4, 0);
                assert_eq!(
                    peer.effects
                        .iter()
                        .filter(|&&(k, p, _)| k == 1003 && p == [x, i32::from(y) + 1, z])
                        .count(),
                    2
                );
                if std::env::var_os("KOUSAKA_QA_ACCESS").is_some() {
                    eprintln!(
                        "seed {seed}, second {second}: visitor {id} pos {:?}, residents {:?}",
                        peer.movement[&id],
                        residents
                            .keys()
                            .map(|i| peer.movement[i])
                            .collect::<Vec<_>>()
                    );
                }
            }
        }
    }
    game.stop().await
}

#[tokio::test]
async fn night_on_mirrored_cottage_roads() -> Result<()> {
    // A short wander before the first search can change which of the
    // two cottages on opposite sides of the eastern road is nearer.
    let roads = [[66, 38], [87, 38]];
    let doors = [
        ([66, 34], [66, 33]),
        ([87, 42], [87, 43]),
        ([90, 34], [90, 33]),
    ];
    timeout(Duration::from_secs(60), survey(12613, 72, 3, roads, &doors)).await?
}

#[tokio::test]
async fn night_at_the_chapel_and_library() -> Result<()> {
    let roads = [[95, 174], [106, 163]];
    let doors = [
        ([95, 170], [95, 169]),
        ([109, 162], [109, 161]),
        ([90, 178], [90, 179]),
    ];
    timeout(Duration::from_secs(60), survey(12, 93, 7, roads, &doors)).await?
}

#[tokio::test]
async fn night_on_the_smithy_approach() -> Result<()> {
    let roads = [[59, 47], [47, 32]];
    let doors = [([68, 36], [68, 37]), ([47, 28], [47, 27])];
    timeout(Duration::from_secs(60), survey(18, 66, 4, roads, &doors)).await?
}

#[tokio::test]
async fn night_at_the_second_library_and_butcher() -> Result<()> {
    let roads = [[210, 235], [222, 207]];
    let doors = [([207, 235], [206, 235]), ([224, 206], [224, 205])];
    timeout(Duration::from_secs(60), survey(31, 76, 7, roads, &doors)).await?
}

#[tokio::test]
async fn night_at_the_south_cottage_and_butcher() -> Result<()> {
    let roads = [[212, 64], [200, 36]];
    let doors = [([215, 64], [216, 64]), ([198, 35], [198, 34])];
    timeout(Duration::from_secs(60), survey(13, 82, 7, roads, &doors)).await?
}

// Start both villagers in the same cell inside an existing entrance.
// No opening action or alteration to the generated building is needed.
async fn crowded(seed: i64, population: usize, y: u8, [x, z]: Cell, [dx, dz]: Cell) -> Result<()> {
    let viewers = [[x - dz, z + dx], [x + dz, z - dx]];
    let (_dir, game, mut a, mut b) = night_world(seed, y, viewers).await?;
    for peer in [&mut a, &mut b] {
        for _ in 0..population {
            assert_eq!(peer.mob().await?.kind, 120);
        }
        peer.select(383, 120).await?;
        assert_eq!(peer.at(x + dx, y, z + dz).id, 64);
        assert_eq!(peer.at(x, y - 1, z).id, 4);
    }
    let start = std::time::Instant::now();
    tokio::try_join!(a.use_face(x, y - 1, z, 1), b.use_face(x, y - 1, z, 1))?;
    let mut ids = vec![];
    for peer in [&mut a, &mut b] {
        let mut pair = vec![];
        for _ in 0..2 {
            let m = peer.mob().await?;
            assert_eq!(m.kind, 120);
            assert_eq!(m.pos, [x * 32 + 16, i32::from(y) * 32, z * 32 + 16]);
            pair.push(m.id);
        }
        pair.sort_unstable();
        if ids.is_empty() {
            ids = pair;
        } else {
            assert_eq!(pair, ids);
        }
    }
    let gap = |peer: &Peer| {
        let p = peer.movement[&ids[0]];
        let q = peer.movement[&ids[1]];
        (p[0] - q[0]).abs().max((p[2] - q[2]).abs())
    };
    for peer in [&mut a, &mut b] {
        timeout(Duration::from_secs(3), async {
            while gap(peer) < 20 {
                let (_, id, [u, h, v]) = peer.next_movement().await?;
                if ids.contains(&id) {
                    assert_eq!(h, i32::from(y) * 32);
                    assert_ne!([u.div_euclid(32), v.div_euclid(32)], [x + dx, z + dz]);
                }
            }
            Ok::<_, anyhow::Error>(())
        })
        .await??;
        eprintln!(
            "Seed {seed}, {} units apart after {:?}",
            gap(peer),
            start.elapsed()
        );
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    for peer in [&mut a, &mut b] {
        peer.fence().await?;
        assert!(
            gap(peer) >= 16,
            "seed {seed}: gap {} at 500ms, positions {:?}",
            gap(peer),
            peer.movement
        );
        assert_eq!(peer.at(x + dx, y, z + dz).meta & 4, 0);
        assert!(
            !peer
                .effects
                .iter()
                .any(|&(k, p, _)| k == 1003 && p == [x + dx, i32::from(y) + 1, z + dz])
        );
    }
    game.stop().await
}

#[tokio::test]
async fn two_residents_make_room_behind_the_cottage_door() -> Result<()> {
    timeout(
        Duration::from_secs(45),
        crowded(12613, 3, 72, [90, 33], [0, 1]),
    )
    .await?
}

#[tokio::test]
async fn two_residents_make_room_in_the_extended_south_lane() -> Result<()> {
    timeout(
        Duration::from_secs(45),
        crowded(7261, 7, 91, [170, 127], [1, 0]),
    )
    .await?
}
