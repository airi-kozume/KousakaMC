//! Equipped items are staged in native fixtures. All mining and pickups go over TCP.
use super::*;
use crate::{
    config::Mode,
    inventory::{Item, PlayerState},
    play::Pose,
    world::World,
};
use fastnbt::Value;
use std::collections::HashMap;

pub(super) fn tool(id: i16, effects: &[(i16, i16)]) -> Result<Item> {
    let mut native = Item::new(id, 1, 0).native_stack()?;
    if !effects.is_empty() {
        let entries = effects
            .iter()
            .map(|&(id, level)| {
                Value::Compound(HashMap::from([
                    ("id".into(), Value::Short(id)),
                    ("lvl".into(), Value::Short(level)),
                ]))
            })
            .collect();
        native.insert(
            "tag".into(),
            Value::Compound(HashMap::from([("ench".into(), Value::List(entries))])),
        );
    }
    Item::from_stack(&native)
}
pub(super) fn equip(w: &World, name: &str, pos: [f64; 3], items: Vec<Item>) -> Result<()> {
    let mut inv = PlayerState::empty();
    for (index, item) in items.into_iter().enumerate() {
        inv.slots[36 + index] = Some(item);
    }
    w.save_player(name, &Pose { pos, look: [0.; 2] }, &inv)
}
pub(super) async fn mine(peer: &mut Peer, p: [i32; 3]) -> Result<()> {
    peer.dig(p[0], p[1] as u8, p[2]).await?;
    peer.dig_status(p[0], p[1] as u8, p[2], 2).await
}
#[tokio::test]
async fn two_miners_compare_efficiency_on_obsidian_and_dirt_and_change_tools_mid_swing()
-> Result<()> {
    timeout(Duration::from_secs(30), async {
        let dir = tempfile::tempdir()?;
        let fast = [9, 4, 7];
        let slow = [11, 4, 7];
        let dirt = [9, 4, 8];
        let stone = [11, 4, 8];
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[
                (environment::p(9, 4, 7), 49, 0),
                (environment::p(11, 4, 7), 49, 0),
                (environment::p(9, 4, 8), 3, 0),
                (environment::p(11, 4, 8), 1, 0),
            ])?;
            equip(
                &w,
                "quarrier",
                [9.5, 4., 10.5],
                vec![tool(278, &[(32, 4)])?],
            )?;
            equip(&w, "apprentice", [11.5, 4., 10.5], vec![tool(278, &[])?])?;
            if let Some(dest) = std::env::var_os("KOUSAKA_QA_ENCHANTED_MINE") {
                export_region_fixture(dir.path(), Path::new(&dest))?;
            }
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Quarrier").await?;
        let mut b = Peer::join(game.addr, "Apprentice").await?;
        let start = std::time::Instant::now();
        mine(&mut b, slow).await?;
        mine(&mut a, fast).await?;
        for p in [&mut a, &mut b] {
            p.expect_change(fast, 0, 0).await?;
        }
        let elapsed = start.elapsed();
        assert!(
            elapsed >= Duration::from_millis(2450) && elapsed < Duration::from_secs(8),
            "Efficiency IV obsidian {elapsed:?}"
        );
        // The same enchantment worked on dirt with a diamond pick in 1.2.5.
        mine(&mut a, dirt).await?;
        for p in [&mut a, &mut b] {
            p.expect_change(dirt, 0, 0).await?;
        }
        for p in [&mut a, &mut b] {
            p.expect_change(slow, 0, 0).await?;
        }
        assert!(start.elapsed() >= elapsed + Duration::from_secs(3));
        mine(&mut b, stone).await?;
        b.socket.write_all(&[16, 0, 1]).await?;
        b.fence().await?;
        tokio::time::sleep(Duration::from_millis(650)).await;
        a.fence().await?;
        assert!(a.observed_drops(4).await?.is_empty());
        b.socket.write_all(&[16, 0, 0]).await?;
        mine(&mut b, stone).await?;
        b.dig_status(stone[0], 4, stone[2], 1).await?;
        for p in [&mut a, &mut b] {
            p.expect_change(stone, 0, 0).await?;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        for (name, wear) in [("Quarrier", 2), ("Apprentice", 2)] {
            let p = Peer::join(game.addr, name).await?;
            assert_eq!(p.hotbar_damage, wear);
            assert_eq!(p.at(9, 4, 7).id, 0);
        }
        game.stop().await
    })
    .await?
}
#[tokio::test]
async fn silk_touch_collectors_keep_ores_glass_bookshelves_and_leaf_metadata_through_restart()
-> Result<()> {
    timeout(Duration::from_secs(31), async {
        let dir = tempfile::tempdir()?;
        let samples = [
            (1, 0, 1, 0),
            (20, 0, 20, 0),
            (47, 0, 47, 0),
            (56, 0, 56, 0),
            (16, 0, 16, 0),
            (21, 0, 21, 0),
            (73, 0, 73, 0),
            (2, 0, 2, 0),
            (110, 0, 110, 0),
            (18, 6, 18, 6),
            (89, 0, 89, 0),
            (82, 0, 82, 0),
            (60, 7, 3, 0),
        ];
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            let mut blocks: Vec<_> = samples
                .iter()
                .enumerate()
                .map(|(i, &(id, m, _, _))| (environment::p(i as i32 + 8, 4, 7), id, m))
                .collect();
            blocks.extend([
                (environment::p(21, 4, 7), 102, 0),
                (environment::p(22, 4, 7), 79, 0),
                // Keep the farmland hydrated without flooding the mining row.
                (environment::p(20, 4, 4), 9, 0),
                (environment::p(19, 4, 4), 1, 0),
                (environment::p(21, 4, 4), 1, 0),
                (environment::p(20, 4, 3), 1, 0),
                (environment::p(20, 4, 5), 1, 0),
            ]);
            w.fixture_blocks(&blocks)?;
            equip(
                &w,
                "geologist",
                [8.5, 4., 10.5],
                vec![tool(278, &[(33, 1)])?],
            )?;
            equip(&w, "curator", [8.5, 4., 9.5], vec![])?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Geologist").await?;
        let mut b = Peer::join(game.addr, "Curator").await?;
        // Draw (20,4,7) before the Silk Touch pass. Both players must be
        // mining farmland, even when the random tick lands during this run.
        game.state.upgrade().unwrap().replay_plant_ticks(1988)?;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            let soil = peer.at(20, 4, 7);
            assert_eq!((soil.id, soil.meta), (60, 7));
        }
        for (i, &(_, _, item, meta)) in samples.iter().enumerate() {
            let x = i as i32 + 8;
            a.travel([x as f64 + 0.5, 4., 10.5], false).await?;
            b.travel([x as f64 + 0.5, 4., 9.5], false).await?;
            mine(&mut a, [x, 4, 7]).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([x, 4, 7], 0, 0).await?;
            }
            let stack = (item, 1, meta);
            let entity = a.spawned_item(stack).await?.0;
            assert_eq!(b.spawned_item(stack).await?.0, entity);
            b.travel([x as f64 + 0.5, 4., 7.5], false).await?;
            let receiver = b.entity;
            for peer in [&mut a, &mut b] {
                peer.collected(entity, receiver).await?;
            }
        }
        mine(&mut a, [21, 4, 7]).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([21, 4, 7], 0, 0).await?;
        }
        mine(&mut a, [22, 4, 7]).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([22, 4, 7], 8, 0).await?;
        }
        assert!(b.observed_drops(102).await?.is_empty() && b.observed_drops(79).await?.is_empty());
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut b = Peer::join(game.addr, "Curator").await?;
        let (_, items, _) = b.click(0, 9, 1, None, false).await?;
        for &(_, _, item, meta) in &samples {
            assert!(
                items.contains(&Some((item, 1, meta))),
                "missing {item}:{meta}"
            );
        }
        game.stop().await
    })
    .await?
}

