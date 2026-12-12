//! Move otherwise stationary vehicles with lever-operated pistons.
use super::*;
use crate::world::World;
use environment::{p, supplies};
use fastnbt::Value;

fn yard(dir: &Path) -> Result<()> {
    let mut w = World::open(dir)?;
    let mut terrain = Vec::new();
    let mut vehicles = Vec::new();
    for z in [2, 6, 10, 14] {
        let boat = z % 8 == 6;
        if z < 8 {
            terrain.push((p(14, 4, z), 29, 5));
            terrain.push((p(14, 4, z + 1), 69, 5));
        } else {
            terrain.push((p(15, 3, z), 29, 1));
            terrain.push((p(14, 4, z), 69, 5));
        }
        let mut tags = vec![
            ("Motion", Value::List(vec![Value::Double(0.); 3])),
            ("Rotation", Value::List(vec![Value::Float(0.); 2])),
            ("OnGround", Value::Byte(1)),
        ];
        if !boat {
            tags.push(("Type", Value::Int(0)));
        }
        let pos = [
            if boat && z < 8 { 15.75 } else { 15.5 },
            4.5,
            f64::from(z) + 0.5,
        ];
        vehicles.push(encounters::native_mob(
            if boat { "Boat" } else { "Minecart" },
            pos,
            &tags,
        ));
    }
    w.fixture_blocks(&terrain)?;
    supplies(&w, "mechanic", [12.5, 4., 8.5], &[])?;
    supplies(&w, "porter", [10.5, 4., 8.5], &[])?;
    drop(w);
    encounters::seed_entities(dir, vehicles)?;
    if let Some(path) = std::env::var_os("KOUSAKA_QA_ACTUATORS") {
        export_region_fixture(dir, Path::new(&path))?;
    }
    Ok(())
}

#[tokio::test]
async fn actuators_move_occupied_boats_and_carts_across_a_seam_and_lift_parked_ones() -> Result<()>
{
    let temp = tempfile::tempdir()?;
    yard(temp.path())?;
    timeout(Duration::from_secs(26), async {
        let game = Running::start(temp.path()).await?;
        let mut a = Peer::join(game.addr, "Mechanic").await?;
        let mut b = Peer::join(game.addr, "Porter").await?;
        for peer in [&mut a, &mut b] {
            while peer.objects.len() < 4 {
                peer.packet(0x17).await?;
                peer.read_object().await?;
            }
        }
        a.select(280, 0).await?;
        let mut rest = Vec::new();
        for z in [2, 6, 10, 14] {
            let boat = z % 8 == 6;
            let horizontal = z < 8;
            let end_x = if horizontal {
                if boat { 540 } else { 532 }
            } else {
                496
            };
            let y = if boat { 137 } else { 139 };
            let packed_z = z * 32 + 16;
            let id = a.objects.iter().find(|v| v.pos[2] == packed_z).unwrap().id;
            let lever = z + i32::from(horizontal);
            let (base, face) = if horizontal {
                ([14, 4, z], 5)
            } else {
                ([15, 3, z], 1)
            };
            a.travel([12.5, 4., f64::from(z) + 1.5], false).await?;
            b.travel([15.5, 4., f64::from(z) - 2.5], false).await?;
            if horizontal {
                b.use_entity(id).await?;
                b.mounted(id).await?;
                a.field(b.entity, 0, 4).await?;
            }
            for action in [0, 1] {
                a.use_face(14, 4, lever, 1).await?;
                let target_y = if !horizontal && action == 0 {
                    y + 32
                } else {
                    y
                };
                for peer in [&mut a, &mut b] {
                    peer.block_action(base, action, face).await?;
                    peer.expect_change(
                        [15, 4, z],
                        if action == 0 { 34 } else { 0 },
                        if action == 0 { face + 8 } else { 0 },
                    )
                    .await?;
                    peer.mob_position(id, |p| {
                        p[0] == end_x && p[1].abs_diff(target_y) < 4 && p[2] == packed_z
                    })
                    .await?;
                }
                if horizontal && action == 0 {
                    a.mob_position(b.entity, |p| {
                        p[0] == end_x + if boat { 12 } else { 0 } && p[2] == packed_z
                    })
                    .await?;
                }
            }
            if horizontal {
                b.use_entity(id).await?;
                b.mounted(-1).await?;
                b.travel([11.5, 4., f64::from(z) + 0.5], false).await?;
            }
            rest.push((if boat { 1 } else { 10 }, [end_x, y, packed_z]));
        }
        // Let the last lifted hull settle on the retracted base before
        // sampling the exact spawn coordinates of all four vehicles.
        tokio::time::sleep(Duration::from_millis(350)).await;
        rest.sort();
        check_parked(Peer::join(game.addr, "Chief").await?, &rest).await?;
        game.stop().await?;
        let game = Running::start(temp.path()).await?;
        check_parked(Peer::join(game.addr, "Mechanic").await?, &rest).await?;
        game.stop().await
    })
    .await?
}

