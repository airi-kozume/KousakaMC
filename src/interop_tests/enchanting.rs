//! Independent players craft a table, compare private offers, and exchange native enchanted equipment.
use super::*;
use crate::{
    config::Mode,
    inventory::{Item, PlayerState},
    play::Pose,
    world::{Experience, World},
};
use fastnbt::Value;
use std::{collections::HashMap, io::Read};
const TABLE: [i32; 3] = [9, 4, 7];
const CHEST: [i32; 3] = [11, 4, 8];

fn setup(w: &World, name: &str, x: f64, level: i32, supplies: &[(i16, i8)]) -> Result<()> {
    let mut player = PlayerState::empty();
    for (i, &(id, n)) in supplies.iter().enumerate() {
        player.slots[36 + i] = Some(Item::new(id, n, 0));
    }
    if level > 0 {
        player.life.xp = Experience {
            progress: 0.5,
            level,
            total: 6708,
        };
    }
    w.save_player(
        name,
        &Pose {
            pos: [x, 4., 9.5],
            look: [180., 32.],
        },
        &player,
    )
}
pub(super) fn decoded(peer: &Peer, w: u8, slot: i16) -> Result<Vec<(i16, i16)>> {
    let bytes = peer
        .slot_tags
        .get(&(w, slot))
        .ok_or_else(|| anyhow::anyhow!("missing item tag for window {w} slot {slot}"))?;
    let mut raw = Vec::new();
    flate2::read::GzDecoder::new(bytes.as_slice()).read_to_end(&mut raw)?;
    let tags: HashMap<String, Value> = fastnbt::from_bytes(&raw)?;
    let Value::List(list) = &tags["ench"] else {
        anyhow::bail!("expected native enchantment list")
    };
    let mut result = Vec::new();
    for t in list {
        let Value::Compound(t) = t else {
            anyhow::bail!("expected enchantment compound")
        };
        let (Value::Short(id), Value::Short(lvl)) = (&t["id"], &t["lvl"]) else {
            anyhow::bail!("expected short ID and level")
        };
        result.push((*id, *lvl));
    }
    ensure!(!result.is_empty(), "empty enchanted item");
    Ok(result)
}
fn costs(peer: &Peer, w: u8) -> [i16; 3] {
    [0, 1, 2].map(|i| peer.properties[&(w, i)])
}
async fn put(peer: &mut Peer, w: u8, seq: i16, slot: i16, id: i16) -> Result<()> {
    assert!(peer.click(w, slot, seq, Some((id, 1, 0)), false).await?.0);
    assert!(peer.click(w, 0, seq + 1, None, false).await?.0);
    Ok(())
}
async fn choose(peer: &mut Peer, w: u8, choice: u8) -> Result<Vec<Stack>> {
    peer.socket.write_all(&[0x6c, w, choice]).await?;
    peer.packet(0x68).await?;
    let items = peer.contents(w).await?;
    peer.fence().await?;
    Ok(items)
}
#[tokio::test]
async fn players_craft_a_table_enchant_a_sword_and_exchange_it_after_a_restart() -> Result<()> {
    timeout(Duration::from_secs(35), async {
        let dir = tempfile::tempdir()?;
        {
            let mut world = World::open_mode(dir.path(), Some(Mode::Survival))?;
            world.fixture_blocks(&[
                (environment::p(8, 4, 9), 58, 0),
                (environment::p(11, 4, 8), 54, 2),
            ])?;
            setup(
                &world,
                "enchanter",
                9.5,
                60,
                &[(340, 1), (264, 2), (49, 4), (276, 1)],
            )?;
            setup(&world, "reader", 10.5, 0, &[(261, 1)])?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Enchanter").await?;
        let mut b = Peer::join(game.addr, "Reader").await?;
        let (bench, _) = a.open_container([8, 4, 9], 1, 9).await?;
        let mut seq = 0;
        for (source, id, cells) in [
            (37, 340, &[2][..]),
            (38, 264, &[4, 6][..]),
            (39, 49, &[5, 7, 8, 9][..]),
        ] {
            seq += 1;
            assert!(
                a.click(bench, source, seq, Some((id, cells.len() as i8, 0)), false)
                    .await?
                    .0
            );
            for &cell in cells {
                seq += 1;
                assert!(a.click(bench, cell, seq, None, true).await?.0);
            }
        }
        assert_eq!(
            a.click(bench, 0, seq + 1, Some((116, 1, 0)), false)
                .await?
                .2,
            Some((116, 1, 0))
        );
        assert!(a.click(bench, 37, seq + 2, None, false).await?.0);
        a.socket.write_all(&[101, bench]).await?;
        a.use_face(9, 3, 7, 1).await?;
        for p in [&mut a, &mut b] {
            p.expect_change(TABLE, 116, 0).await?;
        }
        let (w, s) = a.open_container(TABLE, 4, 9).await?;
        assert_eq!(s.len(), 37);
        let (v, s) = b.open_container(TABLE, 4, 9).await?;
        assert_eq!(s[0], None);
        put(&mut a, w, 1, 31, 276).await?;
        let offers = costs(&a, w);
        for (i, limit) in [3, 4, 5].into_iter().enumerate() {
            assert!((1..=limit).contains(&offers[i]));
        }
        b.fence().await?;
        assert_eq!(costs(&b, v), [0; 3]);
        put(&mut b, v, 1, 28, 261).await?;
        let poor = costs(&b, v);
        b.socket.write_all(&[108, v, 1]).await?;
        b.fence().await?;
        assert_eq!(costs(&b, v), poor);
        assert!(!b.slot_tags.contains_key(&(v, 0)));
        a.socket
            .write_all(&[108, w, 3, 108, w.wrapping_add(10), 2])
            .await?;
        a.fence().await?;
        assert_eq!(costs(&a, w), offers);
        assert_eq!(choose(&mut a, w, 2).await?[0], Some((276, 1, 0)));
        let result = decoded(&a, w, 0)?;
        assert!(
            result
                .iter()
                .all(|&(id, lvl)| (16..=21).contains(&id) && lvl > 0)
        );
        assert_eq!(a.experience, Some((0.5, 60 - offers[2], 6708)));
        assert_eq!(costs(&a, w), [0; 3]);
        assert!(a.click(w, 0, 3, Some((276, 1, 0)), false).await?.0);
        assert!(a.click(w, 28, 4, None, false).await?.0);
        a.socket.write_all(&[101, w]).await?;
        let (chest, _) = a.open_container(CHEST, 0, 27).await?;
        assert!(a.click(chest, 54, 1, Some((276, 1, 0)), false).await?.0);
        assert!(a.click(chest, 0, 2, None, false).await?.0);
        assert_eq!(decoded(&a, chest, 0)?, result);
        b.socket.write_all(&[101, v]).await?;
        b.drop_of_kind(261).await?;
        let (other, s) = b.open_container(CHEST, 0, 27).await?;
        assert_eq!(s[0], Some((276, 1, 0)));
        assert_eq!(decoded(&b, other, 0)?, result);
        game.stop().await?;
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_ENCHANT_FIXTURE") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Enchanter").await?;
        let mut b = Peer::join(game.addr, "Reader").await?;
        let (w, _) = a.open_container(CHEST, 0, 27).await?;
        let (v, _) = b.open_container(CHEST, 0, 27).await?;
        assert_eq!(decoded(&b, v, 0)?, result);
        assert!(b.click(v, 0, 1, Some((276, 1, 0)), false).await?.0);
        assert!(b.click(v, 55, 2, None, false).await?.0);
        loop {
            a.packet(104).await?;
            if a.contents(w).await?[0].is_none() {
                break;
            }
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let b = Peer::join(game.addr, "Reader").await?;
        assert_eq!(decoded(&b, 0, 37)?, result);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn librarians_block_the_shelves_and_a_creative_player_enchants_at_level_zero() -> Result<()> {
    timeout(Duration::from_secs(30), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Creative))?;
            let mut blocks = vec![(environment::p(9, 4, 7), 116, 0)];
            // One open aisle at the south edge, in both courses.
            for dx in -2i32..=2 {
                for dz in -2i32..=2 {
                    if dx.abs().max(dz.abs()) == 2 && (dx, dz) != (0, 2) {
                        for y in [4, 5] {
                            blocks.push((environment::p(9 + dx, y, 7 + dz), 47, 0));
                        }
                    }
                }
            }
            w.fixture_blocks(&blocks)?;
            setup(&w, "librarian", 9.5, 0, &[(278, 1), (340, 1)])?;
            setup(&w, "builder", 10.5, 0, &[])?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Creative)).await?;
        let mut a = Peer::join(game.addr, "Librarian").await?;
        let mut b = Peer::join(game.addr, "Builder").await?;
        let (w, _) = a.open_container(TABLE, 4, 9).await?;
        put(&mut a, w, 1, 29, 340).await?;
        assert_eq!(costs(&a, w), [0; 3]);
        assert!(a.click(w, 0, 3, Some((340, 1, 0)), false).await?.0);
        assert!(a.click(w, 29, 4, None, false).await?.0);
        put(&mut a, w, 5, 28, 278).await?;
        let offers = costs(&a, w);
        assert!(
            (9..=26).contains(&offers[0])
                && (11..=34).contains(&offers[1])
                && (16..=50).contains(&offers[2])
        );
        assert!(a.click(w, 0, 7, Some((278, 1, 0)), false).await?.0);
        assert!(a.click(w, 28, 8, None, false).await?.0);
        b.travel([9.5, 7., 8.5], false).await?;
        b.select(1, 0).await?;
        for dx in -1..=1 {
            for dz in -1..=1 {
                if dx != 0 || dz != 0 {
                    b.use_face(9 + dx, 3, 7 + dz, 1).await?;
                    a.expect_change([9 + dx, 4, 7 + dz], 1, 0).await?;
                }
            }
        }
        put(&mut a, w, 9, 28, 278).await?;
        let offers = costs(&a, w);
        assert!(
            (1..=3).contains(&offers[0])
                && (1..=4).contains(&offers[1])
                && (1..=5).contains(&offers[2])
        );
        choose(&mut a, w, 2).await?;
        assert_eq!(a.experience, Some((0., 0, 0)));
        let effects = decoded(&a, w, 0)?;
        assert!(effects.iter().all(|&(id, _)| (32..=35).contains(&id)));
        // Disconnect while the enchanted item is still in the private table.
        a.socket.write_all(&[255, 0, 0]).await?;
        let id = b.drop_of_kind(278).await?.0;
        b.travel([13.5, 4., 11.5], true).await?;
        tokio::time::sleep(Duration::from_millis(2300)).await;
        b.fence().await?;
        let pos = b.movement[&id];
        b.travel(
            [
                f64::from(pos[0]) / 32.,
                f64::from(pos[1]) / 32.,
                f64::from(pos[2]) / 32.,
            ],
            false,
        )
        .await?;
        b.collected(id, b.entity).await?;
        b.packet(104).await?;
        let items = b.contents(0).await?;
        let pick = items.iter().position(|s| *s == Some((278, 1, 0))).unwrap();
        assert_eq!(decoded(&b, 0, pick as i16)?, effects);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_papermaker_builds_a_bookshelf_and_both_players_see_three_books_on_break() -> Result<()> {
    timeout(Duration::from_secs(24), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[(environment::p(8, 4, 9), 58, 0)])?;
            setup(&w, "binder", 9.5, 0, &[(338, 9), (5, 6)])?;
            setup(&w, "carpenter", 10.5, 0, &[(279, 1)])?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Binder").await?;
        let mut b = Peer::join(game.addr, "Carpenter").await?;
        let (w, _) = a.open_container([8, 4, 9], 1, 9).await?;
        let mut seq = 0;
        for (input, layout, output, n) in [(338, [4, 5, 6], 339, 3), (339, [2, 5, 8], 340, 1)] {
            seq += 1;
            assert!(a.click(w, 37, seq, Some((input, 9, 0)), false).await?.0);
            for cell in layout {
                for previous in 0..3 {
                    seq += 1;
                    let expected = (previous > 0).then_some((input, previous, 0));
                    assert!(a.click(w, cell, seq, expected, true).await?.0);
                }
            }
            for i in 1..=3 {
                seq += 1;
                assert_eq!(
                    a.click(w, 0, seq, Some((output, n, 0)), false).await?.2,
                    Some((output, i * n, 0))
                );
            }
            seq += 1;
            assert!(a.click(w, 37, seq, None, false).await?.0);
        }
        for (slot, id, cells) in [(37, 340, &[4, 5, 6][..]), (38, 5, &[1, 2, 3, 7, 8, 9][..])] {
            seq += 1;
            assert!(
                a.click(w, slot, seq, Some((id, cells.len() as i8, 0)), false)
                    .await?
                    .0
            );
            for &cell in cells {
                seq += 1;
                assert!(a.click(w, cell, seq, None, true).await?.0);
            }
        }
        assert_eq!(
            a.click(w, 0, seq + 1, Some((47, 1, 0)), false).await?.2,
            Some((47, 1, 0))
        );
        assert!(a.click(w, 37, seq + 2, None, false).await?.0);
        a.socket.write_all(&[101, w]).await?;
        a.use_face(9, 3, 7, 1).await?;
        for p in [&mut a, &mut b] {
            p.expect_change(TABLE, 47, 0).await?;
        }
        b.dig(9, 4, 7).await?;
        tokio::time::sleep(Duration::from_millis(460)).await;
        b.dig_status(9, 4, 7, 2).await?;
        let mut ids = Vec::new();
        for p in [&mut a, &mut b] {
            p.expect_change(TABLE, 0, 0).await?;
            let mut seen = Vec::new();
            for _ in 0..3 {
                seen.push(p.spawned_item((340, 1, 0)).await?.0);
            }
            seen.sort();
            seen.dedup();
            assert_eq!(seen.len(), 3);
            if ids.is_empty() {
                ids = seen;
            } else {
                assert_eq!(ids, seen);
            }
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn miners_recover_obsidian_and_break_an_occupied_table_without_losing_the_cursor()
-> Result<()> {
    timeout(Duration::from_secs(29), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[
                (environment::p(9, 4, 7), 116, 0),
                (environment::p(11, 4, 8), 49, 0),
            ])?;
            setup(&w, "miner", 10.5, 0, &[(278, 1)])?;
            setup(&w, "visitor", 9.5, 0, &[(1, 12)])?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Miner").await?;
        let mut b = Peer::join(game.addr, "Visitor").await?;
        let (w, _) = b.open_container(TABLE, 4, 9).await?;
        assert!(b.click(w, 28, 1, Some((1, 12, 0)), false).await?.0);
        let (_, slots, cursor) = b.click(w, 0, 2, None, false).await?;
        assert_eq!((slots[0], cursor), (Some((1, 1, 0)), Some((1, 11, 0))));
        a.dig(9, 4, 7).await?;
        tokio::time::sleep(Duration::from_millis(1100)).await;
        a.dig_status(9, 4, 7, 2).await?;
        let mut first = vec![];
        for p in [&mut a, &mut b] {
            p.expect_change(TABLE, 0, 0).await?;
            let mut ids = vec![];
            for stack in [(116, 1, 0), (1, 11, 0), (1, 1, 0)] {
                ids.push(p.spawned_item(stack).await?.0);
            }
            if first.is_empty() {
                first = ids;
            } else {
                assert_eq!(ids, first);
            }
        }
        a.dig(11, 4, 8).await?;
        tokio::time::sleep(Duration::from_millis(9600)).await;
        a.dig_status(11, 4, 8, 2).await?;
        for p in [&mut a, &mut b] {
            p.expect_change(CHEST, 0, 0).await?;
        }
        assert_eq!(
            a.spawned_item((49, 1, 0)).await?.0,
            b.spawned_item((49, 1, 0)).await?.0
        );
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut b = Peer::join(game.addr, "Visitor").await?;
        assert_eq!(b.at(9, 4, 7).id, 0);
        assert_eq!(b.at(11, 4, 8).id, 0);
        assert_eq!(b.click(0, 37, 1, None, false).await?.2, None);
        game.stop().await
    })
    .await?
}
