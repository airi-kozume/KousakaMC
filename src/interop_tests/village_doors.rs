//! Two Creative keepers watch a villager leave a narrow stall.
use super::*;
use crate::world::World;
use environment::{p, supplies};

async fn passage(id: u8, lower: u8, hinge: u8, remove: bool) -> Result<()> {
    let dir = tempfile::tempdir()?;
    {
        let mut w = World::open(dir.path())?;
        let mut blocks = vec![(p(7, 4, 8), id, lower), (p(7, 5, 8), id, hinge)];
        for z in 3..=9 {
            for x in [6, 8] {
                for y in [4, 5] {
                    blocks.push((p(x, y, z), 1, 0));
                }
            }
            blocks.push((p(7, 6, z), 1, 0));
        }
        w.fixture_blocks(&blocks)?;
        supplies(&w, "keeper", [9.5, 4., 7.5], &[])?;
        supplies(&w, "witness", [10.5, 4., 7.5], &[])?;
    }
    let game = Running::start(dir.path()).await?;
    let mut a = Peer::join(game.addr, "Keeper").await?;
    let mut b = Peer::join(game.addr, "Witness").await?;
    a.select(383, 120).await?;
    a.use_face(7, 3, 5, 1).await?;
    let v = a.mob().await?;
    assert_eq!((v.kind, v.id), (120, b.mob().await?.id));
    let base = [7, 4, 8];
    let top = [7, 5, 8];
    for peer in [&mut a, &mut b] {
        peer.mob_position(v.id, |pos| pos[2] >= 7 * 32).await?;
        if id == 64 && lower & 4 == 0 {
            peer.expect_change(base, 64, lower | 4).await?;
            peer.world_effect(1003, 0, Some(top)).await?;
        }
    }
    if remove {
        a.dig(7, 5, 8).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change(base, 0, 0).await?;
            peer.expect_change(top, 0, 0).await?;
        }
    } else if id == 64 {
        for peer in [&mut a, &mut b] {
            peer.mob_position(v.id, |pos| pos[2] >= 9 * 32).await?;
            peer.expect_change(base, id, lower & !4).await?;
        }
    }
    if id == 71 || remove {
        tokio::time::sleep(Duration::from_millis(1400)).await;
    }
    let expected = if id == 71 {
        0
    } else if remove || lower & 4 != 0 {
        1
    } else {
        2
    };
    for peer in [&mut a, &mut b] {
        peer.fence().await?;
        assert_eq!(
            peer.effects
                .iter()
                .filter(|&&(kind, pos, _)| kind == 1003 && pos == top)
                .count(),
            expected
        );
        assert_eq!(peer.at(7, 4, 8).meta, if remove { 0 } else { lower & !4 });
        if id == 71 {
            assert!(peer.movement[&v.id][2] < 8 * 32);
        }
    }
    game.stop().await?;
    let game = Running::start(dir.path()).await?;
    let mut c = Peer::join(game.addr, "Witness").await?;
    let resident = c.mob().await?;
    assert_eq!(resident.kind, 120);
    if !remove {
        assert_eq!(resident.pos[2] >= 9 * 32, id == 64);
    }
    for (y, meta) in [(4, lower & !4), (5, hinge)] {
        let block = c.at(7, y, 8);
        assert_eq!(
            (block.id, block.meta),
            if remove {
                (0, 0)
            } else {
                (u16::from(id), meta)
            }
        );
    }
    game.stop().await
}
#[tokio::test]
async fn villagers_cross_wooden_doors_and_close_them_after_a_second() -> Result<()> {
    for (lower, hinge) in [(1, 8), (1, 9), (5, 8)] {
        timeout(Duration::from_secs(12), passage(64, lower, hinge, false)).await??;
    }
    Ok(())
}
#[tokio::test]
async fn villagers_leave_iron_and_removed_doors_alone() -> Result<()> {
    timeout(Duration::from_secs(12), passage(71, 1, 8, false)).await??;
    timeout(Duration::from_secs(12), passage(64, 1, 8, true)).await?
}
