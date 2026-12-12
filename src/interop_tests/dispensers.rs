//! Stock, operate and revisit the same machine from independent network connections.
use super::*;
use redstone::{craft, face, place};

async fn stock(a: &mut Peer, base: [i32; 3], stack: (i16, i8, i16)) -> Result<()> {
    a.set_stack(37, stack.0, stack.1, stack.2).await?;
    let (w, initial) = a.open_container(base, 3, 9).await?;
    assert_eq!(initial[37], Some(stack));
    assert!(a.click(w, 37, 1, Some(stack), false).await?.0);
    assert!(a.click(w, 4, 2, None, false).await?.0);
    a.socket.write_all(&[101, w]).await?;
    Ok(())
}
async fn expect_stock(p: &mut Peer, window: u8, stack: Stack) -> Result<()> {
    loop {
        p.packet(0x68).await?;
        if p.contents(window).await?[4] == stack {
            return Ok(());
        }
    }
}

#[tokio::test]
async fn craft_a_dispenser_then_pulse_and_reload_a_shared_cross_chunk_wool_delivery() -> Result<()>
{
    timeout(Duration::from_secs(24), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Supplier").await?;
        let mut b = Peer::join(game.addr, "Receiver").await?;
        let base = [15, 4, 9];
        a.travel([15.5, 4., 6.5], false).await?;
        b.travel([14.5, 4., 7.5], false).await?;
        place(&mut a, 58, [15, 3, 6], 1).await?;
        craft(
            &mut a,
            &[(4, &[1, 2, 3, 4, 6, 7, 9]), (261, &[5]), (331, &[8])],
            23,
        )
        .await?;
        face(&mut a, 90.).await?;
        a.use_face(15, 3, 9, 1).await?;
        for p in [&mut a, &mut b] {
            p.expect_change(base, 23, 5).await?;
        }
        place(&mut a, 69, [15, 3, 10], 1).await?;
        let lever = a.change_at([15, 4, 10], 69).await?;
        b.expect_change([15, 4, 10], 69, lever).await?;
        let (wb, _) = b.open_container(base, 3, 9).await?;
        stock(&mut a, base, (35, 3, 11)).await?;
        expect_stock(&mut b, wb, Some((35, 3, 11))).await?;
        a.select(280, 0).await?;
        for _ in 0..2 {
            a.use_face(15, 4, 10, 1).await?;
        }
        b.expect_change([15, 4, 10], 69, lever | 8).await?;
        b.expect_change([15, 4, 10], 69, lever).await?;
        tokio::time::sleep(Duration::from_millis(310)).await;
        let (wa, slots) = a.open_container(base, 3, 9).await?;
        assert_eq!(slots[4], Some((35, 3, 11)));
        a.socket.write_all(&[101, wa]).await?;
        a.use_face(15, 4, 10, 1).await?;
        expect_stock(&mut b, wb, Some((35, 2, 11))).await?;
        let e = a.spawned_item((35, 1, 11)).await?;
        assert_eq!(b.spawned_item((35, 1, 11)).await?, e);
        assert_eq!(e.1, [515, 134, 304], "dispenser muzzle");
        for p in [&mut a, &mut b] {
            p.world_effect(1000, 0, Some(base)).await?;
            p.world_effect(2000, 5, Some(base)).await?;
        }
        game.stop().await?;
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_WOOL_DISPENSER") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Supplier").await?;
        let mut b = Peer::join(game.addr, "Receiver").await?;
        for p in [&mut a, &mut b] {
            assert_eq!(p.at(15, 4, 9).meta, 5);
            let (w, slots) = p.open_container(base, 3, 9).await?;
            assert_eq!(slots[4], Some((35, 2, 11)));
            p.socket.write_all(&[101, w]).await?;
        }
        a.dig(15, 4, 9).await?;
        for p in [&mut a, &mut b] {
            p.expect_change(base, 0, 0).await?;
            p.spawned_item((35, 2, 11)).await?;
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn two_range_operators_fire_projectiles_ignite_a_wall_and_collect_bottled_experience()
-> Result<()> {
    timeout(Duration::from_secs(28), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Gunner").await?;
        let mut b = Peer::join(game.addr, "Spotter").await?;
        let base = [9, 4, 9];
        a.travel([8.5, 4., 7.5], false).await?;
        b.travel([10.5, 4., 7.5], false).await?;
        face(&mut a, 90.).await?;
        place(&mut a, 23, [9, 3, 9], 1).await?;
        place(&mut a, 4, [12, 3, 9], 1).await?;
        place(&mut a, 69, [9, 3, 10], 1).await?;
        for p in [&mut a, &mut b] {
            p.expect_change(base, 23, 5).await?;
        }
        for (item, data, kind) in [
            (262, 0, 60),
            (332, 0, 61),
            (344, 0, 62),
            (373, 16396, 73),
            (384, 0, 75),
            (385, 0, 64),
        ] {
            stock(&mut a, base, (item, 1, data)).await?;
            b.use_face(9, 4, 10, 1).await?;
            let muzzle = if kind == 64 {
                [332, 144, 304]
            } else {
                [323, 144, 304]
            };
            let arrow = a.object_at(kind, muzzle).await?;
            assert_eq!(b.object_at(kind, muzzle).await?, arrow);
            if kind == 60 {
                assert_eq!(arrow.owner, arrow.id);
                assert!(arrow.motion.unwrap()[0] > 7500);
            }
            for p in [&mut a, &mut b] {
                p.world_effect(if kind == 64 { 1009 } else { 1002 }, 0, Some(base))
                    .await?;
                if kind == 73 || kind == 75 {
                    p.world_effect(2002, i32::from(data), None).await?;
                }
                if kind == 64 {
                    p.expect_change([11, 4, 9], 51, 0).await?;
                }
            }
            b.use_face(9, 4, 10, 1).await?;
        }
        b.use_face(9, 4, 10, 1).await?;
        for p in [&mut a, &mut b] {
            p.world_effect(1001, 0, Some(base)).await?;
        }
        a.fence().await?;
        b.fence().await?;
        let totals = [&a, &b].map(|p| p.orbs.values().map(|v| v.1).sum::<i16>());
        assert_eq!(totals[0], totals[1]);
        assert!((3..=11).contains(&totals[0]), "{totals:?}");
        b.dig(11, 4, 9).await?;
        // Both players have been in attraction range throughout the firing sequence.
        // Follow the most recent position of each uncollected orb and count both inventories.
        for _ in 0..24 {
            a.fence().await?;
            b.fence().await?;
            let credited = a.experience.map_or(0, |v| v.2) + b.experience.map_or(0, |v| v.2);
            if credited == totals[0] {
                break;
            }
            if let Some(pos) = b
                .orbs
                .keys()
                .find(|id| !b.removed.contains(id))
                .and_then(|id| b.movement.get(id))
                .copied()
            {
                b.travel(
                    [f64::from(pos[0]) / 32., 4., f64::from(pos[2]) / 32.],
                    false,
                )
                .await?;
            }
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
        assert_eq!(
            a.experience.map_or(0, |v| v.2) + b.experience.map_or(0, |v| v.2),
            totals[0],
            "released {:?}, first player {:?}, second player {:?}",
            b.orbs,
            a.experience,
            b.experience
        );
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn reopen_a_native_trap_and_let_the_other_player_release_its_saved_stock() -> Result<()> {
    use crate::world::World;
    timeout(Duration::from_secs(20), async {
        let temp = tempfile::tempdir()?;
        let dir = temp.path().join("trap");
        let (x, z) = if let Some(path) = std::env::var_os("KOUSAKA_QA_ORIGINAL_DISPENSER") {
            export_region_fixture(Path::new(&path), &dir)?;
            (1032, 1032)
        } else {
            std::fs::create_dir(&dir)?;
            let game = Running::start(&dir).await?;
            let mut a = Peer::join(game.addr, "Packer").await?;
            face(&mut a, 90.).await?;
            place(&mut a, 23, [9, 3, 9], 1).await?;
            place(&mut a, 69, [9, 3, 10], 1).await?;
            stock(&mut a, [9, 4, 9], (35, 3, 11)).await?;
            a.use_face(9, 4, 10, 1).await?;
            a.world_effect(1000, 0, Some([9, 4, 9])).await?;
            game.stop().await?;
            (9, 9)
        };
        {
            let w = World::open(&dir)?;
            for (name, offset) in [("clerk", -1.5), ("driver", 0.5)] {
                environment::supplies(
                    &w,
                    name,
                    [f64::from(x) + offset, 4., f64::from(z) - 1.5],
                    &[],
                )?;
            }
        }
        let game = Running::start(&dir).await?;
        let mut a = Peer::join(game.addr, "Clerk").await?;
        let mut b = Peer::join(game.addr, "Driver").await?;
        let pos = [x, 4, z];
        let (wa, stock) = a.open_container(pos, 3, 9).await?;
        let (wb, seen) = b.open_container(pos, 3, 9).await?;
        assert_eq!(stock[..9], seen[..9]);
        assert_eq!(stock[4], Some((35, 2, 11)));
        b.socket.write_all(&[101, wb]).await?;
        for _ in 0..2 {
            b.use_face(x, 4, z + 1, 1).await?;
        }
        expect_stock(&mut a, wa, Some((35, 1, 11))).await?;
        for p in [&mut a, &mut b] {
            p.world_effect(1000, 0, Some(pos)).await?;
            p.world_effect(2000, 5, Some(pos)).await?;
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn two_survivors_stock_a_trap_fire_an_arrow_and_fire_charge_and_hatch_a_pig() -> Result<()> {
    survival_trap(false).await
}

#[tokio::test]
async fn fire_resistance_stops_fire_charges_but_not_dispenser_arrows() -> Result<()> {
    survival_trap(true).await
}

async fn survival_trap(fireproof: bool) -> Result<()> {
    use crate::{config::Mode, world::World};
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            environment::supplies(
                &w,
                "ranger",
                [8.5, 4., 7.5],
                &[
                    (23, 1, 0),
                    (69, 1, 0),
                    (262, 1, 0),
                    (385, 1, 0),
                    (383, 1, 90),
                ],
            )?;
            environment::supplies(
                &w,
                "scout",
                [12.5, 4., 9.5],
                if fireproof { &[(373, 1, 8195)] } else { &[] },
            )?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Ranger").await?;
        let mut b = Peer::join(game.addr, "Scout").await?;
        face(&mut a, 90.).await?;
        a.use_face(9, 3, 9, 1).await?;
        b.expect_change([9, 4, 9], 23, 5).await?;
        a.socket.write_all(&[0x10, 0, 1]).await?;
        a.hotbar = 69;
        a.use_face(9, 3, 10, 1).await?;
        b.change_at([9, 4, 10], 69).await?;
        a.hotbar = -1;
        if fireproof {
            environment::held(&mut b, 0, 373, 8195).await?;
            b.use_face(-1, 255, -1, 255).await?;
            b.active_potion(12).await?;
            a.field(b.entity, 8, 14981690).await?;
        }
        tokio::time::sleep(Duration::from_millis(3100)).await;
        for (slot, stock, hp) in [
            (38, (262, 1, 0), 18),
            (39, (385, 1, 0), 13),
            (40, (383, 1, 90), 0),
        ] {
            let (w, slots) = a.open_container([9, 4, 9], 3, 9).await?;
            assert_eq!(slots[slot], Some(stock));
            assert!(a.click(w, slot as i16, 1, Some(stock), false).await?.0);
            assert!(a.click(w, 8, 2, None, false).await?.0);
            a.socket.write_all(&[101, w]).await?;
            a.use_face(9, 4, 10, 1).await?;
            if hp > 0 {
                let kind = if stock.0 == 262 { 60 } else { 64 };
                let pos = if kind == 60 {
                    [323, 144, 304]
                } else {
                    [332, 144, 304]
                };
                let shot = a.object_at(kind, pos).await?;
                assert_eq!(shot, b.object_at(kind, pos).await?);
                let target = b.entity;
                if fireproof && kind == 64 {
                    for p in [&mut a, &mut b] {
                        p.wait_destroyed(shot.id).await?;
                        tokio::time::sleep(Duration::from_millis(100)).await;
                        p.fence().await?;
                        assert!(!p.statuses.contains(&(target, 2)));
                        assert_eq!(
                            p.fields
                                .get(&target)
                                .and_then(|f| f.get(&0))
                                .copied()
                                .unwrap_or_default()
                                & 1,
                            0
                        );
                    }
                    assert_eq!(b.vitals.unwrap().0, 18);
                } else {
                    for p in [&mut a, &mut b] {
                        p.status(target, 2).await?;
                    }
                    b.fence().await?;
                    assert_eq!(b.vitals.unwrap().0, hp);
                }
                if kind == 64 && !fireproof {
                    for p in [&mut a, &mut b] {
                        p.field_matches(target, 0, |v| v & 1 != 0).await?;
                    }
                }
            } else {
                let pig = a.mob().await?;
                let seen = b.mob().await?;
                assert_eq!((pig.kind, pig.id), (90, seen.id));
                assert_eq!(pig.pos, [332, 128, 304]);
            }
            a.use_face(9, 4, 10, 1).await?;
            tokio::time::sleep(Duration::from_millis(650)).await;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut b = Peer::join(game.addr, "Scout").await?;
        assert_eq!(b.mob().await?.kind, 90);
        let (_, stock) = b.open_container([9, 4, 9], 3, 9).await?;
        assert!(stock[..9].iter().all(Option::is_none));
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn the_pending_dispenser_tick_survives_shutdown_and_releases_exactly_one_stack() -> Result<()>
{
    use crate::world::World;
    use fastnbt::Value;
    timeout(Duration::from_secs(18), async {
        let temp = tempfile::tempdir()?;
        let dir = temp.path().join("timed");
        let (x, z, face) = if let Some(path) = std::env::var_os("KOUSAKA_QA_DISPENSER_TIMER") {
            export_region_fixture(Path::new(&path), &dir)?;
            (1032i32, 1032i32, 5)
        } else {
            std::fs::create_dir(&dir)?;
            let game = Running::start(&dir).await?;
            let mut a = Peer::join(game.addr, "Setter").await?;
            let mut b = Peer::join(game.addr, "Timer").await?;
            a.travel([14.5, 4., 11.5], false).await?;
            b.travel([16.5, 4., 11.5], false).await?;
            face(&mut a, 0.).await?;
            place(&mut a, 23, [15, 3, 9], 1).await?;
            place(&mut a, 69, [16, 3, 9], 1).await?;
            let lever = b.change_at([16, 4, 9], 69).await?;
            stock(&mut a, [15, 4, 9], (35, 3, 11)).await?;
            a.use_face(16, 4, 9, 1).await?;
            b.expect_change([16, 4, 9], 69, lever | 8).await?;
            game.stop().await?;
            if let Some(dest) = std::env::var_os("KOUSAKA_QA_EXPORT_DISPENSER_TIMER") {
                export_region_fixture(&dir, Path::new(&dest))?;
            }
            (15, 9, 2)
        };
        let region_name = format!("region/r.{}.{}.mca", x.div_euclid(512), z.div_euclid(512));
        let data = {
            let mut region =
                fastanvil::Region::from_stream(std::fs::File::open(dir.join(region_name))?)?;
            region
                .read_chunk(
                    (x.div_euclid(16).rem_euclid(32)) as usize,
                    (z.div_euclid(16).rem_euclid(32)) as usize,
                )?
                .unwrap()
        };
        let Value::Compound(root) = fastnbt::from_bytes(&data)? else {
            unreachable!()
        };
        let Value::Compound(level) = &root["Level"] else {
            unreachable!()
        };
        let Value::List(ticks) = &level["TileTicks"] else {
            unreachable!()
        };
        let pending = ticks.iter().any(|v| {
            let Value::Compound(t) = v else { return false };
            t["x"] == Value::Int(x)
                && t["z"] == Value::Int(z)
                && t["i"] == Value::Int(23)
                && matches!(t["t"], Value::Int(0..=4))
        });
        assert!(pending, "saved dispenser tick at ({x}, 4, {z}): {ticks:?}");
        {
            let w = World::open(&dir)?;
            for (name, dx) in [("setter", -1.5), ("timer", 1.5)] {
                environment::supplies(&w, name, [f64::from(x) + dx, 4., f64::from(z) + 2.5], &[])?;
            }
        }
        let game = Running::start(&dir).await?;
        let mut a = Peer::join(game.addr, "Setter").await?;
        let mut b = Peer::join(game.addr, "Timer").await?;
        for p in [&mut a, &mut b] {
            assert_eq!(p.at(x, 4, z).meta, face);
            p.spawned_item((35, 1, 11)).await?;
            let (w, slots) = p.open_container([x, 4, z], 3, 9).await?;
            assert_eq!(slots[4], Some((35, 2, 11)));
            p.socket.write_all(&[101, w]).await?;
        }
        tokio::time::sleep(Duration::from_millis(320)).await;
        let (_, slots) = a.open_container([x, 4, z], 3, 9).await?;
        assert_eq!(slots[4], Some((35, 2, 11)));
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn mixed_stock_fires_one_random_occupied_slot_and_ejects_buckets_boats_and_tnt_as_items()
-> Result<()> {
    use std::collections::BTreeSet;
    timeout(Duration::from_secs(18), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Quartermaster").await?;
        let mut b = Peer::join(game.addr, "Verifier").await?;
        a.travel([8.5, 4., 6.5], false).await?;
        b.travel([10.5, 4., 6.5], false).await?;
        face(&mut a, 180.).await?;
        place(&mut a, 23, [9, 3, 9], 1).await?;
        b.expect_change([9, 4, 9], 23, 3).await?;
        place(&mut a, 69, [8, 3, 9], 1).await?;
        b.change_at([8, 4, 9], 69).await?;
        let cargo = [
            (325, 1, 0),
            (326, 1, 0),
            (327, 1, 0),
            (328, 1, 0),
            (333, 1, 0),
            (259, 1, 7),
            (46, 1, 0),
            (373, 1, 12),
        ];
        for (i, &(id, n, d)) in cargo.iter().enumerate() {
            a.set_stack(37 + i as i16, id, n, d).await?;
        }
        let (w, _) = a.open_container([9, 4, 9], 3, 9).await?;
        for (i, &item) in cargo.iter().enumerate() {
            assert!(
                a.click(w, 37 + i as i16, 2 * i as i16 + 1, Some(item), false)
                    .await?
                    .0
            );
            assert!(a.click(w, i as i16, 2 * i as i16 + 2, None, false).await?.0);
        }
        a.socket.write_all(&[101, w]).await?;
        a.select(280, 0).await?;
        let (w, initial) = b.open_container([9, 4, 9], 3, 9).await?;
        let mut held: BTreeSet<_> = initial[..9].iter().flatten().copied().collect();
        assert_eq!(held.len(), cargo.len());
        for _ in 0..cargo.len() {
            a.use_face(8, 4, 9, 1).await?;
            let after = loop {
                b.packet(0x68).await?;
                let slots = b.contents(w).await?;
                let visible: BTreeSet<_> = slots[..9].iter().flatten().copied().collect();
                if visible.len() != held.len() {
                    break visible;
                }
            };
            assert_eq!(after.len() + 1, held.len());
            assert!(after.is_subset(&held));
            let released = *held.difference(&after).next().unwrap();
            let launched = a.spawned_item(released).await?;
            assert_eq!(b.spawned_item(released).await?, launched);
            assert_eq!(launched.1, [304, 134, 323]);
            assert_eq!(a.drop_velocity[&launched.0], b.drop_velocity[&launched.0]);
            held = after;
            a.use_face(8, 4, 9, 1).await?;
        }
        for p in [&mut a, &mut b] {
            p.world_effect(2000, 7, Some([9, 4, 9])).await?;
            p.fence().await?;
            assert!(p.objects.iter().all(|o| !matches!(o.kind, 1 | 10 | 50)));
        }
        let c = Peer::join(game.addr, "Inspector").await?;
        assert_eq!(c.at(9, 4, 10).id, 0);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn splash_fire_resistance_protects_a_cow_from_a_fire_charge_but_not_an_arrow() -> Result<()> {
    for (protect, item, kind) in [(false, 385, 64), (true, 385, 64), (true, 262, 60)] {
        timeout(Duration::from_secs(18), async {
            let dir = tempfile::tempdir()?;
            let game = Running::start(dir.path()).await?;
            let mut a = Peer::join(game.addr, "Brewer").await?;
            let mut b = Peer::join(game.addr, "Scout").await?;
            let base = [9, 4, 9];
            face(&mut a, 90.).await?;
            place(&mut a, 23, [9, 3, 9], 1).await?;
            b.expect_change(base, 23, 5).await?;
            place(&mut a, 69, [9, 3, 10], 1).await?;
            b.change_at([9, 4, 10], 69).await?;
            stock(&mut a, base, (item, 1, 0)).await?;
            a.travel([12.5, 4., 6.5], false).await?;
            for (x, z) in [(11, 8), (12, 8), (13, 9), (11, 10), (12, 10)] {
                place(&mut a, 4, [x, 3, z], 1).await?;
                b.expect_change([x, 4, z], 4, 0).await?;
            }
            // Leave a one-block opening into the pen for the projectile.
            place(&mut a, 4, [11, 4, 8], 1).await?;
            place(&mut a, 4, [11, 5, 8], 3).await?;
            b.expect_change([11, 5, 9], 4, 0).await?;
            a.select(383, 92).await?;
            a.use_face(12, 3, 9, 1).await?;
            let cow = a.mob().await?;
            assert_eq!((cow.kind, cow.id), (92, b.mob().await?.id));
            if protect {
                a.select(373, 16387).await?;
                splash::toss(&mut a, 0, 16387, 35.).await?;
                for p in [&mut a, &mut b] {
                    p.field(cow.id, 8, 14981690).await?;
                }
            }
            a.travel([8.5, 4., 7.5], false).await?;
            a.select(280, 0).await?;
            a.use_face(9, 4, 10, 1).await?;
            let muzzle = if kind == 64 {
                [332, 144, 304]
            } else {
                [323, 144, 304]
            };
            let shot = a.object_at(kind, muzzle).await?;
            assert_eq!(b.object_at(kind, muzzle).await?, shot);
            for p in [&mut a, &mut b] {
                p.wait_destroyed(shot.id).await?;
                if !protect || kind == 60 {
                    p.status(cow.id, 2).await?;
                    if kind == 64 {
                        p.field_matches(cow.id, 0, |flags| flags & 1 != 0).await?;
                    }
                }
                p.fence().await?;
                if protect && kind == 64 {
                    assert!(!p.statuses.contains(&(cow.id, 2)));
                }
                assert_eq!(p.fields[&cow.id][&0] & 1, i32::from(!protect));
            }
            game.stop().await?;
            let saved = splash::saved_creatures(dir.path(), (0, 0))?;
            let (hp, effects) = &saved["Cow"];
            assert_eq!(*hp == 10, protect && kind == 64);
            assert_eq!(effects.contains(&12), protect);
            if protect {
                let game = Running::start(dir.path()).await?;
                let mut late = Peer::join(game.addr, "Rancher").await?;
                let seen = late.mob().await?;
                assert_eq!(
                    (seen.kind, seen.meta[&0] & 1, seen.meta[&8]),
                    (92, 0, 14981690)
                );
                game.stop().await?;
            }
            Ok::<_, anyhow::Error>(())
        })
        .await??;
    }
    Ok(())
}
