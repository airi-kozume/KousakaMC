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
