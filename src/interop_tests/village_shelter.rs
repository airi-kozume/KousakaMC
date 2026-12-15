//! Keepers compare five roofed entrances with open sky and an iron door.
use super::{
    environment::{p, supplies},
    *,
};
use crate::world::World;

fn lanes(dir: &Path, biome: u8) -> Result<()> {
    encounters::seed_entities(
        dir,
        (1..=13)
            .step_by(2)
            .map(|x| encounters::native_mob("Villager", [x as f64 + 0.5, 4., 11.5], &[]))
            .collect(),
    )?;
    let mut w = World::open(dir)?;
    let mut blocks = vec![];
    for x in (0..=14).step_by(2) {
        for z in 0..=14 {
            for y in 4..=5 {
                blocks.push((p(x, y, z), 1, 0));
            }
        }
    }
    for x in (1..=13).step_by(2) {
        for z in [0, 14] {
            for y in 4..=5 {
                blocks.push((p(x, y, z), 1, 0));
            }
        }
        let door = if x == 13 { 71 } else { 64 };
        blocks.push((p(x, 4, 6), door, 1));
        blocks.push((p(x, 5, 6), door, 8));
        if x != 11 {
            for z in 0..=5 {
                blocks.push((p(x, 6, z), 1, 0));
            }
        }
    }
    w.fixture_blocks(&blocks)?;
    w.fixture_biome((0, 0), biome)?;
    w.save_time(6000)?;
    for i in 0..8 {
        supplies(&w, &format!("keeper{i}"), [15.5, 4., i as f64 + 4.5], &[])?;
    }
    Ok(())
}

async fn rainy_crossings(
    peer: &mut Peer,
    lanes: &std::collections::BTreeMap<i32, i32>,
) -> Result<i32> {
    // Daytime rain draws residents inside, but does not lock them in.
    // Watch every crossing instead of sampling a single final position.
    let mut entered = std::collections::HashSet::new();
    let mut exited = std::collections::HashSet::new();
    let mut returned = None;
    while entered.len() < 5 || returned.is_none() {
        let (_, id, [u, _, z]) = peer.next_movement().await?;
        let x = u.div_euclid(32);
        assert_eq!(lanes[&x], id);
        if x == 13 {
            assert!(z > 7 * 32);
        } else if x <= 9 {
            if z < 6 * 32 {
                entered.insert(id);
                if exited.contains(&id) {
                    returned.get_or_insert(id);
                }
            } else if z > 7 * 32 && entered.contains(&id) {
                exited.insert(id);
            }
        }
    }
    assert_eq!(peer.weather.last(), Some(&(1, 0)));
    assert_eq!(peer.at(13, 4, 6).meta, 1);
    let id = returned.unwrap();
    let x = peer.movement[&id][0] / 32;
    assert!(
        peer.effects
            .iter()
            .filter(|&&(k, pos, _)| k == 1003 && pos == [x, 5, 6])
            .count()
            >= 5
    );
    Ok(id)
}

