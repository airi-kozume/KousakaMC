//! Replay the original bucket and bottle sequence with a second observer.
use super::{
    environment::{held, supplies},
    *,
};
use crate::{config::Mode, world::World};

async fn draw_water(creative: bool) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mode = if creative {
        Mode::Creative
    } else {
        Mode::Survival
    };
    {
        let w = World::open_mode(dir.path(), Some(mode))?;
        supplies(
            &w,
            "drawer",
            [14.5, 4., 7.5],
            &[
                (380, 1, 0),
                (326, 1, 0),
                (374, 4, 0),
                (325, 1, 0),
                (373, 1, 0),
                (326, 1, 0),
            ],
        )?;
        supplies(&w, "watcher", [16.5, 4., 7.5], &[])?;
    }
    let game = Running::configured(dir.path(), &[], Some(mode)).await?;
    let mut a = Peer::join(game.addr, "Drawer").await?;
    let mut b = Peer::join(game.addr, "Watcher").await?;
    for (slot, item, y, level) in [
        (0, 380, 3, 0),
        (1, 326, 4, 3),
        (5, 326, 4, 3),
        (3, 325, 4, 3),
        (2, 374, 4, 2),
        (4, 373, 4, 2),
    ] {
        held(&mut a, slot, item, 0).await?;
        a.use_face(15, y, 6, 1).await?;
        if slot <= 2 {
            for peer in [&mut a, &mut b] {
                peer.expect_change([15, 4, 6], 118, level).await?;
            }
        } else {
            a.fence().await?;
            b.fence().await?;
            for peer in [&a, &b] {
                assert_eq!(peer.at(15, 4, 6).meta, level);
            }
        }
        if slot == 1 {
            b.equipped(a.entity, 0, (if creative { 326 } else { 325 }, 0))
                .await?;
        }
    }
    game.stop().await?;
    let game = Running::configured(dir.path(), &[], Some(mode)).await?;
    let mut a = Peer::join(game.addr, "Drawer").await?;
    let mut b = Peer::join(game.addr, "Watcher").await?;
    assert_eq!(
        a.initial_inventory[37],
        Some((if creative { 326 } else { 325 }, 1, 0))
    );
    assert_eq!(a.initial_inventory[41], Some((326, 1, 0)));
    assert_eq!(a.initial_inventory[38], Some((374, 3, 0)));
    assert_eq!(
        a.initial_inventory[if creative { 42 } else { 36 }],
        Some((373, 1, 0))
    );
    for peer in [&a, &b] {
        assert_eq!(peer.at(15, 4, 6).meta, 2);
    }
    held(&mut a, 5, 326, 0).await?;
    a.use_face(15, 4, 6, 1).await?;
    for peer in [&mut a, &mut b] {
        peer.expect_change([15, 4, 6], 118, 3).await?;
    }
    held(&mut a, 2, 374, 0).await?;
    for level in [2, 1, 0] {
        a.use_face(15, 4, 6, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([15, 4, 6], 118, level).await?;
        }
    }
    b.equipped(a.entity, 0, (-1, 0)).await?;
    game.stop().await?;
    let w = World::open(dir.path())?;
    let inv = w.player("drawer")?.unwrap().1;
    assert!(inv.slots[38].is_none());
    assert_eq!(
        inv.slots.iter().flatten().filter(|s| s.id == 373).count(),
        5
    );
    Ok(())
}
#[tokio::test]
async fn survival_draws_three_bottles_per_bucket_across_restart() -> Result<()> {
    timeout(Duration::from_secs(25), draw_water(false)).await?
}
#[tokio::test]
async fn creative_keeps_the_water_bucket_but_spends_glass_bottles() -> Result<()> {
    timeout(Duration::from_secs(25), draw_water(true)).await?
}

#[tokio::test]
async fn a_pick_recovers_the_empty_item_from_a_full_cauldron() -> Result<()> {
    timeout(Duration::from_secs(14), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[(environment::p(15, 4, 6), 118, 3)])?;
            supplies(&w, "miner", [14.5, 4., 7.5], &[(257, 1, 0)])?;
            supplies(&w, "watcher", [16.5, 4., 7.5], &[])?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Miner").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        a.dig(15, 4, 6).await?;
        tokio::time::sleep(Duration::from_millis(900)).await;
        a.dig_status(15, 4, 6, 2).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([15, 4, 6], 0, 0).await?;
        }
        assert_eq!(
            a.spawned_item((380, 1, 0)).await?,
            b.spawned_item((380, 1, 0)).await?
        );
        game.stop().await
    })
    .await?
}