async fn units_at(peer: &mut Peer, kind: i16, x: i32, z: i32) -> Result<Vec<i32>> {
    // The first spawn establishes that the nearby-entity snapshot arrived.
    let (first, pos) = peer
        .spawned_item((kind, 1, if kind == 351 { 4 } else { 0 }))
        .await?;
    assert_eq!((pos[0].div_euclid(32), pos[2].div_euclid(32)), (x, z));
    let mut ids = vec![first];
    let extra = peer.observed_drops(kind).await?;
    for (id, count, p) in extra {
        if p[0].div_euclid(32) == x && p[2].div_euclid(32) == z {
            assert_eq!(count, 1);
            ids.push(id);
        }
    }
    // Remove further units now so the next block starts with a fresh observation.
    for _ in 1..ids.len() {
        peer.spawned_item((kind, 1, if kind == 351 { 4 } else { 0 }))
            .await?;
    }
    ids.sort();
    Ok(ids)
}

#[tokio::test]
async fn fortune_miners_count_shared_diamond_lapis_redstone_and_gravel_drops() -> Result<()> {
    timeout(Duration::from_secs(46), async {
        let dir = tempfile::tempdir()?;
        let samples: Vec<_> = [
            (56, 264, 1, 4),
            (16, 263, 1, 4),
            (21, 351, 4, 32),
            (73, 331, 4, 8),
            (15, 15, 1, 1),
            (89, 348, 2, 4),
            (13, 318, 1, 1),
        ]
        .repeat(4);
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(
                &samples
                    .iter()
                    .enumerate()
                    .map(|(i, s)| (environment::p(8 + i as i32, 4, 7), s.0, 0))
                    .collect::<Vec<_>>(),
            )?;
            equip(
                &w,
                "prospector",
                [8.5, 4., 10.5],
                vec![tool(278, &[(35, 3)])?, tool(277, &[(35, 3)])?],
            )?;
            equip(&w, "surveyor", [8.5, 4., 9.5], vec![])?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Prospector").await?;
        let mut b = Peer::join(game.addr, "Surveyor").await?;
        for (i, &(block, drop, lo, hi)) in samples.iter().enumerate() {
            let x = i as i32 + 8;
            a.travel([x as f64 + 0.5, 4., 10.5], false).await?;
            b.travel([x as f64 + 0.5, 4., 9.5], false).await?;
            a.socket.write_all(&[16, 0, u8::from(block == 13)]).await?;
            mine(&mut a, [x, 4, 7]).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([x, 4, 7], 0, 0).await?;
            }
            let units = units_at(&mut a, drop, x, 7).await?;
            assert_eq!(units, units_at(&mut b, drop, x, 7).await?);
            assert!(
                (lo..=hi).contains(&units.len()),
                "block {block} at x={x} dropped {units:?}"
            );
            if block == 13 {
                assert!(a.observed_drops(13).await?.is_empty());
            }
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Prospector").await?;
        let (worn, _, _) = a.click(0, 36, 1, Some((278, 1, 24)), false).await?;
        assert!(worn);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn unbreaking_and_plain_picks_work_side_by_side_then_change_hands_in_a_chest() -> Result<()> {
    timeout(Duration::from_secs(36),async {
        let dir=tempfile::tempdir()?;
        {
            let mut w=World::open_mode(dir.path(),Some(Mode::Survival))?;
            let mut blocks=vec![(environment::p(33,4,9),54,2)];
            for x in 8..32 {for z in [7,11] {blocks.push((environment::p(x,4,z),1,0));}}
            w.fixture_blocks(&blocks)?;
            equip(&w,"master",[8.5,4.,8.5],vec![tool(278,&[(32,4),(34,3)])?])?;
            equip(&w,"student",[8.5,4.,10.5],vec![tool(278,&[(32,4)])?])?;
        }
        let game=Running::configured(dir.path(),&[],Some(Mode::Survival)).await?;
        let mut a=Peer::join(game.addr,"Master").await?;
        let mut b=Peer::join(game.addr,"Student").await?;
        for x in 8..32 {
            a.travel([x as f64+0.5,4.,8.5],false).await?;
            b.travel([x as f64+0.5,4.,10.5],false).await?;
            mine(&mut a,[x,4,7]).await?;
            mine(&mut b,[x,4,11]).await?;
            for peer in [&mut a,&mut b] {
                peer.expect_change([x,4,7],0,0).await?;
                peer.expect_change([x,4,11],0,0).await?;
            }
        }
        let (w,contents)=a.open_container([33,4,9],0,27).await?;
        let master=contents[54].unwrap();
        assert!((0..24).contains(&master.2),"Unbreaking III wear after 24 stone: {master:?}");
        let (v,contents)=b.open_container([33,4,9],0,27).await?;
        assert_eq!(contents[54],Some((278,1,24)));
        // The student can collect cobblestone from the quarry into the first free slot.
        let destination=(55..63).rev().find(|&i| contents[i].is_none()).expect("free hotbar slot") as i16;
        assert!(a.click(w,54,1,Some(master),false).await?.0);
        assert!(a.click(w,0,2,None,false).await?.0);
        loop {b.packet(104).await?;if b.contents(v).await?[0]==Some(master){break;}}
        assert!(b.slot_tags.contains_key(&(v,0)));
        assert!(b.click(v,0,1,Some(master),false).await?.0);
        assert!(b.click(v,destination,2,None,false).await?.0);
        game.stop().await?;
        let game=Running::start(dir.path()).await?;
        let mut b=Peer::join(game.addr,"Student").await?;
        assert!(b.click(0,destination-18,1,Some(master),false).await?.0);
        let tag=b.slot_tags.get(&(255,-1)).unwrap();
        let mut decoder=flate2::read::GzDecoder::new(tag.as_slice());
        let mut bytes=Vec::new();std::io::Read::read_to_end(&mut decoder,&mut bytes)?;
        let raw:HashMap<String,Value>=fastnbt::from_bytes(&bytes)?;
        let Value::List(list)=&raw["ench"] else {unreachable!()};
        assert!(list.iter().any(|r|matches!(r,Value::Compound(row) if row["id"]==Value::Short(34) && row["lvl"]==Value::Short(3))));
        game.stop().await
    }).await?
}
