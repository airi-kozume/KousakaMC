//! Soil transitions compared against tests/reference_soil.py.
use super::{
    environment::{p, supplies},
    *,
};
use crate::{config::Mode, world::World};

#[tokio::test]
async fn gardeners_watch_both_soils_cross_a_seam_and_die_under_stone() -> Result<()> {
    timeout(Duration::from_secs(45), async {
        let dir = tempfile::tempdir()?;
        {
            let mut world = World::open_mode(dir.path(), Some(Mode::Survival))?;
            let mut blocks = Vec::new();
            for z in 1..=14 {
                let kind = if z < 8 { 2 } else { 110 };
                for x in 12..=19 {
                    let soil = match x {
                        12 | 19 => 1,
                        16 | 18 => 3,
                        17 => 1,
                        _ => kind,
                    };
                    blocks.push((p(x, 3, z), soil, 0));
                    if x == 13 || x == 18 {
                        blocks.push((p(x, 4, z), 1, 0));
                    }
                    if x == 16 && z % 2 == 0 {
                        blocks.push((p(x, 4, z), 20, 0));
                    }
                }
            }
            world.fixture_blocks(&blocks)?;
            supplies(&world, "gardener", [14.5, 4., 5.5], &[])?;
            supplies(&world, "helper", [17.5, 4., 10.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Gardener").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        for peer in [&a, &b] {
            assert_eq!(peer.at(15, 3, 4).id, 2);
            assert_eq!(peer.at(15, 3, 11).id, 110);
        }
        for seed in 12529..12569 {
            game.state.upgrade().unwrap().replay_plant_ticks(seed)?;
        }
        let mut updates = Vec::new();
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            for (kind, rows) in [(2, 2..=6), (110, 9..=13)] {
                assert!(rows.clone().any(|z| peer.at(13, 3, z).id == 3));
                assert!(rows.clone().all(|z| peer.at(18, 3, z).id == 3));
                for cover in [0, 20] {
                    let z = rows
                        .clone()
                        .find(|&z| peer.at(16, 4, z).id == cover && peer.at(16, 3, z).id == kind)
                        .expect("expected seam crossing under air and glass");
                    updates.push((z, kind));
                }
            }
        }
        assert_eq!(updates[..4], updates[4..]);
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let late = Peer::join(game.addr, "Helper").await?;
        for &(z, kind) in &updates[..4] {
            assert_eq!(late.at(16, 3, z).id, kind);
            assert_eq!(late.at(18, 3, z).id, 3);
        }
        game.stop().await
    })
    .await?
}
