//! Protocol-29 leaf drops, metadata and decay across a chunk seam.
use super::*;
use crate::{config::Mode, world::World};
use enchanted_tools::{equip, mine, tool};
use environment::{held, p, supplies};

#[tokio::test]
async fn shears_and_silk_touch_return_different_metadata_for_all_four_species() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            supplies(
                &w,
                "grower",
                [15.5, 4., 5.5],
                &[(18, 2, 0), (18, 2, 1), (18, 2, 2), (18, 2, 3)],
            )?;
            equip(
                &w,
                "cutter",
                [16.5, 4., 5.5],
                vec![tool(359, &[])?, tool(278, &[(33, 1)])?],
            )?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Grower").await?;
        let mut b = Peer::join(game.addr, "Cutter").await?;
        for (slot, item) in [(0, 359), (1, 278)] {
            held(&mut b, slot, item, 0).await?;
            for species in 0..4 {
                let x = 14 + i32::from(species);
                let at = [x, 4, 8];
                held(&mut a, species, 18, species.into()).await?;
                a.use_face(x, 3, 8, 1).await?;
                for peer in [&mut a, &mut b] {
                    peer.expect_change(at, 18, species + 4).await?;
                }
                if slot == 0 {
                    b.dig(x, 4, 8).await?;
                } else {
                    mine(&mut b, at).await?;
                }
                for peer in [&mut a, &mut b] {
                    peer.expect_change(at, 0, 0).await?;
                }
                let stack = (18, 1, i16::from(species + 4 * slot));
                let drop = a.spawned_item(stack).await?;
                assert_eq!(drop, b.spawned_item(stack).await?);
            }
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let a = Peer::join(game.addr, "Grower").await?;
        let b = Peer::join(game.addr, "Cutter").await?;
        assert!(a.initial_inventory[36..40].iter().all(Option::is_none));
        assert_eq!(b.initial_inventory[36], Some((359, 1, 4)));
        assert_eq!(b.initial_inventory[37], Some((278, 1, 4)));
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_cut_canopy_marks_diagonals_and_rechecks_only_natural_leaves() -> Result<()> {
    timeout(Duration::from_secs(30), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[
                (p(15, 4, 8), 17, 0),
                // Four horizontal steps to a second supporting log.
                (p(16, 4, 8), 18, 2),
                (p(17, 4, 8), 18, 2),
                (p(18, 4, 8), 18, 2),
                (p(19, 4, 8), 18, 2),
                (p(20, 4, 8), 17, 0),
                // A placed corner, an out-of-range control and isolated leaves.
                (p(19, 8, 12), 18, 7),
                (p(20, 8, 12), 18, 7),
                (p(16, 6, 11), 18, 1),
                (p(8, 6, 11), 18, 1),
                // A single cut leaf touches a diagonal at radius one only.
                (p(15, 5, 5), 18, 0),
                (p(16, 6, 4), 18, 4),
                (p(17, 6, 4), 18, 4),
            ])?;
            supplies(&w, "logger", [15.5, 4., 6.5], &[(359, 1, 0), (279, 1, 0)])?;
            supplies(&w, "scout", [17.5, 4., 6.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Logger").await?;
        let mut b = Peer::join(game.addr, "Scout").await?;
        a.dig(15, 5, 5).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([15, 5, 5], 0, 0).await?;
        }
        let guest = Peer::join(game.addr, "Visitor").await?;
        assert_eq!((guest.at(16, 6, 4).meta, guest.at(17, 6, 4).meta), (12, 4));
        drop(guest);
        held(&mut a, 1, 279, 0).await?;
        mine(&mut a, [15, 4, 8]).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([15, 4, 8], 0, 0).await?;
            peer.fence().await?;
            assert_eq!(peer.at(19, 8, 12).meta, 7);
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Logger").await?;
        let mut b = Peer::join(game.addr, "Scout").await?;
        for peer in [&a, &b] {
            assert_eq!((peer.at(19, 8, 12).meta, peer.at(20, 8, 12).meta), (15, 7));
            let isolated = peer.at(16, 6, 11);
            assert!(isolated.id == 0 || (isolated.id, isolated.meta) == (18, 9));
        }
        let state = game.state.upgrade().unwrap();
        for seed in 12529..12669 {
            state.replay_plant_ticks(seed)?;
        }
        for peer in [&mut a, &mut b] {
            if peer.at(16, 6, 11).id != 0 {
                peer.expect_change([16, 6, 11], 0, 0).await?;
            }
        }
        drop(state);
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let a = Peer::join(game.addr, "Logger").await?;
        let b = Peer::join(game.addr, "Scout").await?;
        for peer in [&a, &b] {
            assert_eq!(peer.at(16, 6, 11).id, 0);
            for x in 16..=19 {
                let leaf = peer.at(x, 4, 8);
                assert_eq!((leaf.id, leaf.meta), (18, 2));
            }
            assert_eq!((peer.at(8, 6, 11).id, peer.at(8, 6, 11).meta), (18, 1));
            assert_eq!((peer.at(19, 8, 12).meta, peer.at(20, 8, 12).meta), (15, 7));
        }
        game.stop().await
    })
    .await?
}
