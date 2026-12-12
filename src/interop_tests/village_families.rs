//! Two egg villagers, on opposite sides of a seam, await space in their village.
use super::{
    environment::{p, supplies},
    *,
};
use crate::world::World;

async fn household(remove_roof: bool) -> Result<()> {
    let dir = tempfile::tempdir()?;
    {
        let mut w = World::open(dir.path())?;
        let mut blocks = vec![];
        for x in 2..=13 {
            blocks.push((p(x, 4, 1), 64, 1));
            blocks.push((p(x, 5, 1), 64, 8));
            if (5..=12).contains(&x) {
                blocks.push((p(x, 7, 0), 1, 0));
            }
        }
        for x in 14..=17 {
            for z in 4..=6 {
                if z != 5 || matches!(x, 14 | 17) {
                    for y in [4, 5] {
                        blocks.push((p(x, y, z), 20, 0));
                    }
                }
            }
        }
        w.fixture_blocks(&blocks)?;
        supplies(&w, "builder", [13.5, 4., 3.5], &[])?;
        supplies(&w, "neighbor", [14.5, 4., 3.5], &[])?;
    }
    let game = Running::start(dir.path()).await?;
    let mut a = Peer::join(game.addr, "Builder").await?;
    let mut b = Peer::join(game.addr, "Neighbor").await?;
    a.select(383, 120).await?;
    let mut parents = Vec::new();
    for x in [15, 16] {
        a.use_face(x, 3, 5, 1).await?;
        let v = a.mob().await?;
        assert_eq!((v.kind, v.meta[&12], b.mob().await?.id), (120, 0, v.id));
        parents.push(v.id);
    }
    let pair = || game.state.upgrade().unwrap().replay_village_pair(32);
    assert!(!pair()?);
    a.select(1, 0).await?;
    a.use_face(12, 7, 0, 5).await?;
    for peer in [&mut a, &mut b] {
        peer.expect_change([13, 7, 0], 1, 0).await?;
    }
    assert!(pair()?);
    if remove_roof {
        b.dig(13, 7, 0).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([13, 7, 0], 0, 0).await?;
        }
        // Wait for the running pair to notice the house was lost at birth.
        while pair()? {
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        game.stop().await?;
        let mut w = World::open(dir.path())?;
        w.view(1, (0, 0), 2, &Default::default())?;
        assert_eq!(w.loaded_mobs().filter(|m| m.kind == 120).count(), 2);
        return Ok(());
    }
    let child = a.mob().await?;
    let seen = b.mob().await?;
    assert_eq!(
        (child.kind, child.id, child.meta[&16]),
        (120, seen.id, seen.meta[&16])
    );
    assert!((0..=4).contains(&child.meta[&16]));
    for v in [&child, &seen] {
        assert!((-24000..-23900).contains(&v.meta[&12]));
    }
    for peer in [&mut a, &mut b] {
        for &id in &parents {
            peer.field_matches(id, 12, |age| (5800..=6000).contains(&age))
                .await?;
        }
    }
    // Give the family capacity for a fourth villager. The cooldown alone must
    // now prevent another immediate pairing, including after a restart.
    for x in (4..=12).rev() {
        a.step([f64::from(x) + 0.5, 4., 3.5], true).await?;
    }
    for x in (2..=4).rev() {
        a.use_face(x + 1, 7, 0, 4).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([x, 7, 0], 1, 0).await?;
        }
    }
    assert!(!pair()?);
    game.stop().await?;
    let game = Running::start(dir.path()).await?;
    for name in ["Builder", "Neighbor"] {
        let mut peer = Peer::join(game.addr, name).await?;
        for x in 2..=13 {
            assert_eq!(peer.at(x, 7, 0).id, 1);
        }
        let mut ages = vec![];
        for _ in 0..3 {
            let v = peer.mob().await?;
            assert_eq!(v.kind, 120);
            if v.meta[&12] < 0 {
                assert_eq!(v.meta[&16], child.meta[&16]);
            }
            ages.push(v.meta[&12]);
        }
        ages.sort_unstable();
        assert!(
            (-24000..-23500).contains(&ages[0])
                && (5500..=6000).contains(&ages[1])
                && (5500..=6000).contains(&ages[2]),
            "{ages:?}"
        );
    }
    assert!(!game.state.upgrade().unwrap().replay_village_pair(32)?);
    game.stop().await
}

#[tokio::test]
async fn villagers_have_a_child_after_the_ninth_house_and_keep_cooldowns() -> Result<()> {
    timeout(Duration::from_secs(40), household(false)).await?
}

#[tokio::test]
async fn removing_the_ninth_roof_before_birth_prevents_growth() -> Result<()> {
    timeout(Duration::from_secs(40), household(true)).await?
}
