//! Wooden posts guide navigation even where physical collision leaves a gap.
use super::{
    encounters::{native_mob, seed_entities},
    environment::{p, supplies},
    *,
};
use crate::world::World;

#[tokio::test]
async fn a_villager_cannot_walk_diagonally_between_four_isolated_posts() -> Result<()> {
    timeout(Duration::from_secs(12), async {
        let dir = tempfile::tempdir()?;
        seed_entities(
            dir.path(),
            vec![native_mob("Villager", [7.5, 4., 4.5], &[])],
        )?;
        {
            let mut w = World::open(dir.path())?;
            w.fixture_blocks(&[(6, 4), (8, 4), (7, 3), (7, 5)].map(|(x, z)| (p(x, 4, z), 85, 0)))?;
            supplies(&w, "farmer", [7.5, 4., 6.5], &[])?;
            supplies(&w, "watcher", [6.5, 4., 8.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Farmer").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        let v = a.mob().await?;
        assert_eq!((v.kind, v.id), (120, b.mob().await?.id));
        tokio::time::sleep(Duration::from_millis(3200)).await;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            let pos = peer.movement[&v.id];
            assert_ne!(pos, v.pos);
            assert_eq!(pos.map(|n| n / 32), [7, 4, 4]);
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn wheat_draws_three_species_out_only_after_the_gate_opens() -> Result<()> {
    for (name, kind, post) in [("Chicken", 93, 85), ("Pig", 90, 113), ("Sheep", 91, 85)] {
        timeout(Duration::from_secs(12), async {
            let dir = tempfile::tempdir()?;
            seed_entities(dir.path(), vec![native_mob(name, [7.5, 4., 4.5], &[])])?;
            {
                let mut w = World::open(dir.path())?;
                let mut walls = vec![(p(7, 4, 5), 107, 0), (p(7, 4, 3), post, 0)];
                for x in [6, 8] {
                    for z in 3..=5 {
                        walls.push((p(x, 4, z), post, 0));
                    }
                }
                w.fixture_blocks(&walls)?;
                supplies(&w, "farmer", [7.5, 4., 9.5], &[(296, 1, 0)])?;
                supplies(&w, "watcher", [7.5, 4., 11.5], &[])?;
            }
            let game = Running::start(dir.path()).await?;
            let mut a = Peer::join(game.addr, "Farmer").await?;
            let mut b = Peer::join(game.addr, "Watcher").await?;
            let animal = a.mob().await?;
            assert_eq!((animal.kind, animal.id), (kind, b.mob().await?.id));
            environment::held(&mut a, 0, 296, 0).await?;
            tokio::time::sleep(Duration::from_millis(1800)).await;
            for peer in [&mut a, &mut b] {
                peer.fence().await?;
                let pos = peer.movement[&animal.id];
                assert!(pos[2] >= 4 * 32 && pos[2] < 176);
                assert_eq!(pos[1], 128);
            }
            a.use_face(7, 4, 5, 1).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([7, 4, 5], 107, 4).await?;
                let pos = peer.mob_position(animal.id, |pos| pos[2] > 208).await?;
                assert_eq!(pos[1], 128);
            }
            game.stop().await
        })
        .await??;
    }
    Ok(())
}