async fn shelter(rain_biome: Option<u8>) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let rain = rain_biome.is_some();
    let n = if rain { 2 } else { 8 };
    lanes(dir.path(), rain_biome.unwrap_or(1))?;
    let game = Running::with_operators(dir.path(), &["Keeper0"]).await?;
    let mut peers = Vec::new();
    let mut lanes = std::collections::BTreeMap::new();
    for i in 0..n {
        let mut peer = Peer::join(game.addr, &format!("Keeper{i}")).await?;
        for _ in 0..7 {
            let v = peer.mob().await?;
            assert_eq!(v.kind, 120);
            let x = v.pos[0].div_euclid(32);
            if let Some(prev) = lanes.insert(x, v.id) {
                assert_eq!(v.id, prev);
            }
        }
        peers.push(peer);
    }
    assert_eq!(lanes.len(), 7);
    let started = std::time::Instant::now();
    peers[0]
        .chat(if rain {
            "/toggledownfall"
        } else {
            "/time set 12700"
        })
        .await?;
    if rain {
        let (first, second) = peers.split_at_mut(1);
        let (a, b) = tokio::try_join!(
            rainy_crossings(&mut first[0], &lanes),
            rainy_crossings(&mut second[0], &lanes)
        )?;
        assert_eq!(a, b);
        eprintln!(
            "Both keepers saw entry, exit and re-entry in rain after {:?}",
            started.elapsed()
        );
        return game.stop().await;
    }
    for peer in &mut peers {
        for (&x, &id) in lanes.range(..=9) {
            peer.mob_position(id, |pos| pos[2] < 6 * 32).await?;
            assert_eq!(peer.at(x, 6, 4).id, 1);
        }
    }
    // Allow the last closing delay to expire.
    tokio::time::sleep(Duration::from_millis(1250)).await;
    for peer in &mut peers {
        peer.fence().await?;
        for (&x, &id) in lanes.range(..=9) {
            assert_eq!(peer.at(x, 4, 6).meta, 1);
            assert!(peer.movement[&id][2] < 6 * 32);
            assert!(
                peer.effects
                    .iter()
                    .filter(|&&(k, pos, _)| k == 1003 && pos == [x, 5, 6])
                    .count()
                    >= 2
            );
        }
        assert_eq!(peer.at(13, 4, 6).meta, 1);
        assert!(peer.movement[&lanes[&13]][2] > 7 * 32);
        assert!(peer.movement[&lanes[&11]][2] > 7 * 32);
    }
    eprintln!(
        "{n} peers observed five villagers enter and doors close after {:?}",
        started.elapsed()
    );
    game.stop().await?;
    let game = Running::start(dir.path()).await?;
    let mut late = Peer::join(game.addr, "Keeper0").await?;
    let mut residents = Vec::new();
    for _ in 0..7 {
        let v = late.mob().await?;
        let x = v.pos[0].div_euclid(32);
        assert_eq!(v.pos[2] < 6 * 32, x <= 9);
        assert_eq!(late.at(x, 4, 6).meta, 1);
        if x <= 9 {
            residents.push((x, v.id));
        }
    }
    // Restart drops cached routes. Let the initial wander run long enough
    // to attempt a crossing, even when the first chunk arrived immediately.
    tokio::time::sleep(Duration::from_millis(1500)).await;
    late.fence().await?;
    for (x, id) in residents {
        assert!(late.movement[&id][2] < 6 * 32);
        assert_eq!(late.at(x, 4, 6).meta, 1);
        assert!(
            !late
                .effects
                .iter()
                .any(|&(kind, pos, _)| kind == 1003 && pos == [x, 5, 6])
        );
    }
    game.stop().await
}
#[tokio::test]
async fn eight_keepers_watch_villagers_head_indoors_at_dusk() -> Result<()> {
    timeout(Duration::from_secs(30), shelter(None)).await?
}
#[tokio::test]
async fn rain_sends_desert_villagers_indoors_in_daylight() -> Result<()> {
    timeout(Duration::from_secs(30), shelter(Some(2))).await?
}

#[tokio::test]
async fn plains_villagers_venture_out_and_return_during_daytime_rain() -> Result<()> {
    timeout(Duration::from_secs(30), shelter(Some(1))).await?
}

// Face two rows of courtyards toward one another. All four villagers
// start in the same column and must cross a chunk boundary to get home.
const COURTS: [(i32, i32, i32); 4] = [(0, -11, 1), (15, -11, 1), (0, 26, -1), (15, 26, -1)];

