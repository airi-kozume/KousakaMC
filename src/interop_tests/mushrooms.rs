//! Shaded mushroom farming and giant caps through the Survival protocol.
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

fn cap(peer: &Peer, kind: u8) -> u8 {
    let giant = u16::from(kind) + 60;
    let top = (8..=10)
        .find(|&y| peer.at(15, y, 15).meta == 5)
        .expect("missing cap");
    for y in 4..top {
        let stem = peer.at(15, y, 15);
        assert_eq!((stem.id, stem.meta), (giant, 10));
    }
    let check = |y, rows: &[&str]| {
        for (z, row) in rows.iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                let b = peer.at(12 + x as i32, y, 12 + z as i32);
                if c == '.' {
                    assert_ne!(b.id, giant);
                } else {
                    assert_eq!(
                        (b.id, b.meta),
                        (giant, c.to_digit(16).unwrap() as u8),
                        "{x},{y},{z}"
                    );
                }
            }
        }
    };
    // Each character is the metadata at that position reported by the original server.
    if kind == 39 {
        check(
            top,
            &[
                ".12223.", "1555553", "4555556", "4555556", "4555556", "7555559", ".78889.",
            ],
        );
    } else {
        check(
            top,
            &[
                ".......", ".......", "..123..", "..456..", "..789..", ".......", ".......",
            ],
        );
        for y in top - 3..top {
            check(
                y,
                &[
                    ".......", "..123..", ".1...3.", ".4.A.6.", ".7...9.", "..789..", ".......",
                ],
            );
        }
    }
    top
}

async fn giant(kind: u8) -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    {
        let mut w = World::open_mode(dir, Some(Mode::Survival))?;
        w.fixture_blocks(&[
            (p(11, 3, 15), 110, 0),
            (p(11, 5, 15), 1, 0),
            (p(15, 3, 15), 110, 0),
        ])?;
        supplies(&w, "farmer", [13.5, 4., 13.5], &[(kind.into(), 2, 0)])?;
        enchanted_tools::equip(
            &w,
            "helper",
            [13.5, 4., 16.5],
            vec![
                Item::new(351, 1, 15),
                enchanted_tools::tool(279, &[(33, 1)])?,
            ],
        )?;
    }
    let game = Running::start(dir).await?;
    let mut a = Peer::join(game.addr, "Farmer").await?;
    let mut b = Peer::join(game.addr, "Helper").await?;
    held(&mut a, 0, kind.into(), 0).await?;
    held(&mut b, 0, 351, 15).await?;
    a.use_face(14, 3, 15, 1).await?;
    for x in [11, 15] {
        a.use_face(x, 3, 15, 1).await?;
        b.expect_change([x, 4, 15], kind, 0).await?;
        b.use_face(x, 4, 15, 1).await?;
    }
    // Helper applies the bone meal. A checkpoint from Farmer after the stem
    // arrives can overtake the remaining columns of Helper's edit.
    b.fence().await?;
    let mut height = 0;
    for peer in [&mut a, &mut b] {
        peer.expect_change([15, 4, 15], kind + 60, 10).await?;
        peer.fence().await?;
        assert_eq!(peer.at(14, 4, 15).id, 0);
        assert_eq!(peer.at(11, 4, 15).id, u16::from(kind));
        assert_eq!(peer.at(11, 3, 15).id, 110);
        assert_eq!(peer.at(15, 3, 15).id, 3);
        let top = cap(peer, kind);
        // In addition to the stem, require a block change in each adjacent
        // column. The peer queues changes by position regardless of wire order.
        for (x, z, red_meta) in [(16, 15, 6), (15, 16, 8), (16, 16, 9)] {
            let meta = if kind == 39 { 5 } else { red_meta };
            peer.expect_change([x, top.into(), z], kind + 60, meta)
                .await?;
        }
        if height != 0 {
            assert_eq!(top, height);
        }
        height = top;
    }
    game.stop().await?;
    let game = Running::start(dir).await?;
    let mut a = Peer::join(game.addr, "Farmer").await?;
    let mut b = Peer::join(game.addr, "Helper").await?;
    for peer in [&mut a, &mut b] {
        assert!(peer.initial_inventory[36].is_none());
        assert_eq!(cap(peer, kind), height);
    }
    held(&mut b, 1, 279, 0).await?;
    enchanted_tools::mine(&mut b, [15, 4, 15]).await?;
    for peer in [&mut a, &mut b] {
        peer.expect_change([15, 4, 15], 0, 0).await?;
        peer.spawned_item((i16::from(kind) + 60, 1, 0)).await?;
    }
    a.dig(11, 4, 15).await?;
    for peer in [&mut a, &mut b] {
        peer.expect_change([11, 4, 15], 0, 0).await?;
        peer.spawned_item((kind.into(), 1, 0)).await?;
    }
    game.stop().await
}

#[tokio::test]
async fn growers_raise_a_brown_mushroom_across_four_chunks_then_use_silk_touch() -> Result<()> {
    timeout(Duration::from_secs(15), giant(39)).await?
}

