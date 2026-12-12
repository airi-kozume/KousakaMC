use super::{
    environment::{held, p, supplies},
    *,
};
use crate::{config::Mode, world::World};

#[tokio::test]
async fn masons_set_upright_and_inverted_stairs_in_four_directions() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Mason").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        a.travel([15.5, 4., 8.5], false).await?;
        b.travel([16.5, 4., 8.5], false).await?;
        for (i, dir) in [2, 1, 3, 0].into_iter().enumerate() {
            let x = 14 + i as i32;
            redstone::face(&mut a, 90. * i as f32).await?;
            redstone::place(&mut a, 53, [x, 3, 6], 1).await?;
            redstone::place(&mut a, 1, [x, 4, 6], 1).await?;
            redstone::place(&mut a, 1, [x, 5, 6], 1).await?;
            a.dig(x, 5, 6).await?;
            redstone::place(&mut a, 67, [x, 6, 6], 0).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([x, 4, 6], 53, dir).await?;
                peer.expect_change([x, 5, 6], 67, dir | 4).await?;
            }
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let late = Peer::join(game.addr, "Helper").await?;
        for (i, dir) in [2, 1, 3, 0].into_iter().enumerate() {
            assert_eq!(late.at(14 + i as i32, 4, 6).meta, dir);
            assert_eq!(late.at(14 + i as i32, 5, 6).meta, dir | 4);
        }
        game.stop().await
    })
    .await?
}
#[tokio::test]
async fn masons_join_three_slab_types_keep_mismatches_separate_and_recover_halves() -> Result<()> {
    timeout(Duration::from_secs(25), async {
        let dir = tempfile::tempdir()?;
        {
            let mut world = World::open_mode(dir.path(), Some(Mode::Survival))?;
            world.fixture_blocks(&[(p(17, 6, 6), 1, 0)])?;
            supplies(
                &world,
                "mason",
                [15.5, 4., 8.5],
                &[(44, 2, 2), (44, 2, 5), (44, 2, 4), (44, 1, 1), (44, 1, 3)],
            )?;
            supplies(&world, "helper", [16.5, 4., 8.5], &[(278, 1, 0)])?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Mason").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        for (slot, dmg, x, y, face, tx, ty, id, meta) in [
            (0, 2, 15, 3, 1, 15, 4, 44, 2),
            (0, 2, 15, 4, 1, 15, 4, 43, 2),
            (1, 5, 17, 6, 0, 17, 5, 44, 13),
            (1, 5, 17, 5, 0, 17, 5, 43, 5),
            (2, 4, 15, 4, 5, 16, 4, 44, 4),
            (2, 4, 15, 4, 5, 16, 4, 43, 4),
            (3, 1, 14, 3, 1, 14, 4, 44, 1),
            (4, 3, 14, 4, 1, 14, 5, 44, 3),
        ] {
            held(&mut a, slot, 44, dmg).await?;
            a.use_face(x, y, 6, face).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([tx, ty, 6], id, meta).await?;
            }
        }
        game.stop().await?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Mason").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        assert!(a.initial_inventory[36..41].iter().all(Option::is_none));
        for (x, y, dmg) in [(15, 4, 2), (17, 5, 5), (16, 4, 4)] {
            for peer in [&a, &b] {
                let v = peer.at(x, y, 6);
                assert_eq!((v.id, i16::from(v.meta)), (43, dmg));
            }
            b.dig(x, y, 6).await?;
            tokio::time::sleep(Duration::from_millis(550)).await;
            b.dig_status(x, y, 6, 2).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([x, i32::from(y), 6], 0, 0).await?;
            }
            for _ in 0..2 {
                assert_eq!(
                    a.spawned_item((44, 1, dmg)).await?,
                    b.spawned_item((44, 1, dmg)).await?
                );
            }
        }
        game.stop().await
    })
    .await?
}
