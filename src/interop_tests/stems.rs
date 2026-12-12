//! Survival gardeners grow fruit over the x=16 chunk seam.
use super::{
    environment::{held, p, supplies},
    *,
};
use crate::{config::Mode, world::World};

#[tokio::test]
async fn two_gardeners_grow_harvest_and_regrow_fruit_across_a_chunk_seam() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        let rows = [(8, 104, 86, 12546), (11, 105, 103, 12660)];
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            for (z, _, _, _) in rows {
                w.fixture_blocks(&[
                    (p(15, 3, z), 60, 7),
                    (p(15, 3, z - 1), 9, 0),
                    (p(14, 3, z), 1, 0),
                    (p(15, 3, z + 1), 1, 0),
                    (
                        p(16, 3, z),
                        if z == 8 { 60 } else { 2 },
                        if z == 8 { 7 } else { 0 },
                    ),
                ])?;
            }
            supplies(
                &w,
                "farmer",
                [13.5, 4., 9.5],
                &[(361, 1, 0), (362, 1, 0), (279, 1, 0)],
            )?;
            supplies(&w, "helper", [17.5, 4., 9.5], &[(351, 3, 15)])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Farmer").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        held(&mut b, 0, 351, 15).await?;
        for (i, (z, stem, _, seed)) in rows.into_iter().enumerate() {
            held(&mut a, i as u8, 361 + i as i16, 0).await?;
            // Wrong side and wrong soil must both leave the only seed intact.
            a.use_face(15, 3, z, 5).await?;
            a.use_face(14, 3, z, 1).await?;
            a.use_face(15, 3, z, 1).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([15, 4, z], stem, 0).await?;
                assert_eq!(peer.at(16, 4, z).id, 0);
            }
            // Each recorded draw selects this row and rolls an eastward growth attempt.
            game.state.upgrade().unwrap().replay_plant_ticks(seed)?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([15, 4, z], stem, 1).await?;
            }
            b.use_face(15, 4, z, 1).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([15, 4, z], stem, 7).await?;
            }
        }
        b.use_face(15, 4, 8, 1).await?;
        b.fence().await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Farmer").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        assert!(a.initial_inventory[36..38].iter().all(Option::is_none));
        assert!(b.initial_inventory[36].is_none());
        held(&mut a, 2, 279, 0).await?;
        for (z, stem, fruit, seed) in rows {
            for peer in [&mut a, &mut b] {
                let plant = peer.at(15, 4, z);
                assert_eq!((plant.id, plant.meta), (stem.into(), 7));
            }
            game.state.upgrade().unwrap().replay_plant_ticks(seed)?;
            for peer in [&mut a, &mut b] {
                if peer.at(16, 4, z).id == 0 {
                    peer.expect_change([16, 4, z], fruit, 0).await?;
                }
            }
            a.dig(16, 4, z).await?;
            tokio::time::sleep(Duration::from_millis(250)).await;
            a.dig_status(16, 4, z, 2).await?;
            if fruit == 103 {
                // The same axe is ineffective on a melon.
                a.expect_change([16, 4, z], 103, 0).await?;
            }
            for peer in [&mut a, &mut b] {
                peer.expect_change([16, 4, z], 0, 0).await?;
            }
            let kind = if fruit == 86 { 86 } else { 360 };
            let first = a.spawned_item((kind, 1, 0)).await?;
            assert_eq!(first, b.spawned_item((kind, 1, 0)).await?);
            let drops = a.observed_drops(kind).await?;
            assert_eq!(drops, b.observed_drops(kind).await?);
            assert!(drops.iter().all(|(_, n, _)| *n == 1));
            if fruit == 86 {
                assert!(drops.is_empty());
            } else {
                assert!((3..=7).contains(&(drops.len() + 1)));
            }
            // The first pumpkin flattened its tilled landing, changing the
            // fertility of the patch. Select the corresponding second roll.
            let regrowth = if z == 8 { 13110 } else { seed };
            game.state.upgrade().unwrap().replay_plant_ticks(regrowth)?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([16, 4, z], fruit, 0).await?;
                if z == 8 {
                    assert_eq!(peer.at(16, 3, z).id, 3);
                }
                assert_eq!(peer.at(15, 4, z).meta, 7);
            }
        }
        game.stop().await?;
        let mut world = World::open(dir.path())?;
        world.load((1, 0))?;
        for (z, _, fruit, _) in rows {
            assert_eq!(world.block(p(16, 4, z)), (fruit.into(), 0));
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn gardeners_craft_both_seeds_and_a_whole_melon_then_recover_it_with_silk_touch() -> Result<()>
{
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[(p(9, 4, 9), 58, 0), (p(10, 4, 10), 103, 0)])?;
            supplies(
                &w,
                "farmer",
                [8.5, 4., 9.5],
                &[(86, 1, 0), (360, 1, 0), (360, 9, 0)],
            )?;
            enchanted_tools::equip(
                &w,
                "helper",
                [11.5, 4., 9.5],
                vec![
                    enchanted_tools::tool(278, &[(33, 1)])?,
                    enchanted_tools::tool(278, &[(35, 3)])?,
                ],
            )?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Farmer").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        let (w, _) = a.open_container([9, 4, 9], 1, 9).await?;
        let mut seq = 0;
        for (slot, item, n, product) in [
            (37, 86, 1, (361, 4, 0)),
            (38, 360, 1, (362, 1, 0)),
            (39, 360, 9, (103, 1, 0)),
        ] {
            seq += 1;
            assert!(a.click(w, slot, seq, Some((item, n, 0)), false).await?.0);
            for cell in 1..=n {
                seq += 1;
                assert!(a.click(w, cell.into(), seq, None, true).await?.0);
            }
            seq += 1;
            assert_eq!(
                a.click(w, 0, seq, Some(product), false).await?.2,
                Some(product)
            );
            seq += 1;
            assert!(a.click(w, slot, seq, None, false).await?.0);
        }
        a.socket.write_all(&[0x65, w]).await?;
        held(&mut a, 2, 103, 0).await?;
        a.use_face(10, 3, 8, 1).await?;
        b.expect_change([10, 4, 8], 103, 0).await?;
        enchanted_tools::mine(&mut b, [10, 4, 8]).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([10, 4, 8], 0, 0).await?;
            peer.spawned_item((103, 1, 0)).await?;
            assert!(!peer.saw_drop(360));
        }
        held(&mut b, 1, 278, 0).await?;
        enchanted_tools::mine(&mut b, [10, 4, 10]).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([10, 4, 10], 0, 0).await?;
            peer.spawned_item((360, 1, 0)).await?;
        }
        let slices = a.observed_drops(360).await?;
        assert_eq!(slices, b.observed_drops(360).await?);
        assert!((3..=9).contains(&(slices.len() + 1)));
        assert!(slices.iter().all(|(_, n, _)| *n == 1));
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let late = Peer::join(game.addr, "Farmer").await?;
        assert_eq!(
            late.initial_inventory[36..39],
            [Some((361, 4, 0)), Some((362, 1, 0)), None]
        );
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn gardeners_collect_seeds_and_dig_away_the_last_stems_support() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            let mut blocks = Vec::new();
            for z in [7, 10] {
                for x in 6..=12 {
                    blocks.extend([
                        (p(x, 3, z), 60, 0),
                        (p(x, 4, z), if z == 7 { 104 } else { 105 }, 7),
                    ]);
                }
            }
            w.fixture_blocks(&blocks)?;
            supplies(&w, "farmer", [9.5, 4., 8.5], &[])?;
            // Keep the selected tool stable when loose seeds enter the inventory.
            supplies(&w, "helper", [10.5, 4., 8.5], &[(277, 1, 0)])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Farmer").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        for (z, kind) in [(7, 361), (10, 362)] {
            for x in 6..12 {
                a.dig(x, 4, z).await?;
                for peer in [&mut a, &mut b] {
                    peer.expect_change([x, 4, z], 0, 0).await?;
                }
            }
            enchanted_tools::mine(&mut b, [12, 3, z]).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([12, 3, z], 0, 0).await?;
                peer.expect_change([12, 4, z], 0, 0).await?;
                peer.spawned_item((3, 1, 0)).await?;
            }
            let seeds = a.observed_drops(kind).await?;
            assert_eq!(seeds, b.observed_drops(kind).await?);
            assert!(seeds.len() <= 21);
            assert!(seeds.iter().all(|(_, count, _)| *count == 1));
            for x in 6..=12 {
                assert!(seeds.iter().filter(|(_, _, pos)| pos[0] / 32 == x).count() <= 3);
            }
        }
        game.stop().await?;
        let mut world = World::open(dir.path())?;
        world.load((0, 0))?;
        for z in [7, 10] {
            assert_eq!(world.block(p(12, 4, z)), (0, 0));
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn harvest_lanterns_face_the_builder_and_light_the_far_bank_after_restart() -> Result<()> {
    timeout(Duration::from_secs(25), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[
                (p(14, 4, 11), 20, 0),
                (p(16, 4, 11), 44, 0),
                (p(13, 5, 9), 1, 0),
            ])?;
            supplies(&w, "tender", [14.5, 4., 9.5], &[(86, 4, 0), (91, 4, 0)])?;
            supplies(&w, "helper", [16.5, 4., 9.5], &[(279, 1, 0)])?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Tender").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        held(&mut a, 0, 86, 0).await?;
        for x in [14, 16] {
            a.use_face(x, 4, 11, 1).await?;
        }
        held(&mut a, 1, 91, 0).await?;
        a.use_face(13, 5, 9, 5).await?;
        for i in 0..4u8 {
            redstone::face(&mut a, f32::from(i) * 90.).await?;
            for (x, slot, id) in [(13, 0, 86), (15, 1, 91)] {
                held(&mut a, slot, id, 0).await?;
                let z = 5 + i32::from(i);
                a.use_face(x, 3, z, 1).await?;
                for peer in [&mut a, &mut b] {
                    peer.expect_change([x, 4, z], id as u8, i ^ 2).await?;
                }
            }
        }
        b.dig(15, 3, 8).await?;
        tokio::time::sleep(Duration::from_millis(1000)).await;
        b.dig_status(15, 3, 8, 2).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([15, 3, 8], 0, 0).await?;
        }
        game.stop().await?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Tender").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        assert_eq!(&a.initial_inventory[36..38], &[None, None]);
        for peer in [&a, &b] {
            for (x, z) in [(14, 11), (16, 11), (14, 9)] {
                assert_eq!(peer.at(x, 5, z).id, 0);
            }
            for i in 0..4u8 {
                let z = 5 + i32::from(i);
                for (x, id) in [(13, 86), (15, 91)] {
                    let v = peer.at(x, 4, z);
                    assert_eq!((v.id, v.meta), (id, i ^ 2));
                }
                assert_eq!(peer.at(16, 4, z).light, 14);
            }
        }
        for (x, id) in [(13, 86), (15, 91)] {
            b.dig(x, 4, 6).await?;
            tokio::time::sleep(Duration::from_millis(350)).await;
            b.dig_status(x, 4, 6, 2).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([x, 4, 6], 0, 0).await?;
            }
            assert_eq!(
                a.spawned_item((id, 1, 0)).await?,
                b.spawned_item((id, 1, 0)).await?
            );
        }
        game.stop().await
    })
    .await?
}