#[tokio::test]
async fn growers_raise_a_red_mushroom_across_four_chunks_then_use_silk_touch() -> Result<()> {
    timeout(Duration::from_secs(15), giant(40)).await?
}

#[tokio::test]
async fn gardeners_find_the_shade_boundary_then_cook_mushroom_stew() -> Result<()> {
    timeout(Duration::from_secs(14), async {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        {
            let mut w = World::open_mode(dir, Some(Mode::Survival))?;
            let mut room: Vec<_> = (5..=11)
                .flat_map(|x| (5..=11).map(move |z| (p(x, 6, z), 1, 0)))
                .collect();
            room.extend([
                (p(7, 3, 7), 1, 0),
                (p(8, 3, 7), 20, 0),
                (p(9, 3, 7), 3, 0),
                (p(11, 4, 8), 58, 0),
            ]);
            w.fixture_blocks(&room)?;
            let mut inv = PlayerState::empty();
            inv.life.food = 12;
            inv.slots[36] = Some(Item::new(5, 3, 0));
            inv.slots[37] = Some(Item::new(39, 1, 0));
            inv.slots[38] = Some(Item::new(40, 1, 0));
            w.save_player(
                "cook",
                &Pose {
                    pos: [9.5, 4., 8.5],
                    look: [0.; 2],
                },
                &inv,
            )?;
            supplies(&w, "farmer", [7.5, 4., 8.5], &[(40, 5, 0)])?;
        }
        let game = Running::start(dir).await?;
        let mut a = Peer::join(game.addr, "Cook").await?;
        let mut b = Peer::join(game.addr, "Farmer").await?;
        held(&mut b, 0, 40, 0).await?;
        for x in 5..=11 {
            b.use_face(x, 3, 9, 1).await?;
        }
        for x in 7..=9 {
            b.use_face(x, 3, 7, 1).await?;
        }
        b.fence().await?;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            for x in 5..=11 {
                assert_eq!(
                    peer.at(x, 4, 9).id,
                    if (7..=9).contains(&x) { 40 } else { 0 }
                );
            }
            for x in 7..=9 {
                assert_eq!(peer.at(x, 4, 7).id, if x == 8 { 0 } else { 40 });
            }
        }
        let (w, _) = a.open_container([11, 4, 8], 1, 9).await?;
        let clicks = [
            (37, Some((5, 3, 0)), false),
            (1, None, true),
            (3, None, true),
            (5, None, false),
            (0, Some((281, 4, 0)), false),
            (9, None, true),
            (37, None, false),
            (38, Some((39, 1, 0)), false),
            (1, None, false),
            (39, Some((40, 1, 0)), false),
            (3, None, false),
            (0, Some((282, 1, 0)), false),
            (38, None, false),
        ];
        for (index, (slot, predicted, right)) in clicks.into_iter().enumerate() {
            assert!(
                a.click(w, slot, index as i16 + 1, predicted, right)
                    .await?
                    .0
            );
        }
        a.socket.write_all(&[0x65, w]).await?;
        held(&mut a, 1, 282, 0).await?;
        b.equipped(a.entity, 0, (282, 0)).await?;
        a.use_face(-1, 255, -1, 255).await?;
        assert_eq!(a.health().await?.1, 18);
        b.equipped(a.entity, 0, (281, 0)).await?;
        game.stop().await?;
        let late = World::open(dir)?.player("cook")?.unwrap().1;
        assert_eq!(late.slots[36].as_ref().unwrap().count, 3);
        assert_eq!(late.slots[37].as_ref().unwrap().id, 281);
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn two_gardeners_see_spread_across_both_chunk_edges_before_restart() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        {
            let mut w = World::open_mode(dir, Some(Mode::Survival))?;
            let plot: Vec<_> = (11..=19)
                .flat_map(|x| (11..=19).map(move |z| (p(x, 3, z), 110, 0)))
                .collect();
            w.fixture_blocks(&plot)?;
            supplies(&w, "farmer", [13.5, 4., 13.5], &[(40, 1, 0)])?;
            supplies(&w, "helper", [16.5, 4., 14.5], &[])?;
        }
        let game = Running::start(dir).await?;
        let mut a = Peer::join(game.addr, "Farmer").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        held(&mut a, 0, 40, 0).await?;
        a.use_face(15, 3, 15, 1).await?;
        b.expect_change([15, 4, 15], 40, 0).await?;
        // Replay a section draw that ticks the planted mushroom and lands on (17,4,17).
        game.state.upgrade().unwrap().replay_plant_ticks(13841)?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([17, 4, 17], 40, 0).await?;
            peer.fence().await?;
            assert_eq!(peer.at(15, 4, 15).id, 40);
        }
        game.stop().await?;
        let game = Running::start(dir).await?;
        let late = Peer::join(game.addr, "Late").await?;
        for x in [15, 17] {
            assert_eq!(late.at(x, 4, x).id, 40);
        }
        game.stop().await
    })
    .await?
}
