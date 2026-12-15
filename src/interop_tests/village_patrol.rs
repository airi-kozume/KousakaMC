//! A natural defender and an iron T assembled over the wire share a patrol.
use super::{
    encounters::{native_mob, seed_entities},
    environment::{p, supplies},
    *,
};
use crate::world::World;

async fn home(door: u8, base: u8, feet: u8, returns: bool) -> Result<()> {
    let dir = tempfile::tempdir()?;
    seed_entities(
        dir.path(),
        vec![native_mob("VillagerGolem", [7.5, 4., 6.5], &[])],
    )?;
    {
        let mut w = World::open(dir.path())?;
        // Keep the elevated resident's platform off the door's shade axis.
        let mut blocks = vec![
            (p(46, base - 1, 6), 1, 0),
            (p(44, feet - 1, 9), 1, 0),
            (p(46, base, 6), door, 1),
            (p(46, base + 1, 6), door, 8),
            (p(46, base + 3, 5), 1, 0),
        ];
        for (x, z) in [(43, 9), (45, 9), (44, 8), (44, 10)] {
            for y in feet..=feet + 1 {
                blocks.push((p(x, y, z), 20, 0));
            }
        }
        w.fixture_blocks(&blocks)?;
        supplies(&w, "maker", [7.5, 4., 9.5], &[])?;
        supplies(&w, "watcher", [44.5, f64::from(feet), 12.5], &[])?;
    }
    let game = Running::settings(dir.path(), &[], None, 3, false).await?;
    let mut a = Peer::join(game.addr, "Maker").await?;
    let mut b = Peer::join(game.addr, "Watcher").await?;
    let wild = a.mob().await?;
    assert_eq!(
        (wild.kind, wild.meta[&16], wild.id),
        (99, 0, b.mob().await?.id)
    );
    a.select(42, 0).await?;
    for y in [3, 4] {
        a.use_face(7, y, 12, 1).await?;
        a.expect_change([7, i32::from(y) + 1, 12], 42, 0).await?;
    }
    for (face, x) in [(4, 6), (5, 8)] {
        a.use_face(7, 5, 12, face).await?;
        a.expect_change([x, 5, 12], 42, 0).await?;
    }
    a.select(86, 0).await?;
    a.use_face(7, 5, 12, 1).await?;
    let built = a.mob().await?;
    assert_eq!(
        (built.kind, built.meta[&16], built.id),
        (99, 1, b.mob().await?.id)
    );
    b.select(383, 120).await?;
    b.use_face(44, feet - 1, 9, 1).await?;
    let resident = b.mob().await?;
    assert_eq!((resident.kind, resident.id), (120, a.mob().await?.id));
    if returns {
        for id in [wild.id, built.id] {
            tokio::try_join!(
                a.mob_position(id, |q| q[0] >= 16 * 32),
                b.mob_position(id, |q| q[0] >= 16 * 32)
            )?;
        }
    } else {
        tokio::time::sleep(Duration::from_secs(6)).await;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            for id in [wild.id, built.id] {
                assert!(peer.movement[&id][0] < 11 * 32);
            }
        }
    }
    game.stop().await?;
    let game = Running::settings(dir.path(), &[], None, 3, false).await?;
    let mut late = Peer::join(game.addr, "Watcher").await?;
    let mut origins = vec![];
    for _ in 0..3 {
        let m = late.mob().await?;
        if m.kind == 99 {
            origins.push(m.meta[&16]);
            assert_eq!(m.pos[0] >= 16 * 32, returns);
        }
    }
    origins.sort_unstable();
    assert_eq!(origins, vec![0, 1]);
    game.stop().await
}

#[tokio::test]
async fn golems_of_both_origins_walk_back_to_an_occupied_home() -> Result<()> {
    timeout(Duration::from_secs(33), home(64, 4, 4, true)).await?
}
#[tokio::test]
async fn an_iron_door_does_not_draw_in_guards() -> Result<()> {
    timeout(Duration::from_secs(18), home(71, 4, 4, false)).await?
}

#[tokio::test]
async fn guards_recognize_a_top_half_four_below_but_not_a_base_four_above() -> Result<()> {
    timeout(Duration::from_secs(33), home(64, 4, 9, true)).await??;
    timeout(Duration::from_secs(18), home(64, 8, 4, false)).await?
}
