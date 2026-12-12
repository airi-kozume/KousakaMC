//! Manually placed snow and replacement clicks across a chunk boundary.
use super::*;
use crate::{config::Mode, world::World};
use environment::{held, p, supplies};

#[tokio::test]
async fn one_layer_spends_one_item_and_disappears_without_snowballs_on_support_loss() -> Result<()>
{
    timeout(Duration::from_secs(14), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[
                (p(13, 4, 7), 85, 0),
                (p(14, 4, 7), 20, 0),
                (p(15, 4, 7), 44, 8),
                (p(16, 4, 7), 53, 6),
                (p(17, 4, 7), 79, 0),
                (p(18, 4, 7), 113, 0),
                (p(15, 4, 9), 1, 0),
                (p(16, 4, 9), 18, 4),
            ])?;
            supplies(&w, "packer", [15.5, 4., 5.5], &[(78, 10, 7), (278, 1, 0)])?;
            supplies(&w, "reader", [17.5, 4., 5.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Packer").await?;
        let mut b = Peer::join(game.addr, "Reader").await?;
        for x in 13..=18 {
            a.use_face(x, 4, 7, 1).await?;
        }
        for x in [15, 16] {
            a.use_face(x, 4, 9, 1).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([x, 5, 9], 78, 0).await?;
            }
            a.use_face(x, 5, 9, 1).await?;
            a.use_face(x, 4, 9, 1).await?;
        }
        a.fence().await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Packer").await?;
        let mut b = Peer::join(game.addr, "Reader").await?;
        assert_eq!(a.initial_inventory[36], Some((78, 8, 7)));
        for peer in [&a, &b] {
            for x in 13..=18 {
                assert_eq!(peer.at(x, 5, 7).id, 0);
            }
            for x in [15, 16] {
                let snow = peer.at(x, 5, 9);
                assert_eq!((snow.id, snow.meta, peer.at(x, 6, 9).id), (78, 0, 0));
            }
        }
        held(&mut a, 1, 278, 0).await?;
        enchanted_tools::mine(&mut a, [15, 4, 9]).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([15, 5, 9], 0, 0).await?;
            peer.spawned_item((4, 1, 0)).await?;
            assert!(peer.observed_drops(332).await?.is_empty());
            assert!(!peer.saw_drop(78));
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let reader = Peer::join(game.addr, "Reader").await?;
        assert_eq!((reader.at(15, 5, 9).id, reader.at(16, 5, 9).id), (0, 78));
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn snow_clicks_distinguish_the_layer_from_an_adjacent_wall() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[
                (p(13, 4, 8), 78, 0),
                (p(14, 4, 8), 78, 0),
                (p(15, 4, 8), 1, 0),
                (p(16, 4, 8), 78, 0),
                (p(17, 4, 8), 78, 0),
                (p(18, 4, 8), 78, 0),
                (p(15, 4, 9), 1, 0),
                (p(16, 4, 9), 78, 0),
            ])?;
            supplies(
                &w,
                "builder",
                [15.5, 4., 5.5],
                &[
                    (1, 2, 0),
                    (44, 2, 0),
                    (331, 2, 0),
                    (50, 3, 0),
                    (323, 1, 0),
                    (324, 1, 0),
                ],
            )?;
            supplies(&w, "reader", [17.5, 4., 5.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Reader").await?;
        for (slot, id, x, side) in [(4, 323, 16, 1), (5, 324, 16, 1), (2, 331, 15, 5)] {
            held(&mut a, slot, id, 0).await?;
            a.use_face(x, 4, 8, side).await?;
        }
        let cases = [
            (0, 1, 13, 8, 5, 13, 1, 0),
            (1, 44, 14, 8, 0, 14, 44, 0),
            (2, 331, 17, 8, 5, 17, 55, 0),
            (4, 323, 15, 8, 5, 16, 68, 5),
            (3, 50, 18, 8, 5, 18, 50, 5),
            (3, 50, 15, 9, 5, 16, 50, 1),
        ];
        for (slot, item, x, z, side, dest, id, meta) in cases {
            held(&mut a, slot, item, 0).await?;
            a.use_face(x, 4, z, side).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([dest, 4, z], id, meta).await?;
            }
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let a = Peer::join(game.addr, "Builder").await?;
        let b = Peer::join(game.addr, "Reader").await?;
        assert_eq!(a.initial_inventory[38], Some((331, 1, 0)));
        assert_eq!(a.initial_inventory[40], None);
        assert_eq!(a.initial_inventory[41], Some((324, 1, 0)));
        for peer in [&a, &b] {
            for (_, _, _, z, _, dest, id, meta) in cases {
                let block = peer.at(dest, 4, z);
                assert_eq!(
                    (block.id, block.meta, peer.at(dest, 5, z).id),
                    (u16::from(id), meta, 0)
                );
            }
        }
        game.stop().await
    })
    .await?
}
