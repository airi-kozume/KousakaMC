//! Floor component mounts and drops through support loss.
use super::*;
use crate::{config::Mode, world::World};
use environment::{held, p, supplies};
use redstone::{face, place};

#[tokio::test]
async fn plates_share_wooden_posts_and_dust_keeps_its_glowstone_exception() -> Result<()> {
    for (item, id, base, tool) in [
        (70, 70, 85, 279),
        (72, 72, 85, 279),
        (331, 55, 89, 278),
        (356, 93, 1, 278),
    ] {
        timeout(Duration::from_secs(16), async {
            let dir = tempfile::tempdir()?;
            {
                let mut world = World::open_mode(dir.path(), Some(Mode::Survival))?;
                world.fixture_blocks(&[
                    (p(15, 4, 8), base, 0),
                    (p(13, 4, 7), 113, 0),
                    (p(14, 4, 7), 46, 0),
                    (p(16, 4, 7), if base == 85 { 89 } else { 85 }, 0),
                    (p(17, 4, 7), 53, 6),
                    (p(18, 4, 7), 44, 8),
                ])?;
                supplies(
                    &world,
                    "builder",
                    [15.5, 4., 5.5],
                    &[(item, 6, 0), (tool, 1, 0)],
                )?;
                supplies(&world, "watcher", [17.5, 4., 5.5], &[])?;
            }
            let game = Running::start(dir.path()).await?;
            let mut a = Peer::join(game.addr, "Builder").await?;
            let mut b = Peer::join(game.addr, "Watcher").await?;
            for x in [13, 14, 16, 17, 18] {
                a.use_face(x, 4, 7, 1).await?;
            }
            a.use_face(15, 4, 8, 1).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([15, 5, 8], id, if id == 93 { 2 } else { 0 })
                    .await?;
            }
            game.stop().await?;
            let game = Running::start(dir.path()).await?;
            let mut a = Peer::join(game.addr, "Builder").await?;
            let mut b = Peer::join(game.addr, "Watcher").await?;
            assert_eq!(a.initial_inventory[36], Some((item, 5, 0)));
            for peer in [&a, &b] {
                for x in [13, 14, 16, 17, 18] {
                    assert_eq!(peer.at(x, 5, 7).id, 0);
                }
                assert_eq!(peer.at(15, 5, 8).id, u16::from(id));
            }
            held(&mut a, 1, tool, 0).await?;
            enchanted_tools::mine(&mut a, [15, 4, 8]).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([15, 5, 8], 0, 0).await?;
            }
            let drop = a.spawned_item((item, 1, 0)).await?;
            assert_eq!(drop, b.spawned_item((item, 1, 0)).await?);
            game.stop().await
        })
        .await??;
    }
    Ok(())
}

#[tokio::test]
async fn horizontal_pistons_displace_plates_and_their_supports_at_a_seam() -> Result<()> {
    for (id, pull, direct) in [(70, false, false), (72, true, false), (70, false, true)] {
        timeout(Duration::from_secs(16), async {
            let dir = tempfile::tempdir()?;
            let game = Running::start(dir.path()).await?;
            let mut a = Peer::join(game.addr, "Mechanic").await?;
            let mut b = Peer::join(game.addr, "Observer").await?;
            a.travel([15.5, 4., 5.5], false).await?;
            b.travel([17.5, 4., 5.5], false).await?;
            face(&mut a, 90.).await?;
            let base = [15, 4, 8];
            let piston = if pull { 29 } else { 33 };
            place(&mut a, piston, [15, 3, 8], 1).await?;
            if !direct {
                place(&mut a, 35, [16, 3, 8], 1).await?;
            }
            place(&mut a, 69, [15, 3, 9], 1).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change(base, piston as u8, 5).await?;
                if !direct {
                    peer.expect_change([16, 4, 8], 35, 0).await?;
                }
                peer.change_at([15, 4, 9], 69).await?;
            }
            if pull {
                b.use_face(15, 4, 9, 1).await?;
                for peer in [&mut a, &mut b] {
                    peer.block_action(base, 0, 5).await?;
                    peer.expect_change([17, 4, 8], 35, 0).await?;
                }
            }
            let x = if pull { 17 } else { 16 };
            let y = if direct { 4 } else { 5 };
            place(&mut a, id, [x, y - 1, 8], 1).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([x, y, 8], id as u8, 0).await?;
            }
            b.use_face(15, 4, 9, 1).await?;
            let mut drops = Vec::new();
            for peer in [&mut a, &mut b] {
                peer.block_action(base, u8::from(pull), 5).await?;
                if !direct {
                    peer.expect_change([x, y, 8], 0, 0).await?;
                }
                drops.push(peer.spawned_item((id, 1, 0)).await?);
                peer.expect_change(
                    [16, 4, 8],
                    if pull { 35 } else { 34 },
                    if pull { 0 } else { 5 },
                )
                .await?;
            }
            assert_eq!(drops[0], drops[1]);
            game.stop().await?;
            let game = Running::start(dir.path()).await?;
            let reader = Peer::join(game.addr, "Surveyor").await?;
            assert_eq!(reader.at(16, 4, 8).id, if pull { 35 } else { 34 });
            assert_eq!(reader.at(17, 4, 8).id, if pull || direct { 0 } else { 35 });
            assert_eq!(reader.at(x, 5, 8).id, 0);
            game.stop().await
        })
        .await??;
    }
    Ok(())
}

#[tokio::test]
async fn direct_mining_still_requires_a_pick_for_stone_and_favors_an_axe_for_wood() -> Result<()> {
    use crate::{inventory::Item, world::break_ticks};
    timeout(Duration::from_secs(18), async {
        let dir = tempfile::tempdir()?;
        {
            let mut world = World::open_mode(dir.path(), Some(Mode::Survival))?;
            world.fixture_blocks(&[
                (p(14, 4, 8), 70, 0),
                (p(15, 4, 8), 70, 0),
                (p(16, 4, 8), 72, 0),
            ])?;
            supplies(
                &world,
                "builder",
                [15.5, 4., 5.5],
                &[(4, 1, 0), (278, 1, 0), (279, 1, 0)],
            )?;
            supplies(&world, "watcher", [17.5, 4., 5.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        for (slot, tool, id, ticks) in [(0, 4, 70, 50), (1, 278, 70, 2), (2, 279, 72, 2)] {
            assert_eq!(break_ticks(id, Some(&Item::new(tool, 1, 0))), Some(ticks));
            held(&mut a, slot, tool, 0).await?;
            let pos = [14 + i32::from(slot), 4, 8];
            enchanted_tools::mine(&mut a, pos).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change(pos, 0, 0).await?;
                if slot == 0 {
                    peer.fence().await?;
                    assert!(!peer.saw_drop(70));
                }
            }
            if slot > 0 {
                let stack = (id as i16, 1, 0);
                let drop = a.spawned_item(stack).await?;
                assert_eq!(drop, b.spawned_item(stack).await?);
                assert_eq!(drop.1[0].div_euclid(32), pos[0]);
            }
        }
        game.stop().await
    })
    .await?
}
