//! Drive a yard, load its native cart records and check signals from independent clients.
use super::*;
use redstone::place;

#[tokio::test]
async fn a_derailed_cart_settles_on_grass_then_falls_through_an_opened_shaft() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let temp = tempfile::tempdir()?;
        let game = Running::start(temp.path()).await?;
        let mut a = Peer::join(game.addr, "Miner").await?;
        let mut b = Peer::join(game.addr, "Lookout").await?;
        a.travel([14.5, 4., 11.], false).await?;
        b.travel([16.5, 4., 9.5], false).await?;
        place(&mut a, 66, [14, 3, 9], 1).await?;
        a.select(328, 0).await?;
        a.use_face(14, 4, 9, 1).await?;
        let cart = b.object(10, 0).await?;
        a.dig(14, 4, 9).await?;
        for p in [&mut a, &mut b] {
            p.mob_position(cart.id, |pos| pos == [464, 139, 304])
                .await?;
        }
        for y in (0..=3).rev() {
            a.dig(14, y, 9).await?;
            b.expect_change([14, i32::from(y), 9], 0, 0).await?;
        }
        for p in [&mut a, &mut b] {
            p.mob_position(cart.id, |pos| pos[1] < -32 * 50).await?;
            p.wait_destroyed(cart.id).await?;
        }
        game.stop().await?;
        let game = Running::start(temp.path()).await?;
        let mut b = Peer::join(game.addr, "Lookout").await?;
        b.fence().await?;
        assert!(b.objects.iter().all(|obj| obj.kind != 10));
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn two_survivors_recover_a_saved_cart_and_keep_one_item_when_the_seat_is_destroyed()
-> Result<()> {
    use crate::{config::Mode, world::World};
    timeout(Duration::from_secs(25), async {
        let temp = tempfile::tempdir()?;
        let dir = temp.path().join("depot");
        let (x, z) = if let Some(source) = std::env::var_os("KOUSAKA_QA_ORIGINAL_CART") {
            export_region_fixture(Path::new(&source), &dir)?;
            (1032, 1032)
        } else {
            let game = Running::start(&dir).await?;
            let mut a = Peer::join(game.addr, "Builder").await?;
            a.travel([13.5, 4., 7.5], false).await?;
            place(&mut a, 28, [14, 3, 9], 1).await?;
            place(&mut a, 123, [15, 3, 9], 1).await?;
            a.select(328, 0).await?;
            a.use_face(14, 4, 9, 1).await?;
            a.expect_change([15, 4, 9], 124, 0).await?;
            game.stop().await?;
            (14, 9)
        };
        let cx = f64::from(x) + 0.5;
        let cz = f64::from(z) + 0.5;
        {
            let w = World::open(&dir)?;
            environment::supplies(&w, "driver", [cx, 4., cz + 2.5], &[])?;
            environment::supplies(&w, "guard", [cx, 4., cz - 2.5], &[])?;
        }
        let game = Running::configured(&dir, &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Driver").await?;
        let mut b = Peer::join(game.addr, "Guard").await?;
        let cart = a.object_at(10, [x * 32 + 16, 144, z * 32 + 16]).await?;
        assert_eq!(b.object(10, 0).await?.id, cart.id);
        for p in [&a, &b] {
            assert_eq!((p.at(x, 4, z).meta, p.at(x + 1, 4, z).id), (8, 124));
        }
        a.use_entity(cart.id).await?;
        a.mounted(cart.id).await?;
        b.field(a.entity, 0, 4).await?;
        for _ in 0..6 {
            b.attack(cart.id).await?;
        }
        let dropped = b.spawned_item((328, 1, 0)).await?;
        assert_eq!(dropped.1, cart.pos);
        a.mounted(-1).await?;
        assert_eq!(a.spawned_item((328, 1, 0)).await?, dropped);
        a.travel([cx, 4., cz], false).await?;
        let driver = a.entity;
        for p in [&mut a, &mut b] {
            p.collected(dropped.0, driver).await?;
            p.expect_change([x, 4, z], 28, 0).await?;
            p.expect_change([x + 1, 4, z], 123, 0).await?;
        }
        game.stop().await?;
        let game = Running::configured(&dir, &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Driver").await?;
        let mut b = Peer::join(game.addr, "Guard").await?;
        for (peer, count) in [(&mut a, 1), (&mut b, 0)] {
            let held: i32 = peer
                .initial_inventory
                .iter()
                .flatten()
                .filter(|(id, _, _)| *id == 328)
                .map(|(_, n, _)| i32::from(*n))
                .sum();
            assert_eq!(held, count);
            peer.fence().await?;
            assert!(peer.objects.iter().all(|obj| obj.kind != 10));
            assert_eq!(peer.at(x + 1, 4, z).id, 123);
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn an_empty_minecart_runs_a_detector_and_the_signal_survives_restart() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Driver").await?;
        let mut b = Peer::join(game.addr, "Porter").await?;
        a.travel([15.5, 4., 7.5], false).await?;
        b.travel([17.5, 4., 11.5], false).await?;
        place(&mut a, 66, [14, 3, 9], 1).await?;
        place(&mut a, 28, [15, 3, 9], 1).await?;
        place(&mut a, 66, [16, 3, 9], 1).await?;
        place(&mut b, 123, [15, 3, 10], 1).await?;
        a.expect_change([15, 4, 10], 123, 0).await?;
        b.travel([15.5, 4., 9.5], false).await?;
        b.fence().await?;
        assert_eq!(b.at(15, 4, 9).meta, 1);
        b.travel([17.5, 4., 11.5], false).await?;
        a.select(328, 0).await?;
        a.use_face(15, 4, 9, 1).await?;
        let cart = a.object(10, 0).await?;
        assert_eq!(cart.pos, [496, 155, 304]);
        assert_eq!(b.object(10, 0).await?.id, cart.id);
        for p in [&mut a, &mut b] {
            p.mob_position(cart.id, |pos| pos == [496, 144, 304])
                .await?;
            assert_eq!((p.at(15, 4, 9).meta, p.at(15, 4, 10).id), (9, 124));
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Driver").await?;
        let mut b = Peer::join(game.addr, "Porter").await?;
        let cart = a.object_at(10, [496, 144, 304]).await?;
        assert_eq!(b.object(10, 0).await?.id, cart.id);
        a.select(280, 0).await?;
        for _ in 0..5 {
            a.attack(cart.id).await?;
        }
        let drop = a.spawned_item((328, 1, 0)).await?;
        assert_eq!(drop.1, [496, 144, 304]);
        assert_eq!(b.spawned_item((328, 1, 0)).await?, drop);
        for p in [&mut a, &mut b] {
            p.expect_change([15, 4, 9], 28, 1).await?;
            p.expect_change([15, 4, 10], 123, 0).await?;
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_powered_departure_rolls_through_a_chunk_edge_and_brakes_on_the_dark_track() -> Result<()>
{
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Guard").await?;
        let mut b = Peer::join(game.addr, "Platform").await?;
        a.travel([13.5, 4., 7.5], false).await?;
        b.travel([19.5, 4., 11.5], false).await?;
        place(&mut a, 1, [10, 3, 9], 1).await?;
        for x in 11..=23 {
            let p = if x < 17 { &mut a } else { &mut b };
            place(p, if x == 17 { 66 } else { 27 }, [x, 3, 9], 1).await?;
        }
        place(&mut a, 69, [11, 3, 10], 1).await?;
        a.select(328, 0).await?;
        a.use_face(11, 4, 9, 1).await?;
        let cart = a.object(10, 0).await?;
        assert_eq!(b.object(10, 0).await?.id, cart.id);
        a.use_face(11, 4, 10, 1).await?;
        for p in [&mut a, &mut b] {
            p.mob_position(cart.id, |pos| {
                pos[0] >= 18 * 32 && pos[1] == 144 && pos[2] == 304
            })
            .await?;
        }
        tokio::time::sleep(Duration::from_millis(850)).await;
        a.fence().await?;
        b.fence().await?;
        let stop = a.movement[&cart.id];
        assert_eq!(b.movement[&cart.id], stop);
        assert!((18 * 32..20 * 32).contains(&stop[0]), "braked at {stop:?}");
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut b = Peer::join(game.addr, "Platform").await?;
        assert_eq!(b.object(10, 0).await?.pos, stop);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_passenger_rides_through_a_chunk_boundary_then_gives_up_the_seat_at_the_station()
-> Result<()> {
    timeout(Duration::from_secs(22), async {
        let temp = tempfile::tempdir()?;
        let game = Running::start(temp.path()).await?;
        let mut a = Peer::join(game.addr, "Passenger").await?;
        let mut b = Peer::join(game.addr, "Conductor").await?;
        a.travel([11.5, 4., 11.5], false).await?;
        b.travel([14.5, 4., 8.5], false).await?;
        place(&mut a, 1, [10, 3, 9], 1).await?;
        for x in 11..=23 {
            b.travel([f64::from(x) + 0.5, 4., 7.5], false).await?;
            place(&mut b, if x == 17 { 66 } else { 27 }, [x, 3, 9], 1).await?;
        }
        b.travel([12.5, 4., 7.5], false).await?;
        place(&mut b, 69, [11, 3, 10], 1).await?;
        a.change_at([11, 4, 10], 69).await?;
        a.select(328, 0).await?;
        a.use_face(11, 4, 9, 1).await?;
        let cart = a.object(10, 0).await?;
        b.mob_position(cart.id, |pos| pos == [368, 144, 304])
            .await?;
        if let Some(path) = std::env::var_os("KOUSAKA_QA_CART_STATION") {
            export_region_fixture(temp.path(), Path::new(&path))?;
        }
        a.use_entity(cart.id).await?;
        a.mounted(cart.id).await?;
        b.field(a.entity, 0, 4).await?;
        b.use_entity(cart.id).await?;
        b.fence().await?;
        assert!(b.mounts.is_empty());
        // The legacy client encodes vehicle input in the horizontal coordinates at Y -999.
        a.fence().await?;
        let corrections = a.corrections;
        let mut input = vec![0x0b];
        for n in [0.0f64, -999., -999., 0.] {
            input.extend(n.to_be_bytes());
        }
        input.push(0);
        a.socket.write_all(&input).await?;
        a.fence().await?;
        assert_eq!(a.corrections, corrections);
        b.use_face(11, 4, 10, 1).await?;
        b.mob_position(a.entity, |pos| pos[0] >= 18 * 32 && pos[1] == 118)
            .await?;
        a.mob_position(cart.id, |pos| pos[0] >= 18 * 32).await?;
        tokio::time::sleep(Duration::from_millis(850)).await;
        a.fence().await?;
        assert!(a.loaded((3, 0)), "rider needs the new east-side columns");
        let stopped = a.movement[&cart.id];
        // The original server saved X 18.847411586 on this exact occupied run.
        assert_eq!(stopped, [603, 144, 304]);
        let mut late = Peer::join(game.addr, "Porter").await?;
        late.field(a.entity, 0, 4).await?;
        late.mob_position(a.entity, |p| p == [stopped[0], 118, stopped[2]])
            .await?;
        assert_eq!(late.object(10, 0).await?.pos, stopped);
        a.use_entity(cart.id).await?;
        a.mounted(-1).await?;
        b.field(a.entity, 0, 0).await?;
        b.mob_position(a.entity, |pos| pos[0] == stopped[0] && pos[1] == 155)
            .await?;
        b.travel([f64::from(stopped[0]) / 32., 4., 11.5], false)
            .await?;
        b.use_entity(cart.id).await?;
        b.mounted(cart.id).await?;
        game.stop().await?;
        let game = Running::start(temp.path()).await?;
        let mut b = Peer::join(game.addr, "Conductor").await?;
        let cart = b.object(10, 0).await?;
        assert_eq!(cart.pos, stopped);
        assert!((b.pos[1] - 4.85).abs() < 1e-8);
        b.use_entity(cart.id).await?;
        b.mounted(cart.id).await?;
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_survival_cart_descends_a_grade_turns_south_and_stays_in_its_new_chunk() -> Result<()> {
    use crate::config::Mode;
    use crate::world::World;
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Surveyor").await?;
        a.travel([15.5, 4., 8.5], false).await?;
        place(&mut a, 1, [14, 3, 9], 1).await?;
        place(&mut a, 66, [14, 4, 9], 1).await?;
        for (x, z) in [(15, 9), (16, 9), (16, 10), (16, 11), (16, 12), (16, 13)] {
            a.travel([x as f64 - 1.5, 4., z as f64 - 0.5], false)
                .await?;
            place(&mut a, 66, [x, 3, z], 1).await?;
        }
        a.fence().await?;
        assert_eq!((a.at(15, 4, 9).meta, a.at(16, 4, 9).meta), (3, 7));
        game.stop().await?;
        {
            let w = World::open(dir.path())?;
            environment::supplies(&w, "driver", [15.5, 4., 6.5], &[(328, 1, 0)])?;
            environment::supplies(&w, "porter", [18.5, 4., 11.5], &[])?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Driver").await?;
        let mut b = Peer::join(game.addr, "Porter").await?;
        a.hotbar = 328;
        a.use_face(15, 4, 9, 1).await?;
        let cart = a.object(10, 0).await?;
        assert_eq!(b.object(10, 0).await?.id, cart.id);
        for p in [&mut a, &mut b] {
            p.mob_position(cart.id, |pos| {
                pos[0] == 528 && pos[1] == 144 && pos[2] >= 320
            })
            .await?;
        }
        game.stop().await?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Driver").await?;
        let mut b = Peer::join(game.addr, "Porter").await?;
        let first = a.object(10, 0).await?;
        let second = b.object(10, 0).await?;
        assert_eq!(first.id, second.id);
        assert_eq!(&first.pos[..2], &[528, 144]);
        assert_eq!(&second.pos[..2], &[528, 144]);
        assert!(first.pos[2] >= 320 && second.pos[2] >= first.pos[2]);
        for p in [&mut a, &mut b] {
            p.mob_position(first.id, |pos| pos[0] == 528 && pos[2] > second.pos[2])
                .await?;
        }
        game.stop().await?;
        let w = World::open(dir.path())?;
        assert!(
            !w.player("driver")?
                .unwrap()
                .1
                .slots
                .iter()
                .flatten()
                .any(|i| i.id == 328)
        );
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn a_walkers_shove_rolls_an_occupied_cart_across_a_chunk_even_from_the_side() -> Result<()> {
    timeout(Duration::from_secs(22), async {
        for (dx, dz) in [(0.9899, 0.), (0.989, 0.98), (0., 0.8)] {
            let dir = tempfile::tempdir()?;
            let game = Running::start(dir.path()).await?;
            let mut a = Peer::join(game.addr, "Driver").await?;
            let mut b = Peer::join(game.addr, "Porter").await?;
            b.travel([14., 4., 10.5], false).await?;
            for x in 14..=22 {
                a.travel([f64::from(x) + 0.5, 4., 10.5], false).await?;
                place(&mut a, 66, [x, 3, 8], 1).await?;
            }
            a.travel([15.5, 4., 10.5], false).await?;
            let platforms = dz == 0.98;
            if platforms {
                place(&mut a, 88, [14, 3, 7], 1).await?;
                place(&mut a, 44, [14, 3, 9], 1).await?;
            }
            a.select(328, 0).await?;
            a.use_face(15, 4, 8, 1).await?;
            let cart = a.object(10, 0).await?;
            b.mob_position(cart.id, |p| p == [496, 144, 272]).await?;
            a.use_entity(cart.id).await?;
            a.mounted(cart.id).await?;
            b.field(a.entity, 0, 4).await?;
            let y = if platforms { 4.5 } else { 4. };
            let mut controls = vec![[15.5 - 0.9901, y, 8.5 + dz], [15.5 - dx, y, 8.5 + 0.9901]];
            if platforms {
                controls.insert(0, [15.5 - dx, 4.875, 8.5 - dz]);
            }
            for pos in controls {
                b.travel(pos, false).await?;
                b.fence().await?;
                tokio::time::sleep(Duration::from_millis(260)).await;
                for player in [&mut a, &mut b] {
                    player.fence().await?;
                    assert_eq!(
                        player.movement[&cart.id],
                        [496, 144, 272],
                        "shove from {pos:?}"
                    );
                }
            }
            b.travel([15.5 - dx, y, 8.5 + dz], false).await?;
            for player in [&mut a, &mut b] {
                player
                    .mob_position(cart.id, |p| p[0] >= 512 && p[2] == 272)
                    .await?;
            }
            b.mob_position(a.entity, |p| p[0] >= 512 && p[1] == 118)
                .await?;
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn a_powered_departure_climbs_descends_and_rounds_a_curve_before_braking() -> Result<()> {
    timeout(Duration::from_secs(55), async {
        // Packed stopping positions from a new observer on the original.
        for (grade, turn, stop) in [
            (0, true, [560, 144, 372]),
            (1, false, [659, 208, 272]),
            (-1, false, [665, 144, 272]),
            (1, true, [560, 208, 369]),
        ] {
            let dir = tempfile::tempdir()?;
            let game = Running::start(dir.path()).await?;
            let mut a = Peer::join(game.addr, "Driver").await?;
            let mut b = Peer::join(game.addr, "Porter").await?;
            b.travel([9.5, 4., 10.5], false).await?;
            let y = if grade < 0 { 6 } else { 4 };
            let mut route = Vec::new();
            for i in 0..12_i32 {
                let (x, z) = if turn && i >= 5 {
                    (17, 8 + i - 5)
                } else {
                    (12 + i, 8)
                };
                let height = y + grade * (i - 2).clamp(0, 2);
                let id = if (5..8).contains(&i) { 66 } else { 27 };
                let feet = if z == 8 {
                    [x as f64 + 0.5, 4., 5.5]
                } else {
                    [x as f64 + 2.5, 4., z as f64 + 0.5]
                };
                route.push(([x, height, z], id, feet));
                a.travel(feet, false).await?;
                for h in 4..height {
                    place(&mut a, 1, [x, h - 1, z], 1).await?;
                }
                place(&mut a, id, [x, height - 1, z], 1).await?;
                b.change_at([x, height, z], id as u8).await?;
            }
            for &(_, _, feet) in route.iter().rev() {
                a.travel(feet, false).await?;
            }
            for h in 4..=y {
                place(&mut a, 1, [11, h - 1, 8], 1).await?;
            }
            for h in 4..y {
                place(&mut a, 1, [12, h - 1, 9], 1).await?;
            }
            place(&mut a, 69, [12, y - 1, 9], 1).await?;
            b.change_at([12, y, 9], 69).await?;
            a.select(328, 0).await?;
            a.use_face(12, y as u8, 8, 1).await?;
            let cart = a.object(10, 0).await?;
            assert_eq!(b.object(10, 0).await?.id, cart.id);
            a.select(280, 0).await?;
            a.use_face(12, y as u8, 9, 1).await?;
            for peer in [&mut a, &mut b] {
                // Small final changes can be absent from relative movement packets.
                peer.mob_position(cart.id, |pos| {
                    pos[1] == stop[1]
                        && pos[0].abs_diff(stop[0]) < 4
                        && pos[2].abs_diff(stop[2]) < 4
                })
                .await?;
                for (i, &([x, h, z], id, _)) in route.iter().enumerate() {
                    let meta = match (grade, turn, i) {
                        (1, _, 2 | 3) => 10,
                        (-1, _, 3 | 4) => 11,
                        (_, _, 0..=4) => 9,
                        (_, true, 5) => 7,
                        (_, true, _) => 0,
                        _ => 1,
                    };
                    let cell = peer.at(x, h as u8, z);
                    assert_eq!((cell.id, cell.meta), (id as u16, meta), "rail {i}");
                }
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
            let mut c = Peer::join(game.addr, "Chief").await?;
            assert_eq!(c.object(10, 0).await?.pos, stop);
            game.stop().await?;
            let game = Running::start(dir.path()).await?;
            let mut c = Peer::join(game.addr, "Chief").await?;
            assert_eq!(c.object(10, 0).await?.pos, stop);
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}

fn cart_hazards(dir: &Path) -> Result<()> {
    use crate::{inventory::Item, world::World};
    use environment::{p, supplies};
    use fastnbt::Value;
    let mut w = World::open(dir)?;
    let mut terrain = vec![];
    let mut carts = vec![];
    for (i, (block, kind)) in [
        (11, 0),
        (11, 1),
        (11, 2),
        (51, 2),
        (51, 1),
        (51, 0),
        (81, 0),
        (9, 0),
    ]
    .into_iter()
    .enumerate()
    {
        let z = i as i32 * 2 + 1;
        let x = if block == 81 { 7 } else { 4 };
        terrain.push((p(x, 3, z), block, 0));
        if block == 81 {
            terrain.push((p(x, 2, z), 12, 0));
            for side in 2..6 {
                terrain.push((p(x, 3, z).adjacent(side).unwrap(), 0, 0));
            }
        } else if block == 51 {
            terrain.push((p(x, 2, z), 87, 0));
        }
        for cx in [x, 11] {
            let mut tags = vec![
                ("Type", Value::Int(kind)),
                ("Motion", Value::List(vec![Value::Double(0.); 3])),
                ("Rotation", Value::List(vec![Value::Float(0.); 2])),
                ("PushX", Value::Double(0.)),
                ("PushZ", Value::Double(0.)),
                ("Fuel", Value::Short(0)),
            ];
            if kind == 1 {
                let mut cargo =
                    Item::new(if block == 11 { 265 } else { 266 }, 8, 0).native_stack()?;
                cargo.insert("Slot".into(), Value::Byte(0));
                tags.push(("Items", Value::List(vec![Value::Compound(cargo)])));
            }
            let y = 16. + 0.625 * (i % 3) as f64;
            carts.push(encounters::native_mob(
                "Minecart",
                [f64::from(cx) + 0.5, y, f64::from(z) + 0.5],
                &tags,
            ));
        }
    }
    w.fixture_blocks(&terrain)?;
    for (name, x) in [("driver", 4.5), ("watcher", 6.5), ("chief", 8.5)] {
        supplies(&w, name, [x, 4., -11.5], &[])?;
    }
    drop(w);
    encounters::seed_entities(dir, carts)?;
    if let Some(path) = std::env::var_os("KOUSAKA_QA_CART_HAZARDS") {
        export_region_fixture(dir, Path::new(&path))?;
    }
    Ok(())
}

async fn check_cart_hazards(peer: &mut Peer) -> Result<Vec<i32>> {
    while peer.objects.len() < 16 {
        peer.packet(0x17).await?;
        peer.read_object().await?;
    }
    let mut broken: Vec<_> = peer
        .objects
        .iter()
        .filter(|o| o.pos[0] < 320 && o.pos[2] < 480)
        .map(|o| o.id)
        .collect();
    broken.sort_unstable();
    assert_eq!(broken.len(), 7);
    for id in &broken {
        peer.wait_destroyed(*id).await?;
        let meta = &peer.fields[id];
        assert_eq!(meta[&17], 10);
        assert!(matches!(meta[&19], 10 | 19 | 28 | 37));
    }
    let mut drops = vec![];
    for (kind, count) in [(328, 7), (54, 2), (61, 2), (265, 1), (266, 1)] {
        for (id, n, _) in peer.expect_drops(kind, count).await? {
            assert_eq!(n, if matches!(kind, 265 | 266) { 8 } else { 1 });
            drops.push(id);
        }
    }
    for obj in &peer.objects {
        assert_eq!(peer.removed.contains(&obj.id), broken.contains(&obj.id));
    }
    Ok(drops)
}

async fn intact_carts(peer: &mut Peer) -> Result<()> {
    while peer.objects.len() < 9 {
        peer.packet(0x17).await?;
        peer.read_object().await?;
    }
    peer.fence().await?;
    assert_eq!(peer.objects.len(), 9);
    assert!(
        peer.objects
            .iter()
            .all(|o| o.pos[0] == 368 || o.pos == [144, 107, 496])
    );
    Ok(())
}

#[tokio::test]
async fn cart_hazards_release_components_and_cargo_once_alongside_an_earlier_toss() -> Result<()> {
    timeout(Duration::from_secs(22), async {
        let dir = tempfile::tempdir()?;
        cart_hazards(dir.path())?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Driver").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        a.select(264, 0).await?;
        a.socket
            .write_all(&[14, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])
            .await?;
        let earlier = a.spawned_item((264, 1, 0)).await?;
        assert_eq!(earlier, b.spawned_item((264, 1, 0)).await?);
        let drops = check_cart_hazards(&mut a).await?;
        assert_eq!(drops, check_cart_hazards(&mut b).await?);
        let mut c = Peer::join(game.addr, "Chief").await?;
        intact_carts(&mut c).await?;
        let pos = a.movement[&earlier.0];
        b.travel(
            [f64::from(pos[0]) / 32., 4., f64::from(pos[2]) / 32.],
            false,
        )
        .await?;
        let collector = b.entity;
        for peer in [&mut a, &mut b] {
            peer.collected(earlier.0, collector).await?;
            peer.fence().await?;
            assert!(!peer.saw_drop(264));
            assert_eq!(peer.observed_drops(328).await?.len(), 7);
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        for name in ["Driver", "Watcher"] {
            let mut peer = Peer::join(game.addr, name).await?;
            intact_carts(&mut peer).await?;
            assert_eq!(
                peer.initial_inventory
                    .iter()
                    .filter(|s| **s == Some((264, 1, 0)))
                    .count(),
                usize::from(name == "Watcher")
            );
        }
        game.stop().await
    })
    .await?
}

// No other items are visible when the new stack expires on its first tick.
#[tokio::test]
async fn cart_hazards_publish_a_single_launch_and_destroy_pair_in_an_empty_view() -> Result<()> {
    use crate::world::World;
    use fastnbt::Value;
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        World::open(dir.path())?.fixture_blocks(&[(environment::p(4, 3, 5), 11, 0)])?;
        encounters::seed_entities(
            dir.path(),
            vec![encounters::native_mob(
                "Minecart",
                [4.5, 16., 5.5],
                &[
                    ("Type", Value::Int(0)),
                    ("Motion", Value::List(vec![Value::Double(0.); 3])),
                ],
            )],
        )?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Driver").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        let mut seen = vec![];
        for peer in [&mut a, &mut b] {
            let cart = peer.object(10, 0).await?;
            peer.wait_destroyed(cart.id).await?;
            let (drop, pos) = peer.spawned_item((328, 1, 0)).await?;
            assert_eq!(pos, [144, 107, 176]);
            peer.wait_destroyed(drop).await?;
            peer.fence().await?;
            assert!(!peer.saw_drop(328));
            assert_eq!(peer.removed.iter().filter(|&&id| id == drop).count(), 1);
            seen.push((cart.id, drop));
        }
        assert_eq!(seen[0], seen[1]);
        let mut late = Peer::join(game.addr, "Chief").await?;
        late.fence().await?;
        assert!(late.objects.is_empty() && !late.saw_drop(328));
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut returned = Peer::join(game.addr, "Driver").await?;
        returned.fence().await?;
        assert!(returned.objects.is_empty() && !returned.saw_drop(328));
        game.stop().await
    })
    .await?
}
