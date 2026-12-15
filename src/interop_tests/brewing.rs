//! Workbench to brewing stand, shared inventory, progress and native restart.
use super::*;
use crate::{config::Mode, world::World};
const STAND: [i32; 3] = [9, 4, 7];

async fn tick_property(peer: &mut Peer, w: u8, maximum: i16) -> Result<i16> {
    loop {
        peer.packet(0x69).await?;
        let id = peer.socket.read_u8().await?;
        let key = peer.socket.read_i16().await?;
        let value = peer.socket.read_i16().await?;
        if id == w && key == 0 && value > 0 && value <= maximum {
            return Ok(value);
        }
    }
}
async fn products(peer: &mut Peer, w: u8, damage: i16) -> Result<Vec<Stack>> {
    loop {
        peer.packet(0x68).await?;
        let s = peer.contents(w).await?;
        if s[..3].iter().all(|v| *v == Some((373, 1, damage))) {
            return Ok(s);
        }
    }
}

#[tokio::test]
async fn brewers_craft_a_stand_fill_bottles_and_finish_shared_potions_after_restart() -> Result<()>
{
    timeout(Duration::from_secs(77), async {
        let dir = tempfile::tempdir()?;
        {
            let mut world = World::open_mode(dir.path(), Some(Mode::Survival))?;
            world.fixture_blocks(&[
                (environment::p(8, 4, 9), 58, 0),
                (environment::p(10, 3, 9), 9, 0),
            ])?;
            environment::supplies(
                &world,
                "brewer",
                [9.5, 4., 9.5],
                &[(20, 3, 0), (369, 1, 0), (4, 3, 0), (372, 2, 0), (382, 1, 0)],
            )?;
            environment::supplies(&world, "helper", [11.5, 4., 8.5], &[(257, 1, 0)])?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Brewer").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        let (bench, _) = a.open_container([8, 4, 9], 1, 9).await?;
        let mut seq = 0;
        for (source, id, n, cells) in [(38, 369, 1, &[2][..]), (39, 4, 3, &[4, 5, 6][..])] {
            seq += 1;
            assert!(
                a.click(bench, source, seq, Some((id, n, 0)), false)
                    .await?
                    .0
            );
            for &cell in cells {
                seq += 1;
                assert!(a.click(bench, cell, seq, None, true).await?.0);
            }
        }
        seq += 1;
        assert_eq!(
            a.click(bench, 0, seq, Some((379, 1, 0)), false).await?.2,
            Some((379, 1, 0))
        );
        seq += 1;
        assert!(a.click(bench, 38, seq, None, false).await?.0);
        seq += 1;
        assert!(a.click(bench, 37, seq, Some((20, 3, 0)), false).await?.0);
        for cell in [1, 3, 5] {
            seq += 1;
            assert!(a.click(bench, cell, seq, None, true).await?.0);
        }
        seq += 1;
        assert_eq!(
            a.click(bench, 0, seq, Some((374, 3, 0)), false).await?.2,
            Some((374, 3, 0))
        );
        seq += 1;
        assert!(a.click(bench, 37, seq, None, false).await?.0);
        a.socket.write_all(&[0x65, bench]).await?;
        environment::held(&mut a, 1, 379, 0).await?;
        a.use_face(9, 3, 7, 1).await?;
        b.expect_change(STAND, 117, 0).await?;
        environment::held(&mut a, 0, 374, 0).await?;
        for _ in 0..3 {
            environment::aim_bucket(&mut a, 55., 374).await?;
            a.fence().await?;
        }
        b.fence().await?;
        assert!(matches!(b.at(10, 3, 9).id, 8 | 9));
        a.hotbar = 373;
        let (wa, sa) = a.open_container(STAND, 5, 4).await?;
        let (wb, _) = b.open_container(STAND, 5, 4).await?;
        assert_eq!(&sa[31..34], &[Some((373, 1, 0)); 3]);
        seq = 0;
        for i in 0..3 {
            seq += 1;
            assert!(a.click(wa, 31 + i, seq, Some((373, 1, 0)), false).await?.0);
            seq += 1;
            assert!(a.click(wa, i, seq, None, false).await?.0);
            b.expect_change(STAND, 117, (1 << (i + 1)) - 1).await?;
        }
        seq += 1;
        assert!(a.click(wa, 34, seq, Some((372, 2, 0)), false).await?.0);
        seq += 1;
        assert!(a.click(wa, 3, seq, None, false).await?.0);
        let before = tick_property(&mut b, wb, 365).await?;
        game.stop().await?;
        if let Some(dest) = std::env::var_os("KOUSAKA_EXPORT_BREWING") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Brewer").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        for p in [&mut a, &mut b] {
            assert_eq!(p.at(9, 4, 7).meta, 7);
        }
        let (wa, sa) = a.open_container(STAND, 5, 4).await?;
        let (wb, sb) = b.open_container(STAND, 5, 4).await?;
        assert_eq!(&sa[..4], &sb[..4]);
        assert_eq!(sa[3], Some((372, 2, 0)));
        assert!(tick_property(&mut a, wa, 400).await? <= before);
        // Move the ingredient from the helper's interface after both clients see the batch.
        let (first, second) = tokio::try_join!(products(&mut a, wa, 16), products(&mut b, wb, 16))?;
        assert_eq!(
            (first[3], second[3]),
            (Some((372, 1, 0)), Some((372, 1, 0)))
        );
        assert!(b.click(wb, 3, 1, Some((372, 1, 0)), false).await?.0);
        assert!(b.click(wb, 32, 2, None, false).await?.0);
        assert!(a.click(wa, 35, 1, Some((382, 1, 0)), false).await?.0);
        assert!(a.click(wa, 3, 2, None, false).await?.0);
        let (first, second) =
            tokio::try_join!(products(&mut a, wa, 8197), products(&mut b, wb, 8197))?;
        assert_eq!((first[3], second[3]), (None, None));
        assert!(b.click(wb, 0, 3, Some((373, 1, 8197)), false).await?.0);
        assert!(b.click(wb, 33, 4, None, false).await?.0);
        a.expect_change(STAND, 117, 6).await?;
        game.stop().await?;
        let world = World::open(dir.path())?;
        let (_, inv) = world.player("helper")?.unwrap();
        assert_eq!(
            inv.slots[38].as_ref().map(|s| (s.id, s.damage)),
            Some((373, 8197))
        );
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn two_alchemists_compare_corruption_duration_strength_and_splash_batches() -> Result<()> {
    timeout(Duration::from_secs(48), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Alchemist").await?;
        let mut b = Peer::join(game.addr, "Apprentice").await?;
        b.step([10.5, 4., 9.5], true).await?;
        let rows = [
            (7, 376, [16389, 16417, 16450], [24588, 24616, 24650]),
            (8, 331, [8225, 8229, 8233], [8257, 8261, 8265]),
            (9, 348, [8193, 8194, 8195], [8225, 8226, 8195]),
            (6, 376, [16384, 16416, 16448], [24584, 24616, 24648]),
            (11, 289, [24588, 8197, 24586], [24588, 16389, 24586]),
            (12, 289, [24588, 24584, 24586], [24588, 24584, 24586]),
            (10, 289, [0, 16, 8197], [0, 16, 16389]),
        ];
        for (x, reagent, inputs, _) in rows {
            a.select(379, 0).await?;
            a.use_face(x, 3, 7, 1).await?;
            b.expect_change([x, 4, 7], 117, 0).await?;
            for (i, damage) in inputs.into_iter().enumerate() {
                a.set_stack(36 + i as i16, 373, 1, damage).await?;
            }
            a.set_stack(39, reagent, 1, 0).await?;
            let (w, _) = a.open_container([x, 4, 7], 5, 4).await?;
            for (i, (item, damage)) in inputs
                .map(|v| (373, v))
                .into_iter()
                .chain([(reagent, 0)])
                .enumerate()
            {
                let i = i as i16;
                assert!(
                    a.click(w, 31 + i, i * 2 + 1, Some((item, 1, damage)), false)
                        .await?
                        .0
                );
                assert!(a.click(w, i, i * 2 + 2, None, false).await?.0);
            }
            for mask in [1, 3, 7] {
                b.expect_change([x, 4, 7], 117, mask).await?;
            }
            a.socket.write_all(&[0x65, w]).await?;
        }
        let pos = [10, 4, 7];
        let (wa, _) = a.open_container(pos, 5, 4).await?;
        let (wb, _) = b.open_container(pos, 5, 4).await?;
        async fn wait_for_splash(p: &mut Peer, w: u8) -> Result<()> {
            loop {
                p.packet(0x68).await?;
                let slots = p.contents(w).await?;
                if slots[2] == Some((373, 1, 16389)) {
                    assert_eq!(slots[3], None);
                    return Ok(());
                }
            }
        }
        tokio::try_join!(wait_for_splash(&mut a, wa), wait_for_splash(&mut b, wb))?;
        a.socket.write_all(&[0x65, wa]).await?;
        b.socket.write_all(&[0x65, wb]).await?;
        for (x, reagent, inputs, expected) in rows {
            for p in [&mut a, &mut b] {
                let (w, s) = p.open_container([x, 4, 7], 5, 4).await?;
                assert_eq!(&s[..3], &expected.map(|m| Some((373, 1, m))));
                assert_eq!(s[3], (inputs == expected).then_some((reagent, 1, 0)));
                p.socket.write_all(&[0x65, w]).await?;
            }
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn removing_the_reagent_cancels_and_mining_a_running_stand_releases_its_contents()
-> Result<()> {
    timeout(Duration::from_secs(28), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            environment::supplies(
                &w,
                "owner",
                [8.5, 4., 8.5],
                &[(379, 1, 0), (373, 1, 0), (372, 2, 0)],
            )?;
            environment::supplies(&w, "miner", [10.5, 4., 8.5], &[(257, 1, 0)])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Owner").await?;
        let mut b = Peer::join(game.addr, "Miner").await?;
        a.use_face(9, 3, 7, 1).await?;
        b.expect_change(STAND, 117, 0).await?;
        a.hotbar = -1;
        let (w, _) = a.open_container(STAND, 5, 4).await?;
        for (i, from, to, item) in [(0, 32, 0, (373, 1, 0)), (1, 33, 3, (372, 2, 0))] {
            assert!(a.click(w, from, 2 * i + 1, Some(item), false).await?.0);
            assert!(a.click(w, to, 2 * i + 2, None, false).await?.0);
        }
        tick_property(&mut a, w, 385).await?;
        assert!(a.click(w, 3, 5, Some((372, 2, 0)), false).await?.0);
        assert!(a.click(w, 33, 6, None, false).await?.0);
        let (v, s) = b.open_container(STAND, 5, 4).await?;
        assert_eq!(&s[..4], &[Some((373, 1, 0)), None, None, None]);
        b.packet(0x69).await?;
        assert_eq!(b.socket.read_u8().await?, v);
        assert_eq!(b.socket.read_i16().await?, 0);
        assert_eq!(b.socket.read_i16().await?, 0);
        b.socket.write_all(&[0x65, v]).await?;
        assert!(a.click(w, 33, 7, Some((372, 2, 0)), false).await?.0);
        assert!(a.click(w, 3, 8, None, false).await?.0);
        tick_property(&mut a, w, 395).await?;
        b.dig(9, 4, 7).await?;
        tokio::time::sleep(Duration::from_millis(450)).await;
        b.dig_status(9, 4, 7, 2).await?;
        a.packet(0x65).await?;
        assert_eq!(a.socket.read_u8().await?, w);
        for p in [&mut b, &mut a] {
            p.expect_change(STAND, 0, 0).await?;
        }
        for id in [379, 373, 372] {
            let one = a.drop_of_kind(id).await?;
            let two = b.drop_of_kind(id).await?;
            assert_eq!(one, two);
            assert_eq!(one.1, (id, if id == 372 { 2 } else { 1 }, 0));
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let a = Peer::join(game.addr, "Owner").await?;
        assert_eq!(a.at(9, 4, 7).id, 0);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn creative_bottle_filling_keeps_a_stack_and_replaces_the_final_single() -> Result<()> {
    timeout(Duration::from_secs(14), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open(dir.path())?;
            w.fixture_blocks(&[
                (environment::p(10, 3, 9), 9, 0),
                (environment::p(9, 4, 7), 117, 0),
            ])?;
            environment::supplies(&w, "collector", [9.5, 4., 9.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Collector").await?;
        let mut b = Peer::join(game.addr, "Viewer").await?;
        for count in [3, 1] {
            a.set_stack(36, 374, count, 0).await?;
            environment::aim_bucket(&mut a, 55., 374).await?;
            a.fence().await?;
            let (w, slots) = a.open_container(STAND, 5, 4).await?;
            assert_eq!(
                slots[31],
                Some(if count == 1 { (373, 1, 0) } else { (374, 3, 0) })
            );
            assert_eq!(slots[32], Some((373, 1, 0)));
            a.socket.write_all(&[0x65, w]).await?;
        }
        b.fence().await?;
        let water = b.at(10, 3, 9);
        assert!(matches!(water.id, 8 | 9));
        assert_eq!(water.meta, 0);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn stand_shift_clicks_move_supplies_between_hotbar_and_backpack() -> Result<()> {
    timeout(Duration::from_secs(25), async {
        let dir = tempfile::tempdir()?;
        let supplies = [
            (379, 1, 0),
            (374, 3, 0),
            (373, 1, 16),
            (372, 2, 0),
            (376, 1, 0),
            (1, 1, 0),
            (373, 1, 16384),
        ];
        {
            let mut world = World::open_mode(dir.path(), Some(Mode::Survival))?;
            world.fixture_blocks(&[(environment::p(9, 4, 7), 117, 0)])?;
            environment::supplies(&world, "brewer", [9.5, 4., 9.5], &supplies)?;
            environment::supplies(&world, "helper", [10.5, 4., 9.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Brewer").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        let (wb, _) = b.open_container(STAND, 5, 4).await?;
        let items = supplies.map(Some);
        for (from, to) in [(32, 4), (4, 32)] {
            let (w, slots) = a.open_container(STAND, 5, 4).await?;
            assert_eq!(slots[from..from + 6], items[1..]);
            for (i, &item) in items[1..].iter().enumerate() {
                let (ok, s, cursor) = a
                    .click_mode(w, (from + i) as i16, i as i16 + 1, item, false, true)
                    .await?;
                assert!(ok && cursor.is_none());
                assert_eq!(s[..4], [None; 4]);
                assert_eq!(s[from + i], None);
                assert_eq!(s[to + i], item);
            }
            a.socket.write_all(&[0x65, w]).await?;
        }
        let (w, s) = a.open_container(STAND, 5, 4).await?;
        assert_eq!(s[31..38], items);
        for (seq, (slot, item)) in [(33, items[2]), (0, None), (34, items[3]), (3, None)]
            .into_iter()
            .enumerate()
        {
            assert!(a.click(w, slot, seq as i16 + 1, item, false).await?.0);
        }
        b.expect_change(STAND, 117, 1).await?;
        for (slot, target, seq, item) in [(0, 39, 5, items[2]), (3, 38, 6, items[3])] {
            let (ok, s, cursor) = a.click_mode(w, slot, seq, item, false, true).await?;
            assert!(ok && cursor.is_none());
            assert_eq!(s[target], item);
        }
        b.expect_change(STAND, 117, 0).await?;
        b.socket.write_all(&[0x65, wb]).await?;
        let (_, s) = b.open_container(STAND, 5, 4).await?;
        assert_eq!(s[..4], [None; 4]);
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Brewer").await?;
        let (_, s) = a.open_container(STAND, 5, 4).await?;
        assert_eq!(s[..4], [None; 4]);
        assert_eq!(
            s[31..40],
            [
                items[0], items[1], None, None, items[4], items[5], items[6], items[3], items[2]
            ]
        );
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn two_brewers_watch_native_one_and_two_tick_batches_after_loading() -> Result<()> {
    timeout(Duration::from_secs(42), async {
        for ticks in [1, 2] {
            let dir = tempfile::tempdir()?;
            World::fixture_brewing(dir.path(), environment::p(9, 4, 7), ticks)?;
            let mut cfg: Config = toml::from_str(include_str!("../../server.example.toml"))?;
            cfg.world = dir.path().to_owned();
            cfg.spawn_protection = 0;
            cfg.view_distance = 2;
            cfg.spawn_monsters = false;
            cfg.spawn_animals = false;
            assert!(!cfg.restart_brewing_on_load);
            cfg.restart_brewing_on_load = true;
            let game = Running::listen(cfg).await?;
            let mut a = Peer::join(game.addr, "Brewer").await?;
            let mut b = Peer::join(game.addr, "Helper").await?;
            let (wa, mut sa) = a.open_container(STAND, 5, 4).await?;
            let (wb, mut sb) = b.open_container(STAND, 5, 4).await?;
            if ticks == 1 {
                // A peer can open the window either side of the first
                // station update. A final tick must finish in that batch.
                for (peer, w, slots) in [(&mut a, wa, &mut sa), (&mut b, wb, &mut sb)] {
                    if slots[3] == Some((372, 2, 0)) {
                        *slots = timeout(Duration::from_secs(3), products(peer, w, 16)).await??;
                    }
                }
            } else {
                assert_eq!(sa[..4], sb[..4]);
                assert_eq!(sa[3], Some((372, 2, 0)));
                assert_eq!(sa[..3], [Some((373, 1, 0)); 3]);
                for (peer, w) in [(&mut a, wa), (&mut b, wb)] {
                    let first = tick_property(peer, w, 400).await?;
                    assert!(first > 300, "reloaded batch showed {first}");
                }
                (sa, sb) = tokio::try_join!(products(&mut a, wa, 16), products(&mut b, wb, 16))?;
            }
            for slots in [&sa, &sb] {
                assert_eq!(slots[..3], [Some((373, 1, 16)); 3]);
                assert_eq!(slots[3], Some((372, 1, 0)));
            }
            game.stop().await?;
            let game = Running::start(dir.path()).await?;
            let mut c = Peer::join(game.addr, "Visitor").await?;
            let (_, after) = c.open_container(STAND, 5, 4).await?;
            assert_eq!(after[..4], sa[..4]);
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}
