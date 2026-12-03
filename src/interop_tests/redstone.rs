//! Build, interrupt and revisit circuits with independent protocol-29 clients.
use super::*;
use crate::world::World;

pub(super) async fn place(p: &mut Peer, item: i16, base: [i32; 3], face: u8) -> Result<()> {
    p.select(item, 0).await?;
    p.use_face(base[0], base[1] as u8, base[2], face).await
}

pub(super) async fn face(p: &mut Peer, yaw: f32) -> Result<()> {
    let mut look = vec![12];
    look.extend(yaw.to_be_bytes());
    look.extend(0f32.to_be_bytes());
    look.push(1);
    p.socket.write_all(&look).await?;
    Ok(())
}

pub(super) async fn craft(p: &mut Peer, ingredients: &[(i16, &[i16])], result: i16) -> Result<()> {
    craft_stack(p, ingredients, result, 1).await
}

pub(super) async fn craft_stack(
    p: &mut Peer,
    ingredients: &[(i16, &[i16])],
    result: i16,
    count: i8,
) -> Result<()> {
    for (i, &(id, cells)) in ingredients.iter().enumerate() {
        p.set_stack(36 + i as i16, id, cells.len() as i8, 0).await?;
    }
    let (w, _) = p.open_container([15, 4, 6], 1, 9).await?;
    let mut seq = 0;
    for (i, &(id, cells)) in ingredients.iter().enumerate() {
        seq += 1;
        assert!(
            p.click(
                w,
                37 + i as i16,
                seq,
                Some((id, cells.len() as i8, 0)),
                false
            )
            .await?
            .0
        );
        for &cell in cells {
            seq += 1;
            assert!(p.click(w, cell, seq, None, true).await?.0);
        }
    }
    assert!(
        p.click(w, 0, seq + 1, Some((result, count, 0)), false)
            .await?
            .0
    );
    assert!(p.click(w, 37, seq + 2, None, false).await?.0);
    p.socket.write_all(&[101, w]).await?;
    p.hotbar = result;
    p.hotbar_damage = 0;
    Ok(())
}

