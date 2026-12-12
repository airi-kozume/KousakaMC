//! Probe direct and alternate torch supports over protocol 29.
use super::*;
use crate::{config::Mode, world::World};
use environment::{held, p, supplies};

#[tokio::test]
async fn both_torch_types_keep_valid_support_and_drop_from_mined_posts() -> Result<()> {
    for (torch, post, tool) in [(50, 85, 279), (76, 113, 278)] {
        timeout(Duration::from_secs(15), supports(torch, post, tool)).await??;
    }
    Ok(())
}

async fn supports(torch: u8, post: u8, tool: i16) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let id = i16::from(torch);
    {
        let mut world = World::open_mode(dir.path(), Some(Mode::Survival))?;
        world.fixture_blocks(&[
            (p(15, 4, 7), post, 0),
            (p(16, 3, 7), 0, 0),
            (p(13, 4, 9), 20, 0),
            (p(15, 4, 10), 53, 6),
            (p(17, 4, 9), 44, 8),
            (p(18, 4, 7), 102, 0),
        ])?;
        supplies(
            &world,
            "builder",
            [15.5, 4., 5.5],
            &[(id, 8, 0), (tool, 1, 0)],
        )?;
        supplies(&world, "watcher", [17.5, 4., 5.5], &[])?;
    }
    let game = Running::start(dir.path()).await?;
    let mut a = Peer::join(game.addr, "Builder").await?;
    let mut b = Peer::join(game.addr, "Watcher").await?;
    for (x, z, side) in [(15, 7, 5), (17, 9, 1), (18, 7, 1)] {
        a.use_face(x, 4, z, side).await?;
    }
    for (x, z, side, target) in [
        (15, 7, 1, [15, 5, 7]),
        (15, 7, 4, [14, 4, 7]),
        (13, 9, 1, [13, 5, 9]),
        (15, 10, 1, [15, 5, 10]),
    ] {
        a.use_face(x, 4, z, side).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change(target, torch, 5).await?;
        }
    }
    game.stop().await?;
    let game = Running::start(dir.path()).await?;
    let mut a = Peer::join(game.addr, "Builder").await?;
    let mut b = Peer::join(game.addr, "Watcher").await?;
    assert_eq!(a.initial_inventory[36], Some((id, 4, 0)));
    for peer in [&a, &b] {
        for (x, y, z) in [(16, 4, 7), (17, 5, 9), (18, 5, 7)] {
            assert_eq!(peer.at(x, y, z).id, 0);
        }
        for (x, y, z) in [(15, 5, 7), (14, 4, 7), (13, 5, 9), (15, 5, 10)] {
            let block = peer.at(x, y, z);
            assert_eq!(
                (block.id, block.meta, block.light),
                (u16::from(torch), 5, if torch == 50 { 14 } else { 7 })
            );
        }
    }
    held(&mut a, 1, tool, 0).await?;
    enchanted_tools::mine(&mut a, [15, 4, 7]).await?;
    for peer in [&mut a, &mut b] {
        peer.expect_change([15, 4, 7], 0, 0).await?;
        peer.expect_change([15, 5, 7], 0, 0).await?;
    }
    let drop = a.spawned_item((id, 1, 0)).await?;
    assert_eq!(drop, b.spawned_item((id, 1, 0)).await?);
    game.stop().await?;
    let game = Running::start(dir.path()).await?;
    let b = Peer::join(game.addr, "Watcher").await?;
    assert_eq!(b.at(15, 5, 7).id, 0);
    assert!(b.at(15, 5, 7).light < if torch == 50 { 14 } else { 7 });
    assert_eq!(b.at(14, 4, 7).id, u16::from(torch));
    game.stop().await
}

#[tokio::test]
async fn a_ceiling_click_prefers_each_remaining_wall_then_the_floor() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        let walls = [(14, 8), (16, 8), (15, 7), (15, 9)];
        {
            let mut world = World::open(dir.path())?;
            let mut blocks = vec![(p(15, 5, 8), 1, 0)];
            blocks.extend(walls.map(|(x, z)| (p(x, 4, z), 1, 0)));
            world.fixture_blocks(&blocks)?;
            supplies(&world, "builder", [15.5, 4., 5.5], &[])?;
            supplies(&world, "watcher", [17.5, 4., 5.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        a.select(50, 0).await?;
        let target = [15, 4, 8];
        for i in 0..5u8 {
            a.use_face(15, 5, 8, 0).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change(target, 50, i + 1).await?;
            }
            if i < 4 {
                let (x, z) = walls[usize::from(i)];
                a.dig(x, 4, z).await?;
            } else {
                a.dig(15, 3, 8).await?;
            }
            for peer in [&mut a, &mut b] {
                peer.expect_change(target, 0, 0).await?;
            }
        }
        a.use_face(15, 5, 8, 0).await?;
        a.fence().await?;
        let guest = Peer::join(game.addr, "Visitor").await?;
        assert_eq!(guest.at(15, 4, 8).id, 0);
        assert_eq!(guest.at(15, 4, 8).light, 0);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn levers_and_buttons_require_the_clicked_face_despite_an_alternate_wall() -> Result<()> {
    for id in [69, 77] {
        timeout(Duration::from_secs(15), switch_support(id)).await??;
    }
    Ok(())
}

async fn switch_support(id: u8) -> Result<()> {
    let dir = tempfile::tempdir()?;
    {
        let mut world = World::open_mode(dir.path(), Some(Mode::Survival))?;
        let mut blocks = vec![];
        for (z, post) in [(6, 89), (8, 46), (10, 1), (12, 86)] {
            blocks.push((p(15, 4, z), post, 0));
            blocks.push((p(17, 4, z), 1, 0));
        }
        world.fixture_blocks(&blocks)?;
        supplies(
            &world,
            "builder",
            [14.5, 4., 8.5],
            &[(id.into(), 4, 0), (278, 1, 0)],
        )?;
        supplies(&world, "watcher", [17.5, 4., 5.5], &[])?;
    }
    let game = Running::start(dir.path()).await?;
    let mut a = Peer::join(game.addr, "Builder").await?;
    let mut b = Peer::join(game.addr, "Watcher").await?;
    for z in [6, 8, 10, 12] {
        a.use_face(15, 4, z, 5).await?;
        if z >= 10 {
            for peer in [&mut a, &mut b] {
                peer.expect_change([16, 4, z], id, 1).await?;
            }
        }
    }
    a.use_face(16, 4, 10, 1).await?;
    for peer in [&mut a, &mut b] {
        peer.expect_change([16, 4, 10], id, 9).await?;
    }
    held(&mut a, 1, 278, 0).await?;
    enchanted_tools::mine(&mut a, [15, 4, 10]).await?;
    for peer in [&mut a, &mut b] {
        peer.expect_change([16, 4, 10], 0, 0).await?;
    }
    let drop = a.spawned_item((id.into(), 1, 0)).await?;
    assert_eq!(drop, b.spawned_item((id.into(), 1, 0)).await?);
    game.stop().await?;
    let game = Running::start(dir.path()).await?;
    let a = Peer::join(game.addr, "Builder").await?;
    let b = Peer::join(game.addr, "Watcher").await?;
    assert_eq!(a.initial_inventory[36], Some((id.into(), 2, 0)));
    for peer in [&a, &b] {
        for z in [6, 8, 10] {
            assert_eq!(peer.at(16, 4, z).id, 0);
        }
        assert_eq!(peer.at(16, 4, 12).id, u16::from(id));
    }
    game.stop().await
}
