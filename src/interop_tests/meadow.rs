//! Check flowering, grass cuts, plant supports and dyes via Survival clients.
use super::{
    environment::{held, p, supplies},
    *,
};
use crate::{config::Mode, world::World};

fn plants(peer: &Peer) -> Vec<(i32, i32, u16, u8)> {
    let mut field = vec![];
    for x in 8..=22 {
        for z in 8..=22 {
            let plant = peer.at(x, 4, z);
            if plant.id != 0 {
                assert!(matches!((plant.id, plant.meta), (31, 1) | (37 | 38, 0)));
                assert_eq!(peer.at(x, 3, z).id, 2);
                field.push((x, z, plant.id, plant.meta));
            }
        }
    }
    field
}

#[tokio::test]
async fn gardeners_fertilize_a_field_and_shear_the_new_grass() -> Result<()> {
    timeout(Duration::from_secs(16), async {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        {
            let mut w = World::open_mode(dir, Some(Mode::Survival))?;
            // Isolate dirt controls from neighboring grass spread.
            let mut blocks = vec![];
            for x in 16..=18 {
                for z in 14..=16 {
                    let soil = if (x, z) == (17, 15) { 3 } else { 1 };
                    blocks.push((p(x, 3, z), soil, 0));
                }
            }
            w.fixture_blocks(&blocks)?;
            supplies(&w, "grower", [14.5, 4., 14.5], &[(351, 3, 15)])?;
            supplies(&w, "helper", [16.5, 4., 16.5], &[(359, 1, 0)])?;
        }
        let game = Running::start(dir).await?;
        let mut a = Peer::join(game.addr, "Grower").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        held(&mut a, 0, 351, 15).await?;
        held(&mut b, 0, 359, 0).await?;
        a.use_face(17, 3, 15, 1).await?;
        let mut previous = vec![];
        for _ in 0..3 {
            a.use_face(15, 3, 15, 1).await?;
            a.fence().await?;
            b.fence().await?;
            let field = plants(&a);
            assert_eq!(field, plants(&b));
            assert!(field.iter().any(|&(x, z, _, _)| (x, z) == (15, 15)));
            assert!(previous.iter().all(|entry| field.contains(entry)));
            previous = field;
        }
        let (x, z, _, _) = previous
            .iter()
            .copied()
            .filter(|&(_, _, id, _)| id == 31)
            .min_by_key(|&(x, z, _, _)| (x - 16).pow(2) + (z - 16).pow(2))
            .expect("No grass in three doses");
        b.dig(x, 4, z).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([x, 4, z], 0, 0).await?;
            peer.spawned_item((31, 1, 1)).await?;
        }
        game.stop().await?;
        let game = Running::start(dir).await?;
        let late = Peer::join(game.addr, "Helper").await?;
        let farmer = Peer::join(game.addr, "Grower").await?;
        assert_eq!(farmer.initial_inventory[36], None);
        previous.retain(|&(i, j, _, _)| (i, j) != (x, z));
        assert_eq!(plants(&late), previous);
        assert_eq!(late.initial_inventory[36], Some((359, 1, 1)));
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn keepers_place_flowers_and_ferns_shear_them_and_mix_dyes() -> Result<()> {
    timeout(Duration::from_secs(16), async {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        {
            let mut w = World::open_mode(dir, Some(Mode::Survival))?;
            let mut blocks = vec![(p(5, 4, 9), 58, 0)];
            for x in 5..=7 {
                for z in [6, 10] {
                    blocks.push((p(x, 3, z), 1, 0));
                }
            }
            for z in 7..=9 {
                for (x, id) in [(5, 1), (6, 3), (7, 1), (9, 110), (10, 12), (11, 60)] {
                    blocks.push((p(x, 3, z), id, 0));
                }
            }
            blocks.push((p(12, 3, 8), 9, 0));
            w.fixture_blocks(&blocks)?;
            supplies(
                &w,
                "grower",
                [8.5, 4., 6.5],
                &[(37, 3, 0), (38, 3, 0), (31, 3, 2)],
            )?;
            supplies(
                &w,
                "helper",
                [8.5, 4., 10.5],
                &[(359, 1, 0), (37, 1, 0), (38, 1, 0)],
            )?;
        }
        let game = Running::start(dir).await?;
        let mut a = Peer::join(game.addr, "Grower").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        for (slot, (id, m)) in [(37, 0), (38, 0), (31, 2)].into_iter().enumerate() {
            let z = 7 + slot as i32;
            held(&mut a, slot as u8, id, m).await?;
            for x in 6..=11 {
                a.use_face(x, 3, z, 1).await?;
            }
            for peer in [&mut a, &mut b] {
                peer.expect_change([11, 4, z], id as u8, m as u8).await?;
                peer.fence().await?;
                for x in 6..=11 {
                    let cell = peer.at(x, 4, z);
                    let wanted = if matches!(x, 6 | 8 | 11) {
                        (id as u16, m as u8)
                    } else {
                        (0, 0)
                    };
                    assert_eq!((cell.id, cell.meta), wanted, "{x},{z}");
                }
            }
        }
        held(&mut b, 0, 359, 0).await?;
        for (z, item) in [(9, (31, 1, 2)), (7, (37, 1, 0))] {
            b.dig(8, 4, z).await?;
            a.expect_change([8, 4, z], 0, 0).await?;
            a.spawned_item(item).await?;
        }
        // Dig away the dirt under the second rose, without touching the flower.
        held(&mut a, 3, -1, 0).await?;
        a.dig(6, 3, 8).await?;
        tokio::time::sleep(Duration::from_millis(780)).await;
        a.dig_status(6, 3, 8, 2).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([6, 4, 8], 0, 0).await?;
            peer.spawned_item((38, 1, 0)).await?;
        }
        let (w, _) = b.open_container([5, 4, 9], 1, 9).await?;
        let actions = [
            (38, Some((37, 1, 0))),
            (5, None),
            (0, Some((351, 2, 11))),
            (38, None),
            (39, Some((38, 1, 0))),
            (9, None),
            (0, Some((351, 2, 1))),
            (39, None),
        ];
        for (seq, (slot, expected)) in actions.into_iter().enumerate() {
            assert!(b.click(w, slot, seq as i16 + 1, expected, false).await?.0);
        }
        b.socket.write_all(&[0x65, w]).await?;
        b.fence().await?;
        game.stop().await?;
        let game = Running::start(dir).await?;
        let late = Peer::join(game.addr, "Helper").await?;
        assert_eq!(late.initial_inventory[36], Some((359, 1, 1)));
        assert_eq!(late.initial_inventory[37], Some((351, 2, 11)));
        assert_eq!(late.initial_inventory[38], Some((351, 2, 1)));
        assert_eq!(late.at(8, 4, 8).id, 38);
        assert_eq!(late.at(6, 4, 8).id, 0);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_sandy_plot_yields_dead_bushes_only_to_shears() -> Result<()> {
    timeout(Duration::from_secs(16), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[
                (p(14, 3, 8), 12, 0),
                (p(15, 3, 8), 12, 0),
                (p(16, 3, 8), 12, 0),
                (p(17, 3, 8), 12, 0),
                (p(18, 3, 8), 24, 0),
            ])?;
            supplies(&w, "gardener", [15.5, 4., 5.5], &[(32, 8, 1), (277, 1, 0)])?;
            supplies(&w, "keeper", [17.5, 4., 5.5], &[(359, 1, 0)])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Gardener").await?;
        let mut b = Peer::join(game.addr, "Keeper").await?;
        for x in [13, 18] {
            a.use_face(x, 3, 8, 1).await?;
        }
        for x in 14..=17 {
            a.use_face(x, 3, 8, 1).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([x, 4, 8], 32, 0).await?;
            }
        }
        a.use_face(14, 4, 8, 1).await?;
        held(&mut a, 2, -1, 0).await?;
        a.dig(14, 4, 8).await?;
        held(&mut a, 1, 277, 0).await?;
        enchanted_tools::mine(&mut a, [15, 3, 8]).await?;
        for peer in [&mut a, &mut b] {
            for x in [14, 15] {
                peer.expect_change([x, 4, 8], 0, 0).await?;
            }
            peer.spawned_item((12, 1, 0)).await?;
            assert!(peer.observed_drops(32).await?.is_empty());
        }
        b.dig(16, 4, 8).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([16, 4, 8], 0, 0).await?;
        }
        let bush = a.spawned_item((32, 1, 0)).await?;
        assert_eq!(bush, b.spawned_item((32, 1, 0)).await?);
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let a = Peer::join(game.addr, "Gardener").await?;
        let b = Peer::join(game.addr, "Keeper").await?;
        assert_eq!(a.initial_inventory[36], Some((32, 4, 1)));
        assert_eq!(b.initial_inventory[36], Some((359, 1, 0)));
        for peer in [&a, &b] {
            for x in 13..=18 {
                assert_eq!(peer.at(x, 4, 8).id, if x == 17 { 32 } else { 0 });
            }
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn replacing_grass_ferns_and_bushes_keeps_the_clicked_face() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[
                (p(13, 4, 8), 31, 1),
                (p(14, 4, 8), 31, 2),
                (p(15, 4, 8), 1, 0),
                (p(16, 3, 8), 12, 0),
                (p(16, 4, 8), 32, 0),
                (p(17, 3, 8), 12, 0),
                (p(17, 4, 8), 32, 0),
                (p(18, 4, 8), 31, 1),
                (p(15, 4, 9), 1, 0),
                (p(16, 4, 9), 31, 1),
            ])?;
            supplies(
                &w,
                "gardener",
                [15.5, 4., 5.5],
                &[(44, 2, 0), (1, 2, 0), (50, 1, 0), (331, 1, 0), (323, 1, 0)],
            )?;
            supplies(&w, "keeper", [17.5, 4., 5.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Gardener").await?;
        let mut b = Peer::join(game.addr, "Keeper").await?;
        held(&mut a, 3, 331, 0).await?;
        a.use_face(18, 4, 8, 1).await?;
        a.use_face(15, 4, 8, 5).await?;
        let placements = [
            (0, 44, 13, 8, 0, 13, 44, 8),
            (1, 1, 14, 8, 5, 14, 1, 0),
            (1, 1, 17, 8, 1, 17, 1, 0),
            (2, 50, 16, 8, 5, 16, 50, 1),
            (4, 323, 15, 9, 5, 16, 68, 5),
        ];
        for (slot, item, x, z, side, target, id, meta) in placements {
            held(&mut a, slot, item, 0).await?;
            a.use_face(x, 4, z, side).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([target, 4, z], id, meta).await?;
            }
        }
        for peer in [&mut a, &mut b] {
            assert!(peer.observed_drops(295).await?.is_empty());
            assert!(!peer.saw_drop(32));
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let a = Peer::join(game.addr, "Gardener").await?;
        let b = Peer::join(game.addr, "Keeper").await?;
        assert_eq!(a.initial_inventory[39], Some((331, 1, 0)));
        for peer in [&a, &b] {
            assert_eq!(peer.at(18, 4, 8).id, 31);
            for (_, _, _, z, _, x, id, meta) in placements {
                let block = peer.at(x, 4, z);
                assert_eq!((block.id, block.meta), (u16::from(id), meta));
            }
        }
        game.stop().await
    })
    .await?
}