#[tokio::test]
async fn builders_craft_and_revisit_a_wall_torch_and_repeater_lighting_a_neighboring_chunk()
-> Result<()> {
    timeout(Duration::from_secs(30), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Electrician").await?;
        let mut b = Peer::join(game.addr, "Neighbor").await?;
        a.travel([15.5, 4., 7.5], false).await?;
        b.travel([16.5, 4., 7.5], false).await?;
        place(&mut a, 58, [15, 3, 6], 1).await?;
        b.expect_change([15, 4, 6], 58, 0).await?;
        place(&mut a, 1, [14, 3, 9], 1).await?;
        place(&mut a, 69, [14, 4, 9], 4).await?;
        place(&mut a, 123, [18, 3, 9], 1).await?;
        place(&mut a, 331, [16, 3, 9], 1).await?;
        craft(&mut a, &[(76, &[4, 6]), (331, &[5]), (1, &[7, 8, 9])], 356).await?;
        face(&mut a, 270.).await?;
        a.use_face(17, 3, 9, 1).await?;
        for p in [&mut a, &mut b] {
            p.expect_change([16, 4, 9], 55, 0).await?;
            p.expect_change([17, 4, 9], 93, 1).await?;
        }
        craft(&mut a, &[(331, &[2]), (280, &[5])], 76).await?;
        a.use_face(14, 4, 9, 5).await?;
        for p in [&mut a, &mut b] {
            p.expect_change([15, 4, 9], 76, 1).await?;
            p.expect_change([16, 4, 9], 55, 15).await?;
            p.expect_change([17, 4, 9], 94, 1).await?;
            p.expect_change([18, 4, 9], 124, 0).await?;
        }
        let c = Peer::join(game.addr, "Surveyor").await?;
        assert_eq!(c.at(18, 4, 9).light, 15);
        for delay in [5, 9, 13] {
            b.use_face(17, 4, 9, 1).await?;
            a.expect_change([17, 4, 9], 94, delay).await?;
        }
        b.use_face(13, 4, 9, 1).await?;
        for p in [&mut a, &mut b] {
            p.expect_change([15, 4, 9], 75, 1).await?;
            p.expect_change([16, 4, 9], 55, 0).await?;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Electrician").await?;
        let mut b = Peer::join(game.addr, "Neighbor").await?;
        for p in [&mut a, &mut b] {
            assert_eq!(p.at(15, 4, 9).id, 75);
            if p.at(18, 4, 9).id != 123 {
                p.expect_change([18, 4, 9], 123, 0).await?;
            }
        }
        a.use_face(13, 4, 9, 1).await?;
        for p in [&mut b, &mut a] {
            p.expect_change([15, 4, 9], 76, 1).await?;
            p.expect_change([17, 4, 9], 94, 13).await?;
            p.expect_change([18, 4, 9], 124, 0).await?;
        }
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_INVERTER") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        b.dig(14, 4, 9).await?;
        for p in [&mut a, &mut b] {
            p.expect_change([15, 4, 9], 0, 0).await?;
            p.expect_change([13, 4, 9], 0, 0).await?;
            p.expect_change([18, 4, 9], 123, 0).await?;
            p.spawned_item((76, 1, 0)).await?;
        }
        a.dig(17, 3, 9).await?;
        for p in [&mut b, &mut a] {
            p.expect_change([17, 4, 9], 0, 0).await?;
            p.spawned_item((356, 1, 0)).await?;
        }
        game.stop().await?;
        let mut world = World::open(dir.path())?;
        world.load((1, 0))?;
        assert_eq!(world.block(environment::p(18, 4, 9)), (123, 0));
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn repeater_stretches_a_short_pulse_and_only_takes_input_from_the_rear() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Switchman").await?;
        a.travel([10.5, 4., 7.5], false).await?;
        b.travel([10.5, 4., 8.5], false).await?;
        let r = [9, 4, 9];
        for (yaw, meta) in [(90., 3), (180., 0), (270., 1), (0., 2)] {
            face(&mut a, yaw).await?;
            place(&mut a, 356, [9, 3, 9], 1).await?;
            a.expect_change(r, 93, meta).await?;
            b.expect_change(r, 93, meta).await?;
            if yaw != 0. {
                a.dig(9, 4, 9).await?;
                b.expect_change(r, 0, 0).await?;
            }
        }
        place(&mut a, 123, [9, 3, 10], 1).await?;
        place(&mut a, 69, [8, 3, 9], 1).await?;
        let side = b.change_at([8, 4, 9], 69).await?;
        b.use_face(8, 4, 9, 1).await?;
        a.expect_change([8, 4, 9], 69, side).await?;
        a.expect_change([8, 4, 9], 69, side | 8).await?;
        for meta in [6, 10, 14] {
            b.use_face(9, 4, 9, 1).await?;
            a.expect_change(r, 93, meta).await?;
            b.expect_change(r, 93, meta).await?;
        }
        let c = Peer::join(game.addr, "Guest").await?;
        assert_eq!((c.at(9, 4, 9).id, c.at(9, 4, 10).id), (93, 123));
        place(&mut a, 69, [9, 3, 8], 1).await?;
        let mount = b.change_at([9, 4, 8], 69).await?;
        let start = std::time::Instant::now();
        b.use_face(9, 4, 8, 1).await?;
        b.expect_change([9, 4, 8], 69, mount | 8).await?;
        b.use_face(9, 4, 8, 1).await?;
        b.expect_change([9, 4, 8], 69, mount).await?;
        b.expect_change(r, 94, 14).await?;
        let rise = start.elapsed();
        b.expect_change(r, 93, 14).await?;
        let width = start.elapsed() - rise;
        assert!(
            rise >= Duration::from_millis(285) && width >= Duration::from_millis(285),
            "fourth delay rise {rise:?} pulse width {width:?}"
        );
        for p in [&mut a, &mut b] {
            p.expect_change([9, 4, 10], 124, 0).await?;
            p.expect_change([9, 4, 10], 123, 0).await?;
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn builders_route_dust_up_and_down_a_step_then_cover_and_reopen_the_riser() -> Result<()> {
    timeout(Duration::from_secs(22), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Linesman").await?;
        let mut b = Peer::join(game.addr, "Inspector").await?;
        a.travel([15.5, 4., 7.5], false).await?;
        b.travel([17.5, 4., 7.5], false).await?;
        let low = [15, 4, 9];
        let high = [16, 5, 9];
        let exit = [17, 4, 9];
        let lamp = [18, 4, 9];
        for (base, block) in [
            ([16, 3, 9], 1),
            ([15, 3, 10], 1),
            ([15, 4, 10], 1),
            ([18, 3, 9], 123),
            ([15, 3, 9], 331),
            ([16, 4, 9], 331),
            ([17, 3, 9], 331),
            ([14, 3, 9], 69),
        ] {
            place(&mut a, block, base, 1).await?;
        }
        b.change_at([14, 4, 9], 69).await?;
        b.use_face(14, 4, 9, 1).await?;
        for p in [&mut a, &mut b] {
            for (pos, level) in [(low, 15), (high, 14), (exit, 13)] {
                p.expect_change(pos, 55, 0).await?;
                p.expect_change(pos, 55, level).await?;
            }
            p.expect_change(lamp, 123, 0).await?;
            p.expect_change(lamp, 124, 0).await?;
        }
        place(&mut a, 1, [15, 5, 10], 2).await?;
        for p in [&mut a, &mut b] {
            p.expect_change(high, 55, 0).await?;
            p.expect_change(exit, 55, 0).await?;
            p.expect_change(lamp, 123, 0).await?;
        }
        a.dig(15, 5, 9).await?;
        for p in [&mut b, &mut a] {
            p.expect_change(high, 55, 14).await?;
            p.expect_change(exit, 55, 13).await?;
            p.expect_change(lamp, 124, 0).await?;
        }
        place(&mut a, 20, [15, 5, 10], 2).await?;
        b.expect_change([15, 5, 9], 20, 0).await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Linesman").await?;
        let mut b = Peer::join(game.addr, "Inspector").await?;
        for p in [&a, &b] {
            assert_eq!(p.at(15, 5, 9).id, 20);
            assert_eq!(
                (
                    p.at(15, 4, 9).meta,
                    p.at(16, 5, 9).meta,
                    p.at(17, 4, 9).meta
                ),
                (15, 14, 13)
            );
            assert_eq!(p.at(18, 4, 9).light, 15);
        }
        b.dig(16, 4, 9).await?;
        for p in [&mut a, &mut b] {
            p.expect_change(high, 0, 0).await?;
            p.expect_change(exit, 55, 0).await?;
            p.expect_change(lamp, 123, 0).await?;
            p.spawned_item((331, 1, 0)).await?;
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_floor_torch_burns_out_after_eight_fast_switches_and_recovers_on_a_neighbor_edit()
-> Result<()> {
    timeout(Duration::from_secs(23), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Clockmaker").await?;
        let mut b = Peer::join(game.addr, "Neighbor").await?;
        a.travel([9.5, 4., 7.5], false).await?;
        b.travel([11.5, 4., 7.5], false).await?;
        let torch = [9, 5, 9];
        place(&mut a, 1, [9, 3, 9], 1).await?;
        place(&mut a, 1, [10, 3, 9], 1).await?;
        place(&mut a, 76, [9, 4, 9], 1).await?;
        place(&mut a, 69, [9, 4, 9], 4).await?;
        let lever = [8, 4, 9];
        for p in [&mut a, &mut b] {
            p.expect_change(lever, 69, 2).await?;
            p.expect_change(torch, 76, 5).await?;
        }
        for i in 1..=8 {
            a.use_face(8, 4, 9, 1).await?;
            b.expect_change(torch, 75, 5).await?;
            a.use_face(8, 4, 9, 1).await?;
            if i < 8 {
                b.expect_change(torch, 76, 5).await?;
            }
        }
        tokio::time::sleep(Duration::from_millis(3350)).await;
        let c = Peer::join(game.addr, "Visitor").await?;
        assert_eq!((c.at(9, 5, 9).id, c.at(8, 4, 9).meta), (75, 2));
        place(&mut a, 1, [10, 4, 9], 1).await?;
        b.expect_change(torch, 76, 5).await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let a = Peer::join(game.addr, "Clockmaker").await?;
        assert_eq!((a.at(9, 5, 9).id, a.at(9, 5, 9).light), (76, 7));
        game.stop().await
    })
    .await?
}
