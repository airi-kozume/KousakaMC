//! Multiplayer coverage for tests/reference_gameplay.py furnace comparisons.
use super::{
    environment::{p, supplies},
    *,
};
use crate::{config::Mode, world::World};

#[test]
fn wood_block_ids_and_inventory_items_are_distinct() {
    for id in [5, 17, 25, 47, 53, 54, 58, 63, 64, 68, 72, 84, 85, 96, 107] {
        assert_eq!(crate::world::fuel(id), 300, "block {id}");
    }
    for id in [
        26, 35, 43, 44, 50, 65, 69, 268, 269, 270, 271, 290, 323, 324, 333,
    ] {
        assert_eq!(crate::world::fuel(id), 0, "item {id}");
    }
}

#[tokio::test]
async fn wood_fuel_and_lava_bucket_consumption_survive_restart() -> Result<()> {
    timeout(Duration::from_secs(35), async {
        let dir = tempfile::tempdir()?;
        let trials = [
            (327, 20000),
            (25, 300),
            (72, 300),
            (84, 300),
            (324, 0),
            (44, 0),
        ];
        let items = trials.map(|(id, _)| (id, 1, if id == 44 { 2 } else { 0 }));
        {
            let mut world = World::open_mode(dir.path(), Some(Mode::Survival))?;
            world.fixture_blocks(&(7..13).map(|x| (p(x, 4, 8), 61, 2)).collect::<Vec<_>>())?;
            supplies(&world, "stoker", [9.5, 4., 10.5], &items)?;
            supplies(&world, "glazier", [10.5, 4., 10.5], &[(12, 1, 0); 6])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Glazier").await?;
        let mut b = Peer::join(game.addr, "Stoker").await?;
        for (index, (id, total)) in trials.into_iter().enumerate() {
            let pos = [7 + index as i32, 4, 8];
            let (wa, _) = a.open_container(pos, 2, 3).await?;
            let (wb, _) = b.open_container(pos, 2, 3).await?;
            let slot = 30 + index as i16;
            let sand = Some((12, 1, 0));
            let fuel = Some(items[index]);
            assert_eq!(a.click(wa, slot, 1, sand, false).await?.2, sand);
            assert!(a.click(wa, 0, 2, None, false).await?.0);
            assert_eq!(b.click(wb, slot, 1, fuel, false).await?.2, fuel);
            assert!(b.click(wb, 1, 2, None, false).await?.0);
            for (peer, w) in [(&mut a, wa), (&mut b, wb)] {
                if total > 0 {
                    peer.expect_change(pos, 62, 2).await?;
                    // The window refresh can follow the block change and chat echo.
                    while peer.properties.get(&(w, 2)) != Some(&total) {
                        peer.packet(0x69).await?;
                        peer.read_property().await?;
                    }
                }
                peer.fence().await?;
                assert_eq!(
                    peer.properties.get(&(w, 2)).copied().unwrap_or_default(),
                    total,
                    "fuel {id}"
                );
                peer.socket.write_all(&[0x65, w]).await?;
                peer.hotbar = -1;
            }
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Glazier").await?;
        let mut b = Peer::join(game.addr, "Stoker").await?;
        for (index, (id, total)) in trials.into_iter().enumerate() {
            let x = 7 + index as i32;
            for peer in [&mut a, &mut b] {
                assert_eq!(
                    peer.at(x, 4, 8).id,
                    if total > 0 { 62 } else { 61 },
                    "fuel {id}"
                );
                let (w, slots) = peer.open_container([x, 4, 8], 2, 3).await?;
                assert_eq!(slots[1], (total == 0).then_some(items[index]), "fuel {id}");
                peer.socket.write_all(&[0x65, w]).await?;
            }
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn saturated_outputs_and_interrupted_smelt() -> Result<()> {
    use crate::inventory::Item;
    timeout(Duration::from_secs(40), async {
        let dir = tempfile::tempdir()?;
        let sand = Some((12, 2, 0));
        let coal = Some((263, 1, 0));
        let full = Some((20, 64, 0));
        let almost = Some((20, 63, 0));
        let stone = Some((1, 1, 0));
        let initial = [
            [sand, coal, full],
            [sand, coal, stone],
            [sand, None, almost],
        ];
        {
            let mut world = World::open_mode(dir.path(), Some(Mode::Survival))?;
            for (x, items) in (8..=10).zip(initial) {
                world.fixture_furnace(
                    p(x, 4, 8),
                    items.map(|s| s.map(|(id, count, data)| Item::new(id, count, data))),
                    0,
                )?;
            }
            if let Some(dest) = std::env::var_os("KOUSAKA_QA_FURNACES") {
                export_region_fixture(dir.path(), Path::new(&dest))?;
            }
            supplies(&world, "glazier", [9.5, 4., 10.5], &[(263, 1, 0)])?;
            supplies(&world, "stoker", [10.5, 4., 10.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Glazier").await?;
        let mut b = Peer::join(game.addr, "Stoker").await?;
        for (x, expected) in (8..=9).zip(initial) {
            for peer in [&mut a, &mut b] {
                assert_eq!(peer.at(x, 4, 8).id, 61);
                let (w, slots) = peer.open_container([x, 4, 8], 2, 3).await?;
                assert_eq!(slots[..3], expected);
                peer.socket.write_all(&[0x65, w]).await?;
            }
        }
        let (wa, sa) = a.open_container([10, 4, 8], 2, 3).await?;
        let (wb, sb) = b.open_container([10, 4, 8], 2, 3).await?;
        assert_eq!(sa[..3], initial[2]);
        assert_eq!(sb[..3], initial[2]);
        assert_eq!(a.click(wa, 30, 1, coal, false).await?.2, coal);
        assert!(a.click(wa, 1, 2, None, false).await?.0);
        a.hotbar = -1;
        for (peer, w) in [(&mut a, wa), (&mut b, wb)] {
            peer.expect_change([10, 4, 8], 62, 2).await?;
            progress(peer, w, |cook, _| cook >= 30).await?;
        }
        assert_eq!(a.click(wa, 0, 3, sand, false).await?.2, sand);
        for (peer, w) in [(&mut a, wa), (&mut b, wb)] {
            progress(peer, w, |cook, burn| cook == 0 && burn < 1560).await?;
        }
        assert!(a.click(wa, 0, 4, None, false).await?.0);
        for (peer, w) in [(&mut a, wa), (&mut b, wb)] {
            progress(peer, w, |cook, _| cook > 0).await?;
        }
        tokio::try_join!(saturated(&mut a, wa), saturated(&mut b, wb))?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        for name in ["Glazier", "Stoker"] {
            let mut peer = Peer::join(game.addr, name).await?;
            let (_, slots) = peer.open_container([10, 4, 8], 2, 3).await?;
            assert_eq!(slots[..3], [Some((12, 1, 0)), None, full]);
        }
        game.stop().await
    })
    .await?
}

async fn progress(peer: &mut Peer, w: u8, reached: impl Fn(i16, i16) -> bool) -> Result<()> {
    loop {
        peer.packet(0x69).await?;
        peer.read_property().await?;
        if let (Some(&cook), Some(&burn)) =
            (peer.properties.get(&(w, 0)), peer.properties.get(&(w, 1)))
            && burn > 0
            && reached(cook, burn)
        {
            return Ok(());
        }
    }
}

async fn saturated(peer: &mut Peer, w: u8) -> Result<()> {
    loop {
        peer.packet(0x68).await?;
        let slots = peer.contents(w).await?;
        if slots[2] == Some((20, 64, 0)) {
            assert_eq!(slots[..2], [Some((12, 1, 0)), None]);
            break;
        }
    }
    progress(peer, w, |cook, burn| cook == 0 && burn < 1300).await
}

#[tokio::test]
async fn shift_loaded_ores_produce_one_drop_each() -> Result<()> {
    timeout(Duration::from_secs(35), async {
        let dir = tempfile::tempdir()?;
        let ores = [16, 21, 56, 73].map(|id| (id, 1, 0));
        let results = [(263, 1, 0), (351, 1, 4), (264, 1, 0), (331, 1, 0)];
        let coal = (263, 1, 0);
        {
            let mut world = World::open_mode(dir.path(), Some(Mode::Survival))?;
            world.fixture_blocks(&(8..12).map(|x| (p(x, 4, 8), 61, 2)).collect::<Vec<_>>())?;
            supplies(&world, "miner", [9.5, 4., 10.5], &ores)?;
            supplies(&world, "stoker", [10.5, 4., 10.5], &[coal; 4])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Miner").await?;
        let mut b = Peer::join(game.addr, "Stoker").await?;
        for (i, ore) in ores.into_iter().enumerate() {
            let at = [8 + i as i32, 4, 8];
            let slot = 30 + i as i16;
            let (wa, _) = a.open_container(at, 2, 3).await?;
            let (wb, _) = b.open_container(at, 2, 3).await?;
            let (ok, slots, cursor) = a.click_mode(wa, slot, 1, Some(ore), false, true).await?;
            assert!(ok && cursor.is_none());
            assert_eq!(slots[0], Some(ore));
            let (ok, _, cursor) = b.click_mode(wb, slot, 1, Some(coal), false, true).await?;
            assert!(ok && cursor.is_none());
            for peer in [&mut a, &mut b] {
                peer.hotbar = -1;
                peer.expect_change(at, 62, 2).await?;
            }
            if i + 1 == ores.len() {
                tokio::try_join!(
                    progress(&mut a, wa, |_, burn| burn < 1390),
                    progress(&mut b, wb, |_, burn| burn < 1390)
                )?;
            }
            a.socket.write_all(&[0x65, wa]).await?;
            b.socket.write_all(&[0x65, wb]).await?;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Miner").await?;
        let mut b = Peer::join(game.addr, "Stoker").await?;
        for (x, expected) in (8..12).zip(results) {
            for peer in [&mut a, &mut b] {
                let (w, slots) = peer.open_container([x, 4, 8], 2, 3).await?;
                assert_eq!(slots[..3], [None, None, Some(expected)]);
                peer.socket.write_all(&[0x65, w]).await?;
            }
        }
        game.stop().await
    })
    .await?
}

#[test]
fn historical_smelting_controls_stay_cold() {
    for id in [
        74, 82, 87, 98, 103, 110, 111, 112, 121, 367, 263, 1, 2, 3, 5, 6, 13, 18, 24, 80,
    ] {
        assert!(crate::world::smelt(id).is_none(), "input {id}");
    }
}

#[tokio::test]
async fn native_furnace_burn_totals() -> Result<()> {
    use crate::inventory::Item;
    timeout(Duration::from_secs(30), async {
        let dir = tempfile::tempdir()?;
        let cases = [
            (Some(263), 900),
            (None, 900),
            (Some(280), 900),
            (Some(1), 900),
            (Some(263), 0),
        ];
        let mut world = World::open_mode(dir.path(), Some(Mode::Survival))?;
        for (x, (fuel, burn)) in (7..=11).zip(cases) {
            world.fixture_furnace(
                p(x, 4, 8),
                [None, fuel.map(|id| Item::new(id, 1, 0)), None],
                burn,
            )?;
        }
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_BURN") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        supplies(&world, "glazier", [9.5, 4., 10.5], &[])?;
        supplies(&world, "stoker", [10.5, 4., 10.5], &[])?;
        drop(world);
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Glazier").await?;
        let mut b = Peer::join(game.addr, "Stoker").await?;
        for (x, total) in (7..=11).zip([1600, 0, 100, 0, 1600]) {
            let at = [x, 4, 8];
            let (wa, sa) = a.open_container(at, 2, 3).await?;
            let (wb, sb) = b.open_container(at, 2, 3).await?;
            assert_eq!(sa[..3], sb[..3]);
            for (peer, w) in [(&mut a, wa), (&mut b, wb)] {
                while !peer.properties.contains_key(&(w, 2)) {
                    peer.packet(0x69).await?;
                    peer.read_property().await?;
                }
                assert_eq!(peer.properties[&(w, 2)], total, "at {at:?}");
                assert_eq!(peer.properties[&(w, 1)] > 0, x < 11);
            }
            if x == 7 {
                let coal = Some((263, 1, 0));
                assert_eq!(a.click(wa, 1, 1, coal, false).await?.2, coal);
                assert!(a.click(wa, 31, 2, None, false).await?.0);
                loop {
                    b.packet(0x68).await?;
                    if b.contents(wb).await?[1].is_none() {
                        break;
                    }
                }
                let previous = b.properties[&(wb, 1)];
                progress(&mut b, wb, |_, burn| burn < previous).await?;
                assert_eq!(b.properties[&(wb, 2)], 1600);
            }
            a.socket.write_all(&[0x65, wa]).await?;
            b.socket.write_all(&[0x65, wb]).await?;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut b = Peer::join(game.addr, "Stoker").await?;
        let (w, slots) = b.open_container([7, 4, 8], 2, 3).await?;
        assert!(slots[1].is_none());
        while !b.properties.contains_key(&(w, 2)) {
            b.packet(0x69).await?;
            b.read_property().await?;
        }
        assert_eq!(b.properties[&(w, 2)], 1600);
        game.stop().await
    })
    .await?
}