async fn check_parked(mut peer: Peer, rest: &[(u8, [i32; 3])]) -> Result<()> {
    while peer.objects.len() < 4 {
        peer.packet(0x17).await?;
        peer.read_object().await?;
    }
    peer.fence().await?;
    let mut found: Vec<_> = peer.objects.iter().map(|o| (o.kind, o.pos)).collect();
    found.sort();
    assert_eq!(found, rest);
    Ok(())
}

#[tokio::test]
async fn a_loaded_cart_follows_a_pushed_track_and_keeps_cargo_when_the_rail_is_pulled_back()
-> Result<()> {
    timeout(Duration::from_secs(50), async {
        for (rail, sticky) in [(66, true), (66, false), (27, true), (28, true)] {
            let dir = tempfile::tempdir()?;
            let game = Running::start(dir.path()).await?;
            let mut a = Peer::join(game.addr, "Builder").await?;
            let mut b = Peer::join(game.addr, "Clerk").await?;
            a.travel([14.5, 4., 5.5], false).await?;
            b.travel([15.5, 4., 10.5], false).await?;
            face(&mut a, 90.).await?;
            place(&mut a, if sticky { 29 } else { 33 }, [14, 3, 8], 1).await?;
            place(&mut a, rail, [15, 3, 8], 1).await?;
            place(&mut a, 69, [14, 3, 9], 1).await?;
            b.change_at([14, 4, 9], 69).await?;
            a.select(342, 0).await?;
            a.use_face(15, 4, 8, 1).await?;
            let cart = a.object(11, 0).await?;
            b.mob_position(cart.id, |p| p == [496, 144, 272]).await?;
            let goods = (35, 45, 11);
            a.set_stack(37, goods.0, goods.1, goods.2).await?;
            let (wa, _) = freight::open(&mut a, cart.id).await?;
            let (wb, _) = freight::open(&mut b, cart.id).await?;
            assert!(a.click(wa, 55, 1, Some(goods), false).await?.0);
            assert!(a.click(wa, 26, 2, None, false).await?.0);
            loop {
                b.packet(0x68).await?;
                if b.contents(wb).await?[26] == Some(goods) {
                    break;
                }
            }
            a.socket.write_all(&[0x65, wa]).await?;
            a.select(280, 0).await?;
            for n in [0, 1] {
                let returned = n == 1 && sticky;
                let stop = [528, if returned { 139 } else { 144 }, 272];
                let expected = if n == 0 {
                    [
                        (if sticky { 29 } else { 33 }, 13),
                        (34, if sticky { 13 } else { 5 }),
                        (rail as u16, if rail == 28 { 8 } else { 0 }),
                    ]
                } else if returned {
                    [(29, 5), (rail as u16, 0), (0, 0)]
                } else {
                    [(33, 5), (0, 0), (rail as u16, 0)]
                };
                a.use_face(14, 4, 9, 1).await?;
                for peer in [&mut a, &mut b] {
                    peer.block_action([14, 4, 8], n, 5).await?;
                    peer.mob_position(cart.id, |p| p == stop).await?;
                    // The chassis can settle before the last block update.
                    // Check the current column after each matching packet,
                    // including the returned detector's delayed recheck.
                    for (x, (id, meta)) in (14..=16).zip(expected) {
                        loop {
                            let cell = peer.at(x, 4, 8);
                            if (cell.id, cell.meta) == (id, meta) {
                                break;
                            }
                            peer.change_at([x, 4, 8], id as u8).await?;
                        }
                    }
                }
                let track = |peer: &Peer| {
                    [14, 15, 16].map(|x| {
                        let cell = peer.at(x, 4, 8);
                        (cell.id, cell.meta)
                    })
                };
                for peer in [&mut a, &mut b] {
                    peer.fence().await?;
                    assert_eq!(track(peer), expected);
                }
                let mut c = Peer::join(game.addr, if n == 0 { "Chief" } else { "Foreman" }).await?;
                let seen = c.object(11, 0).await?;
                assert_eq!(track(&c), expected);
                assert_eq!(seen.pos, stop);
                c.travel([16.5, 4., 5.5], false).await?;
                assert_eq!(freight::open(&mut c, seen.id).await?.1[26], Some(goods));
            }
            assert!(b.click(wb, 26, 1, Some(goods), false).await?.0);
            assert!(b.click(wb, 26, 2, None, false).await?.0);
            b.socket.write_all(&[0x65, wb]).await?;
            game.stop().await?;
            let game = Running::start(dir.path()).await?;
            let mut c = Peer::join(game.addr, "Builder").await?;
            let seen = c.object(11, 0).await?;
            assert_eq!(seen.pos, [528, if sticky { 139 } else { 144 }, 272]);
            assert_eq!(freight::open(&mut c, seen.id).await?.1[26], Some(goods));
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}
