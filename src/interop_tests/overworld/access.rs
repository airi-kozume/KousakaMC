//! Observe unedited village entrances with residents already indoors and
//! new villagers placed on the street by two Creative players at night.
use super::*;
use std::collections::BTreeMap;

type Cell = [i32; 2];

async fn survey(
    seed: i64,
    y: u8,
    population: usize,
    roads: [Cell; 2],
    entrances: &[(Cell, Cell)],
) -> Result<()> {
    let dir = tempfile::tempdir()?;
    {
        let mut w = World::open_generated(
            dir.path(),
            Some(Mode::Creative),
            Generator::Overworld,
            Some(seed),
        )?;
        w.save_time(15000)?;
        for (name, road) in ["reader", "baker"].into_iter().zip(roads) {
            let [x, z] = road;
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
    let mut a = join(&game, "Reader").await?;
    let mut b = join(&game, "Baker").await?;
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
    let mut arrivals = BTreeMap::new();
    for (second, delay) in [(10, 10), (16, 6)] {
        tokio::time::sleep(Duration::from_secs(delay)).await;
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
                let [x, h, z] = peer.movement[&id].map(|q| q.div_euclid(32));
                if second == 10 {
                    let &(door, _) = entrances
                        .iter()
                        .find(|(_, inside)| *inside == [x, z])
                        .unwrap_or_else(|| panic!("seed {seed}: visitor {id} at {x} {h} {z}"));
                    if let Some(previous) = arrivals.insert(id, door) {
                        assert_eq!(previous, door);
                    }
                }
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
    let doors = [([95, 170], [95, 169]), ([109, 162], [109, 161])];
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
