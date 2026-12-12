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
