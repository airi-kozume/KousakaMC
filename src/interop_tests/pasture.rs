//! Two observers, one replayed animal pass, independent lighting controls.
use super::*;
use crate::{
    config::Mode,
    world::{BlockPos, World},
};

#[tokio::test]
async fn midnight_pasture_uses_both_light_channels_and_requires_grass() -> Result<()> {
    timeout(Duration::from_secs(65), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.save_time(18000)?;
            let mut edits = vec![];
            // The first and third tries of seed 7 are under these roofs.
            for (cx, cz, y) in [(-28, -20, 11), (5, -26, 10)] {
                for x in cx - 9..=cx + 9 {
                    for z in cz - 9..=cz + 9 {
                        edits.push((BlockPos { x, y, z }, 89, 0));
                    }
                }
            }
            for x in 12..=16 {
                for z in 36..=40 {
                    edits.push((BlockPos { x, y: 3, z }, 3, 0));
                }
            }
            edits.push((
                BlockPos {
                    x: -4,
                    y: 3,
                    z: -19,
                },
                110,
                0,
            ));
            for (x, z, id, data) in [(-1, 44, 37, 0), (25, 47, 31, 1), (23, -19, 78, 0)] {
                edits.push((BlockPos { x, y: 4, z }, id, data));
            }
            w.fixture_blocks(&edits)?;
            for name in ["scout", "grower"] {
                environment::supplies(&w, name, [8.5, 4., 8.5], &[])?;
            }
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Scout").await?;
        let mut b = Peer::join(game.addr, "Grower").await?;
        for p in [&mut a, &mut b] {
            p.fence().await?;
            let dark = p.at(-28, 4, -20);
            let lit = p.at(5, 4, -26);
            assert_eq!((dark.light, lit.light), (8, 9));
            assert!(dark.sky < 9 && lit.sky < 9);
            assert_eq!(p.at(14, 3, 38).id, 3);
            assert_eq!(p.at(-4, 3, -19).id, 110);
            assert_eq!(p.at(-1, 4, 44).sky, 15);
            for (x, z, id) in [(-1, 44, 37), (25, 47, 31), (23, -19, 78)] {
                assert_eq!(p.at(x, 4, z).id, id);
            }
        }
        game.state.upgrade().unwrap().replay_passive_spawns(7)?;
        let mut first = None;
        for p in [&mut a, &mut b] {
            let mut herd = std::collections::BTreeMap::new();
            for _ in 0..4 {
                let m = p.mob().await?;
                let [x, y, z] = m.pos.map(|n| n.div_euclid(32));
                eprintln!("pasture pig {} at {x},{y},{z}", m.id);
                assert_eq!((m.kind, y, p.at(x, 3, z).id), (90, 4, 2));
                herd.insert(m.id, (x, z));
            }
            let mut sites: Vec<_> = herd.values().copied().collect();
            sites.sort();
            assert_eq!(sites, [(-1, 44), (5, -26), (23, -19), (25, 47)]);
            assert_eq!(*first.get_or_insert_with(|| herd.clone()), herd);
        }
        game.stop().await?;
        assert_eq!(pets::native_pets(dir.path(), "Pig")?.len(), 4);
        let game = Running::start(dir.path()).await?;
        let mut p = Peer::join(game.addr, "Scout").await?;
        for _ in 0..4 {
            assert_eq!(p.mob().await?.kind, 90);
        }
        game.stop().await
    })
    .await?
}