fn courtyards(dir: &Path) -> Result<()> {
    encounters::seed_entities(
        dir,
        COURTS
            .iter()
            .map(|&(x, z, dir)| {
                encounters::native_mob(
                    "Villager",
                    [x as f64 + 0.5, 4., (z + dir * 11) as f64 + 0.5],
                    &[],
                )
            })
            .collect(),
    )?;
    let mut world = World::open(dir)?;
    let mut blocks = vec![];
    for (i, (x, z, dir)) in COURTS.into_iter().enumerate() {
        for dx in -7i32..=7 {
            for dz in -7..=14 {
                let col = x + dx;
                let row = z + dir * dz;
                if dz < 0 {
                    blocks.push((p(col, 7, row), 1, 0));
                }
                let obstacle = match i {
                    0 => dz == 5 && dx.abs() <= 2,
                    1 => dz == 5 && dx.abs() <= 5,
                    2 => dz == 5 && dx < 3 || dz == 8 && dx >= 0,
                    _ => dz == 5,
                };
                if obstacle || dx.abs() == 7 || matches!(dz, -7 | 14) || dz == 0 && dx != 0 {
                    for y in 4..=5 {
                        blocks.push((p(col, y, row), 1, 0));
                    }
                }
            }
        }
        blocks.push((p(x, 4, z), 64, 1));
        blocks.push((p(x, 5, z), 64, 8));
    }
    world.fixture_blocks(&blocks)?;
    world.save_time(6000)?;
    supplies(&world, "mayor", [4.5, 4., 5.5], &[])?;
    supplies(&world, "baker", [11.5, 4., 9.5], &[])
}

#[tokio::test]
async fn two_neighbors_watch_courtyard_detours_at_night() -> Result<()> {
    timeout(Duration::from_secs(32), async {
        let dir = tempfile::tempdir()?;
        courtyards(dir.path())?;
        let game = Running::with_operators(dir.path(), &["Mayor"]).await?;
        let mut a = Peer::join(game.addr, "Mayor").await?;
        let mut b = Peer::join(game.addr, "Baker").await?;
        let mut ids = [0; 4];
        for peer in [&mut a, &mut b] {
            for _ in COURTS {
                let m = peer.mob().await?;
                assert_eq!(m.kind, 120);
                let i = usize::from(m.pos[0] > 8 * 32) + 2 * usize::from(m.pos[2] > 8 * 32);
                if ids[i] != 0 {
                    assert_eq!(ids[i], m.id);
                }
                ids[i] = m.id;
            }
        }
        assert!(!ids.contains(&0));
        a.chat("/time set 15000").await?;
        let started = std::time::Instant::now();
        for peer in [&mut a, &mut b] {
            let mut around = [false; 3];
            let mut left_turn = false;
            let mut arrived = [false; 3];
            while !arrived.iter().all(|&v| v) {
                let (_, id, [u, v, w]) = peer.next_movement().await?;
                let Some(i) = ids.iter().position(|&m| m == id) else {
                    continue;
                };
                let (x, z, dir) = COURTS[i];
                let depth = (w - 32 * z - 16) * dir;
                let lateral = u - 32 * x - 16;
                assert_eq!(v, 128);
                if i == 3 {
                    assert!(depth > 5 * 32);
                    continue;
                }
                if i == 2 && (8 * 32 - 16..=8 * 32 + 16).contains(&depth) {
                    assert!(lateral < -16);
                    left_turn = true;
                }
                if (5 * 32 - 16..=5 * 32 + 16).contains(&depth) {
                    match i {
                        0 => assert!(lateral.abs() > 2 * 32 + 16),
                        1 => assert!(lateral.abs() > 5 * 32 + 16),
                        _ => assert!(left_turn && lateral > 2 * 32 + 16),
                    }
                    around[i] = true;
                }
                if depth < -16 {
                    assert!(around[i]);
                    arrived[i] = true;
                }
            }
        }
        // Check occupancy after route expiry, including the door closing delay.
        tokio::time::sleep(Duration::from_secs(15).saturating_sub(started.elapsed())).await;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            for (i, (x, z, dir)) in COURTS.into_iter().enumerate() {
                let pos = peer.movement[&ids[i]];
                let depth = (pos[2] - 32 * z - 16) * dir;
                assert_eq!(depth < 0, i != 3, "court {i}, position {pos:?}");
                assert_eq!(peer.at(x, 4, z).meta, 1);
                let sounds = peer
                    .effects
                    .iter()
                    .filter(|&&(kind, pos, _)| kind == 1003 && pos == [x, 5, z])
                    .count();
                assert_eq!(sounds, if i == 3 { 0 } else { 2 });
            }
        }
        game.stop().await
    })
    .await?
}
