//! Keepers compare five roofed entrances with open sky and an iron door.
use super::{
    environment::{p, supplies},
    *,
};
use crate::world::World;

fn lanes(dir: &Path, desert: bool) -> Result<()> {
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
    if desert {
        w.fixture_biome((0, 0), 2)?;
    }
    w.save_time(6000)?;
    for i in 0..8 {
        supplies(&w, &format!("keeper{i}"), [15.5, 4., i as f64 + 4.5], &[])?;
    }
    Ok(())
}

async fn shelter(rain: bool, n: usize) -> Result<()> {
    let dir = tempfile::tempdir()?;
    lanes(dir.path(), rain)?;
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
        if rain {
            assert!(peer.weather.contains(&(1, 0)));
        }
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
    for _ in 0..7 {
        let v = late.mob().await?;
        let x = v.pos[0].div_euclid(32);
        assert_eq!(v.pos[2] < 6 * 32, x <= 9);
        assert_eq!(late.at(x, 4, 6).meta, 1);
    }
    game.stop().await
}
#[tokio::test]
async fn eight_keepers_watch_villagers_head_indoors_at_dusk() -> Result<()> {
    timeout(Duration::from_secs(30), shelter(false, 8)).await?
}
#[tokio::test]
async fn rain_sends_desert_villagers_indoors_in_daylight() -> Result<()> {
    timeout(Duration::from_secs(30), shelter(true, 2)).await?
}
