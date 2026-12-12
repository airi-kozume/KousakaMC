//! Manual hinges and shared redstone control at a chunk boundary.
use super::*;

async fn pair(a: &mut Peer, b: &mut Peer, pos: [i32; 3], id: u8, meta: u8) -> Result<()> {
    for peer in [a, b] {
        peer.expect_change(pos, id, meta).await?;
    }
    Ok(())
}

#[tokio::test]
async fn builders_reverse_each_gate_and_remove_the_floor_before_rejoining() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        a.travel([15.5, 4., 7.5], false).await?;
        b.travel([16.5, 4., 7.5], false).await?;
        for i in 0..4u8 {
            let x = 14 + i32::from(i);
            redstone::face(&mut a, f32::from(i) * 90.).await?;
            redstone::place(&mut a, 107, [x, 3, 6], 1).await?;
            pair(&mut a, &mut b, [x, 4, 6], 107, i).await?;
            redstone::face(&mut b, f32::from(i) * 90. + 180.).await?;
            b.use_face(x, 4, 6, 1).await?;
            pair(&mut a, &mut b, [x, 4, 6], 107, (i ^ 2) | 4).await?;
            a.use_face(x, 4, 6, 1).await?;
            pair(&mut a, &mut b, [x, 4, 6], 107, i ^ 2).await?;
            a.dig(x, 3, 6).await?;
            pair(&mut a, &mut b, [x, 3, 6], 0, 0).await?;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let late = Peer::join(game.addr, "Helper").await?;
        for i in 0..4u8 {
            let gate = late.at(14 + i32::from(i), 4, 6);
            assert_eq!((gate.id, gate.meta), (107, i ^ 2));
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn both_hinges_follow_one_lever_and_the_trapdoor_loses_its_post() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        a.travel([14.5, 4., 8.5], false).await?;
        b.travel([17.5, 4., 8.5], false).await?;
        redstone::place(&mut a, 96, [16, 3, 7], 1).await?;
        a.fence().await?;
        assert_eq!(a.at(16, 4, 7).id, 0);
        redstone::place(&mut a, 1, [15, 3, 7], 1).await?;
        pair(&mut a, &mut b, [15, 4, 7], 1, 0).await?;
        redstone::place(&mut a, 96, [15, 4, 7], 5).await?;
        pair(&mut a, &mut b, [16, 4, 7], 96, 3).await?;
        for meta in [7, 3] {
            b.use_face(16, 4, 7, 1).await?;
            pair(&mut a, &mut b, [16, 4, 7], 96, meta).await?;
        }
        redstone::face(&mut a, 90.).await?;
        redstone::place(&mut a, 107, [16, 3, 5], 1).await?;
        pair(&mut a, &mut b, [16, 4, 5], 107, 1).await?;
        redstone::place(&mut a, 69, [16, 3, 6], 1).await?;
        b.change_at([16, 4, 6], 69).await?;
        for power in [4, 0, 4] {
            b.use_face(16, 4, 6, 1).await?;
            pair(&mut a, &mut b, [16, 4, 5], 107, 1 | power).await?;
            pair(&mut a, &mut b, [16, 4, 7], 96, 3 | power).await?;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        for peer in [&a, &b] {
            assert_eq!(peer.at(16, 4, 5).meta, 5);
            assert_eq!(peer.at(16, 4, 7).meta, 7);
        }
        a.dig(15, 4, 7).await?;
        pair(&mut a, &mut b, [16, 4, 7], 0, 0).await?;
        assert_eq!(
            a.spawned_item((96, 1, 0)).await?,
            b.spawned_item((96, 1, 0)).await?
        );
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn ladders_keep_wall_faces_across_restart_and_detach_as_individual_items() -> Result<()> {
    use crate::{config::Mode, world::World};
    use environment::{held, p, supplies};
    timeout(Duration::from_secs(24), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[
                (p(15, 4, 6), 5, 0),
                (p(13, 4, 8), 20, 0),
                (p(17, 4, 8), 44, 0),
            ])?;
            supplies(&w, "builder", [15.5, 4., 9.5], &[(65, 5, 0)])?;
            supplies(&w, "helper", [16.5, 4., 9.5], &[(258, 1, 0)])?;
        }
        let walls = [(15, 5, 2), (15, 7, 3), (14, 6, 4), (16, 6, 5)];
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        held(&mut a, 0, 65, 0).await?;
        a.use_face(15, 3, 8, 1).await?;
        for x in [13, 17] {
            a.use_face(x, 4, 8, 2).await?;
        }
        for (x, z, face) in walls {
            if face == 2 {
                a.use_face(x, 3, z, 1).await?;
            } else {
                a.use_face(15, 4, 6, face).await?;
            }
            pair(&mut a, &mut b, [x, 4, z], 65, face).await?;
        }
        game.stop().await?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        assert_eq!(a.initial_inventory[36], Some((65, 1, 0)));
        for peer in [&a, &b] {
            for (x, z, face) in walls {
                let ladder = peer.at(x, 4, z);
                assert_eq!((ladder.id, ladder.meta), (65, face));
            }
            for (x, z) in [(15, 8), (13, 7), (17, 7)] {
                assert_eq!(peer.at(x, 4, z).id, 0);
            }
        }
        held(&mut b, 0, 258, 0).await?;
        for (x, z) in [(16, 6), (15, 6)] {
            b.dig(x, 4, z).await?;
            tokio::time::sleep(Duration::from_millis(690)).await;
            b.dig_status(x, 4, z, 2).await?;
            pair(&mut a, &mut b, [x, 4, z], 0, 0).await?;
        }
        for (x, z, _) in &walls[..3] {
            pair(&mut a, &mut b, [*x, 4, *z], 0, 0).await?;
        }
        let mut seen = std::collections::HashSet::new();
        for _ in 0..4 {
            let drop = a.spawned_item((65, 1, 0)).await?;
            assert_eq!(drop, b.spawned_item((65, 1, 0)).await?);
            assert!(seen.insert(drop.0));
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn ladder_floor_click_finds_each_remaining_wall_in_order() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        let supports = [(8, 7, 2), (8, 5, 3), (9, 6, 4), (7, 6, 5)];
        for (x, z, _) in supports {
            redstone::place(&mut a, 1, [x, 3, z], 1).await?;
            pair(&mut a, &mut b, [x, 4, z], 1, 0).await?;
        }
        for (x, z, face) in supports {
            redstone::place(&mut a, 65, [8, 3, 6], 1).await?;
            pair(&mut a, &mut b, [8, 4, 6], 65, face).await?;
            b.dig(x, 4, z).await?;
            pair(&mut a, &mut b, [8, 4, 6], 0, 0).await?;
            assert_eq!(
                a.spawned_item((65, 1, 0)).await?,
                b.spawned_item((65, 1, 0)).await?
            );
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn hanging_vines_remember_their_wall_and_lose_only_unsupported_faces() -> Result<()> {
    use crate::{config::Mode, world::World};
    use environment::p;
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Creative))?;
            w.fixture_blocks(&[
                (p(15, 4, 6), 1, 0),
                (p(15, 5, 6), 1, 0),
                (p(16, 4, 5), 1, 0),
                (p(16, 4, 6), 106, 6),
                (p(14, 4, 6), 106, 8),
            ])?;
        }
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_VINES") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        a.travel([15.5, 4., 9.5], false).await?;
        b.travel([16.5, 4., 9.5], false).await?;
        redstone::place(&mut a, 106, [15, 5, 6], 5).await?;
        pair(&mut a, &mut b, [16, 5, 6], 106, 2).await?;
        b.dig(15, 4, 6).await?;
        pair(&mut a, &mut b, [14, 4, 6], 0, 0).await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        for peer in [&a, &b] {
            assert_eq!(peer.at(16, 4, 6).meta, 6);
            assert_eq!(peer.at(16, 5, 6).meta, 2);
        }
        a.dig(16, 5, 6).await?;
        pair(&mut a, &mut b, [16, 4, 6], 106, 4).await?;
        b.dig(16, 4, 5).await?;
        pair(&mut a, &mut b, [16, 4, 6], 0, 0).await?;
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn vines_change_faces_and_only_shears_recover_an_item() -> Result<()> {
    use crate::{config::Mode, world::World};
    use environment::{held, p, supplies};
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[
                (p(15, 4, 6), 1, 0),
                (p(16, 4, 7), 18, 4),
                (p(13, 4, 6), 20, 0),
                (p(17, 4, 6), 44, 0),
            ])?;
            supplies(&w, "builder", [15.5, 4., 9.5], &[(106, 6, 0)])?;
            supplies(&w, "helper", [16.5, 4., 9.5], &[(359, 1, 0)])?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        held(&mut a, 0, 106, 0).await?;
        for x in [13, 17] {
            a.use_face(x, 4, 6, 3).await?;
        }
        for (x, z, face, meta) in [(15, 5, 2, 1), (15, 7, 3, 4), (14, 6, 4, 8), (16, 6, 5, 2)] {
            a.use_face(15, 4, 6, face).await?;
            pair(&mut a, &mut b, [x, 4, z], 106, meta).await?;
        }
        a.use_face(16, 4, 7, 4).await?;
        pair(&mut a, &mut b, [15, 4, 7], 106, 8).await?;
        held(&mut b, 0, 359, 0).await?;
        for (peer, x) in [(&mut a, 14), (&mut b, 16)] {
            peer.dig(x, 4, 6).await?;
            tokio::time::sleep(Duration::from_millis(370)).await;
            peer.dig_status(x, 4, 6, 2).await?;
        }
        for x in [14, 16] {
            pair(&mut a, &mut b, [x, 4, 6], 0, 0).await?;
        }
        let drop = a.spawned_item((106, 1, 0)).await?;
        assert_eq!(drop, b.spawned_item((106, 1, 0)).await?);
        assert_eq!(drop.1[0].div_euclid(32), 16);
        game.stop().await?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let a = Peer::join(game.addr, "Builder").await?;
        let b = Peer::join(game.addr, "Helper").await?;
        assert_eq!(a.initial_inventory[36], Some((106, 1, 0)));
        assert_eq!(b.initial_inventory[36], Some((359, 1, 1)));
        for peer in [&a, &b] {
            assert_eq!(peer.at(15, 4, 7).meta, 8);
            for x in [13, 17] {
                assert_eq!(peer.at(x, 4, 7).id, 0);
            }
        }
        game.stop().await
    })
    .await?
}
