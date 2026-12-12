//! Build a final shelter, then watch the occupied village adopt a defender.
use super::{
    environment::{p, supplies},
    *,
};
use crate::world::World;

fn settlement(dir: &Path, n: usize, door: u8, cover: &[i32]) -> Result<()> {
    encounters::seed_entities(
        dir,
        (0..n)
            .map(|i| {
                encounters::native_mob(
                    "Villager",
                    [6.5 + (i % 4) as f64, 4., 6.5 + (i / 4) as f64],
                    &[],
                )
            })
            .collect(),
    )?;
    let mut world = World::open(dir)?;
    let mut blocks = vec![];
    for x in 2..=11 {
        for (z, side, roof) in [(1, 1, 0), (15, 3, 16)] {
            blocks.push((p(x, 4, z), 64, side));
            blocks.push((p(x, 5, z), 64, 8));
            blocks.push((p(x, 7, roof), 1, 0));
        }
    }
    blocks.push((p(12, 4, 1), door, 1));
    blocks.push((p(12, 5, 1), door, 8));
    for &z in cover {
        blocks.push((p(12, 7, z), 1, 0));
    }
    for i in 5..=10 {
        for y in 4..=5 {
            for edge in [5, 10] {
                blocks.push((p(edge, y, i), 20, 0));
                if !matches!(i, 5 | 10) {
                    blocks.push((p(i, y, edge), 20, 0));
                }
            }
        }
    }
    world.fixture_blocks(&blocks)?;
    supplies(&world, "builder", [11.5, 4., 3.5], &[])?;
    supplies(&world, "witness", [10.5, 4., 3.5], &[])?;
    Ok(())
}

#[tokio::test]
async fn shelter_last_wooden_door_to_gain_one_wild_guardian() -> Result<()> {
    timeout(Duration::from_secs(30), async {
        let dir = tempfile::tempdir()?;
        settlement(dir.path(), 16, 64, &[])?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Witness").await?;
        for peer in [&mut a, &mut b] {
            for _ in 0..16 {
                assert_eq!(peer.mob().await?.kind, 120);
            }
            assert_eq!(peer.at(12, 7, 0).id, 0);
        }
        // This draw passes the opportunity roll and chooses a clear site at 12,4,13.
        let seed = 66270;
        let replay = || game.state.upgrade().unwrap().replay_guardians(seed);
        assert!(!replay()?);
        a.select(1, 0).await?;
        a.use_face(11, 7, 0, 5).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([12, 7, 0], 1, 0).await?;
        }
        // A spontaneous successful roll after placement is also valid.
        replay()?;
        let g = a.mob().await?;
        let seen = b.mob().await?;
        assert_eq!((g.kind, g.meta[&16]), (99, 0));
        assert_eq!((seen.id, seen.pos, seen.meta[&16]), (g.id, g.pos, 0));
        assert_eq!(g.pos[1], 4 * 32);
        assert!(!game.state.upgrade().unwrap().replay_guardians(102231)?);
        game.stop().await?;
        {
            let mut w = World::open(dir.path())?;
            w.view(1, (0, 0), 2, &Default::default())?;
            assert_eq!(w.loaded_mobs().filter(|m| m.kind == 99).count(), 1);
        }
        let game = Running::start(dir.path()).await?;
        for name in ["Witness", "Builder"] {
            let mut peer = Peer::join(game.addr, name).await?;
            let mut guardians = 0;
            for _ in 0..17 {
                let mob = peer.mob().await?;
                if mob.kind == 99 {
                    assert_eq!(mob.meta[&16], 0);
                    guardians += 1;
                } else {
                    assert_eq!(mob.kind, 120);
                }
            }
            assert_eq!(guardians, 1);
            assert_eq!(peer.at(12, 7, 0).id, 1);
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn iron_balanced_sky_distant_cover_and_sparse_population_do_not_qualify() -> Result<()> {
    for (n, door, cover, spawn) in [
        (16, 71, &[0][..], false),
        (16, 64, &[0, 2], false),
        (16, 64, &[-5], false),
        (15, 64, &[0], false),
        (16, 64, &[-4], true),
    ] {
        let dir = tempfile::tempdir()?;
        settlement(dir.path(), n, door, cover)?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Witness").await?;
        for peer in [&mut a, &mut b] {
            for _ in 0..n {
                assert_eq!(peer.mob().await?.kind, 120);
            }
            assert_eq!(peer.at(12, 4, 1).id, u16::from(door));
            for &z in cover {
                assert_eq!(peer.at(12, 7, z).id, 1);
            }
        }
        let appeared = game.state.upgrade().unwrap().replay_guardians(66270)?;
        if spawn {
            let new = a.mob().await?;
            assert_eq!((new.kind, b.mob().await?.id), (99, new.id));
        } else {
            assert!(!appeared);
        }
        game.stop().await?;
    }
    Ok(())
}
