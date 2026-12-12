//! Push and retract wool beneath wall and standing attachments.
use super::*;
use redstone::{face, place};

const BASE: [i32; 3] = [15, 4, 8];
const SUPPORT: [i32; 3] = [16, 4, 8];
const WALL: [i32; 3] = [16, 4, 7];
const TOP: [i32; 3] = [16, 5, 8];

async fn build(game: &Running, sticky: bool) -> Result<(Peer, Peer)> {
    let mut a = Peer::join(game.addr, "Mechanic").await?;
    let mut b = Peer::join(game.addr, "Reader").await?;
    a.travel([15.5, 4., 5.5], false).await?;
    b.travel([17.5, 4., 5.5], false).await?;
    face(&mut a, 90.).await?;
    let piston = if sticky { 29 } else { 33 };
    place(&mut a, piston, [15, 3, 8], 1).await?;
    place(&mut a, 69, [15, 3, 9], 1).await?;
    for peer in [&mut a, &mut b] {
        peer.expect_change(BASE, piston as u8, 5).await?;
        peer.change_at([15, 4, 9], 69).await?;
    }
    Ok((a, b))
}

#[tokio::test]
async fn a_sign_blocks_the_rod_but_a_side_sign_survives_on_its_head_until_retraction() -> Result<()>
{
    timeout(Duration::from_secs(22), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let (mut a, mut b) = build(&game, false).await?;
        place(&mut a, 323, [16, 3, 8], 1).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change(SUPPORT, 63, 12).await?;
        }
        signs::write_text(&mut a, &mut b, SUPPORT, "Blocked").await?;
        b.use_face(15, 4, 9, 1).await?;
        b.change_at([15, 4, 9], 69).await?;
        tokio::time::sleep(Duration::from_millis(350)).await;
        let visitor = Peer::join(game.addr, "Scout").await?;
        assert_eq!(visitor.at(15, 4, 8).meta, 5);
        assert_eq!(visitor.at(16, 4, 8).id, 63);
        assert_eq!(visitor.signs[&SUPPORT][0], "Blocked");
        drop(visitor);
        b.use_face(15, 4, 9, 1).await?;
        b.change_at([15, 4, 9], 69).await?;
        a.dig(16, 4, 8).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change(SUPPORT, 0, 0).await?;
        }
        place(&mut a, 35, [16, 3, 8], 1).await?;
        let chain = [16, 4, 6];
        let signs = [
            (SUPPORT, 1, TOP, 63, 12, "Top"),
            (SUPPORT, 2, WALL, 68, 2, "Wall"),
            (WALL, 2, chain, 68, 2, "Chain"),
        ];
        for (support, side, at, id, meta, text) in signs {
            place(&mut a, 323, support, side).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change(at, id, meta).await?;
            }
            signs::write_text(&mut a, &mut b, at, text).await?;
        }
        b.use_face(15, 4, 9, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.block_action(BASE, 0, 5).await?;
            peer.expect_change(SUPPORT, 34, 5).await?;
            assert!(!peer.saw_drop(323));
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Mechanic").await?;
        let mut b = Peer::join(game.addr, "Reader").await?;
        for peer in [&a, &b] {
            assert_eq!(peer.at(16, 4, 8).id, 34);
            for (_, _, at, _, _, text) in signs {
                assert_eq!(peer.signs[&at][0], text);
            }
        }
        b.use_face(15, 4, 9, 1).await?;
        let mut observed = Vec::new();
        for peer in [&mut a, &mut b] {
            peer.block_action(BASE, 1, 5).await?;
            let mut drops = Vec::new();
            for (_, _, at, _, _, _) in signs {
                peer.expect_change(at, 0, 0).await?;
                drops.push(peer.spawned_item((323, 1, 0)).await?);
            }
            drops.sort_unstable();
            drops.dedup();
            assert_eq!(drops.len(), 3);
            observed.push(drops);
        }
        assert_eq!(observed[0], observed[1]);
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let observer = Peer::join(game.addr, "Scout").await?;
        assert!(observer.signs.is_empty());
        assert_eq!(observer.at(16, 4, 8).id, 0);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_wool_press_drops_wall_fittings_and_circuits_for_both_operators() -> Result<()> {
    for (mounted, top, pull) in [
        (77, 50, false),
        (77, 78, false),
        (65, 331, false),
        (69, 356, false),
        (96, 69, false),
        (76, 323, true),
    ] {
        timeout(Duration::from_secs(15), async {
            let dir = tempfile::tempdir()?;
            let game = Running::start(dir.path()).await?;
            let (mut a, mut b) = build(&game, pull).await?;
            place(&mut a, 35, [16, 3, 8], 1).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change(SUPPORT, 35, 0).await?;
            }
            if pull {
                b.use_face(15, 4, 9, 1).await?;
                for peer in [&mut a, &mut b] {
                    peer.block_action(BASE, 0, 5).await?;
                    peer.expect_change([17, 4, 8], 35, 0).await?;
                }
            }
            let x = if pull { 17 } else { 16 };
            let base = [x, 4, 8];
            let wall = [x, 4, 7];
            let upright = [x, 5, 8];
            place(&mut a, mounted, base, 2).await?;
            place(&mut a, top, base, 1).await?;
            for peer in [&mut a, &mut b] {
                peer.change_at(wall, mounted as u8).await?;
                peer.change_at(
                    upright,
                    match top {
                        331 => 55,
                        356 => 93,
                        323 => 63,
                        _ => top as u8,
                    },
                )
                .await?;
            }
            b.use_face(15, 4, 9, 1).await?;
            for peer in [&mut a, &mut b] {
                peer.block_action(BASE, u8::from(pull), 5).await?;
                peer.expect_change(wall, 0, 0).await?;
                peer.expect_change(upright, 0, 0).await?;
            }
            for id in [mounted, top] {
                if id == 78 {
                    for peer in [&mut a, &mut b] {
                        assert!(peer.observed_drops(332).await?.is_empty());
                        assert!(!peer.saw_drop(78));
                    }
                    continue;
                }
                let stack = (id, 1, 0);
                let drop = a.spawned_item(stack).await?;
                assert_eq!(drop, b.spawned_item(stack).await?);
            }
            game.stop().await
        })
        .await??;
    }
    Ok(())
}
