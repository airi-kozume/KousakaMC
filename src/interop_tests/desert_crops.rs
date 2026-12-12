//! Survival farms with naturally growing stalks and hand-built columns.
use super::{
    environment::{held, p, supplies},
    *,
};
use crate::{
    config::Mode,
    inventory::{Item, PlayerState},
    play::Pose,
    world::World,
};

#[tokio::test]
async fn growers_stack_harvest_and_topple_four_block_columns_across_a_seam() -> Result<()> {
    timeout(Duration::from_secs(16), async {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        {
            let mut w = World::open_mode(dir, Some(Mode::Survival))?;
            w.fixture_blocks(&[
                (p(15, 3, 8), 12, 0),
                (p(15, 3, 11), 12, 0),
                (p(16, 3, 11), 9, 0),
                (p(12, 3, 8), 12, 0),
                (p(11, 4, 8), 1, 0),
                (p(14, 3, 10), 3, 0),
            ])?;
            supplies(&w, "grower", [13.5, 4., 9.5], &[(81, 4, 0), (338, 4, 0)])?;
            supplies(&w, "watcher", [17.5, 4., 9.5], &[(1, 1, 0)])?;
        }
        let game = Running::start(dir).await?;
        let mut a = Peer::join(game.addr, "Grower").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        for (slot, id, item, z) in [(0, 81, 81, 8), (1, 83, 338, 11)] {
            held(&mut a, slot, item, 0).await?;
            a.use_face(12, 3, 8, 1).await?;
            a.use_face(14, 3, 10, 1).await?;
            for y in 4..=7 {
                a.use_face(15, y - 1, z, 1).await?;
                for peer in [&mut a, &mut b] {
                    peer.expect_change([15, y.into(), z], id, 0).await?;
                    assert_eq!(peer.at(12, 4, 8).id, 0);
                    assert_eq!(peer.at(14, 4, 10).id, 0);
                }
            }
        }
        game.stop().await?;
        let game = Running::start(dir).await?;
        let mut a = Peer::join(game.addr, "Grower").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        assert!(a.initial_inventory[36..38].iter().all(Option::is_none));
        for peer in [&mut a, &mut b] {
            for y in 4..=7 {
                assert_eq!(peer.at(15, y, 8).id, 81);
                assert_eq!(peer.at(15, y, 11).id, 83);
            }
        }
        held(&mut b, 0, 1, 0).await?;
        b.use_face(16, 3, 8, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([16, 4, 8], 1, 0).await?;
        }
        a.dig(15, 4, 11).await?;
        for (z, kind) in [(8, 81), (11, 338)] {
            for peer in [&mut a, &mut b] {
                for y in 4..=7 {
                    peer.expect_change([15, y, z], 0, 0).await?;
                }
            }
            for _ in 0..4 {
                assert_eq!(
                    a.spawned_item((kind, 1, 0)).await?,
                    b.spawned_item((kind, 1, 0)).await?
                );
            }
            assert!(a.observed_drops(kind).await?.is_empty());
            assert!(b.observed_drops(kind).await?.is_empty());
        }
        game.stop().await?;
        let mut w = World::open(dir)?;
        w.load((0, 0))?;
        for z in [8, 11] {
            for y in 4..=7 {
                assert_eq!(w.block(p(15, y, z)), (0, 0));
            }
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn two_growers_see_new_tips_and_load_native_ages_after_restart() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        {
            let mut w = World::open_mode(dir, Some(Mode::Survival))?;
            for (x, id) in [(12, 81), (15, 83)] {
                let mut blocks = vec![];
                for z in [6, 8, 10] {
                    blocks.push((p(x, 3, z), 12, 0));
                    if id == 83 {
                        blocks.push((p(x + 1, 3, z), 9, 0));
                    }
                    blocks.push((p(x, 4, z), id, if z == 6 { 14 } else { 15 }));
                }
                blocks.extend([
                    (p(x, 5, 8), id, 0),
                    (p(x, 6, 8), id, 15),
                    (p(x, 5, 10), 1, 0),
                ]);
                w.fixture_blocks(&blocks)?;
            }
            supplies(&w, "grower", [13.5, 4., 7.5], &[])?;
            supplies(&w, "watcher", [14.5, 4., 9.5], &[])?;
        }
        let game = Running::start(dir).await?;
        let mut a = Peer::join(game.addr, "Grower").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        let srv = game.state.upgrade().unwrap();
        for seed in 12529..12609 {
            srv.replay_plant_ticks(seed)?;
        }
        for peer in [&mut a, &mut b] {
            for (x, id) in [(12, 81), (15, 83)] {
                peer.expect_change([x, 5, 6], id, 0).await?;
                peer.fence().await?;
                assert!(!peer.queued_change([x, 4, 6], id));
                assert_eq!(peer.at(x, 7, 8).id, 0);
                assert_eq!(peer.at(x, 5, 10).id, 1);
            }
        }
        drop(srv);
        game.stop().await?;
        let game = Running::start(dir).await?;
        let late = Peer::join(game.addr, "Late").await?;
        for (x, id) in [(12, 81), (15, 83)] {
            assert_eq!(late.at(x, 4, 6).meta, 0);
            assert_eq!(late.at(x, 5, 6).id, id);
            assert_eq!(late.at(x, 6, 8).meta, 15);
            assert_eq!(late.at(x, 7, 8).id, 0);
            assert_eq!(late.at(x, 4, 10).meta, 15);
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_cactus_grazes_bare_skin_then_wears_an_iron_suit() -> Result<()> {
    timeout(Duration::from_secs(16), async {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        {
            let mut w = World::open_mode(dir, Some(Mode::Survival))?;
            w.fixture_blocks(&[(p(10, 3, 8), 12, 0), (p(10, 4, 8), 81, 0)])?;
            for (name, x) in [("grower", 9.7), ("watcher", 11.5)] {
                let mut inv = PlayerState::empty();
                inv.life.food = 16;
                if name == "watcher" {
                    for (slot, id) in inv.slots[5..9].iter_mut().zip(306..=309) {
                        *slot = Some(Item::new(id, 1, 0));
                    }
                }
                w.save_player(
                    name,
                    &Pose {
                        pos: [x, 4., 8.5],
                        look: [0.; 2],
                    },
                    &inv,
                )?;
            }
        }
        let game = Running::start(dir).await?;
        let mut a = Peer::join(game.addr, "Grower").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        tokio::time::sleep(Duration::from_millis(3350)).await;
        a.fence().await?;
        assert_eq!(a.vitals.unwrap().0, 20);
        a.step([9.75, 4., 8.5], true).await?;
        assert_eq!(a.health().await?.0, 19);
        let start = std::time::Instant::now();
        b.status(a.entity, 2).await?;
        assert_eq!(a.health().await?.0, 18);
        assert!((0.37..0.9).contains(&start.elapsed().as_secs_f64()));
        b.status(a.entity, 2).await?;
        a.step([9.5, 4., 8.5], true).await?;
        b.step([10.5, 4.9375, 8.5], true).await?;
        for _ in 0..3 {
            a.status(b.entity, 2).await?;
        }
        b.step([11.5, 4., 8.5], true).await?;
        b.fence().await?;
        assert_eq!(b.vitals.unwrap().0, 19);
        game.stop().await?;
        let w = World::open(dir)?;
        let (_, inv) = w.player("watcher")?.unwrap();
        for piece in &inv.slots[5..9] {
            assert_eq!(piece.as_ref().unwrap().damage, 3);
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn removing_irrigation_breaks_cane_on_neighbor_update_or_next_random_tick() -> Result<()> {
    timeout(Duration::from_secs(14), async {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        {
            let mut w = World::open_mode(dir, Some(Mode::Survival))?;
            w.fixture_blocks(&[
                (p(16, 3, 8), 9, 0),
                (p(15, 3, 8), 2, 0),
                (p(16, 3, 9), 3, 0),
                (p(17, 3, 11), 12, 0),
                (p(17, 4, 11), 81, 0),
            ])?;
            supplies(&w, "grower", [14.5, 4., 10.5], &[(338, 2, 0)])?;
            supplies(&w, "watcher", [18.5, 4., 9.5], &[(1, 2, 0)])?;
        }
        let game = Running::start(dir).await?;
        let mut a = Peer::join(game.addr, "Grower").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        held(&mut a, 0, 338, 0).await?;
        held(&mut b, 0, 1, 0).await?;
        for (x, z) in [(15, 8), (16, 9)] {
            a.use_face(x, 3, z, 1).await?;
            b.expect_change([x, 4, z], 83, 0).await?;
        }
        b.use_face(16, 2, 8, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([16, 3, 8], 1, 0).await?;
            // The water cell was diagonally below the cane. Its replacement
            // packet precedes either method of removing the unsupported crop.
            assert_eq!(peer.at(15, 4, 8).id, 83);
            assert_eq!(peer.at(16, 4, 9).id, 83);
        }
        b.use_face(14, 3, 8, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([15, 4, 8], 0, 0).await?;
        }
        let srv = game.state.upgrade().unwrap();
        for seed in 12529..12589 {
            srv.replay_plant_ticks(seed)?;
        }
        drop(srv);
        for peer in [&mut a, &mut b] {
            peer.expect_change([16, 4, 9], 0, 0).await?;
            for _ in 0..2 {
                peer.spawned_item((338, 1, 0)).await?;
            }
            assert!(peer.observed_drops(338).await?.is_empty());
        }
        a.dig(17, 4, 11).await?;
        a.dig_status(17, 4, 11, 2).await?;
        // The early finish correction reveals the live growth nibble.
        let age = a.change_at([17, 4, 11], 81).await?;
        assert!((1..=15).contains(&age));
        for peer in [&mut a, &mut b] {
            peer.expect_change([17, 4, 11], 0, 0).await?;
            peer.spawned_item((81, 1, 0)).await?;
        }
        game.stop().await
    })
    .await?
}
