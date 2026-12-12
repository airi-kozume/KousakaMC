//! Independent builders measure piston travel and revisit native moving blocks.
use super::*;
use redstone::{craft, face, place};
mod surfaces;
mod vehicles;

#[tokio::test]
async fn builders_craft_both_pistons_and_run_a_wool_press_across_a_chunk_seam() -> Result<()> {
    timeout(Duration::from_secs(26), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Mechanic").await?;
        let mut b = Peer::join(game.addr, "Surveyor").await?;
        a.travel([14.5, 4., 8.5], false).await?;
        b.travel([14.5, 4., 9.5], false).await?;
        place(&mut a, 58, [15, 3, 6], 1).await?;
        b.expect_change([15, 4, 6], 58, 0).await?;
        for (z, id) in [(8, 33), (11, 29)] {
            let base = [15, 4, z];
            if id == 33 {
                craft(
                    &mut a,
                    &[
                        (5, &[1, 2, 3]),
                        (4, &[4, 6, 7, 9]),
                        (265, &[5]),
                        (331, &[8]),
                    ],
                    33,
                )
                .await?;
            } else {
                craft(&mut a, &[(341, &[1]), (33, &[4])], 29).await?;
            }
            // Stand off the axis; heading west points the mechanism to the east.
            a.travel([14.5, 4., f64::from(z) - 2.5], false).await?;
            face(&mut a, 90.).await?;
            a.use_face(15, 3, z, 1).await?;
            a.select(35, 11).await?;
            a.use_face(16, 3, z, 1).await?;
            place(&mut a, 69, [15, 3, z + 1], 1).await?;
            for p in [&mut a, &mut b] {
                p.expect_change(base, id, 5).await?;
                p.expect_change([16, 4, z], 35, 11).await?;
                p.change_at([15, 4, z + 1], 69).await?;
            }
            b.use_face(15, 4, z + 1, 1).await?;
            for p in [&mut a, &mut b] {
                p.block_action(base, 0, 5).await?;
                p.expect_change([16, 4, z], 34, if id == 29 { 13 } else { 5 })
                    .await?;
                p.expect_change([17, 4, z], 35, 11).await?;
                p.expect_change(base, id, 13).await?;
            }
            let c = Peer::join(game.addr, "Inspector").await?;
            assert_eq!(
                (c.at(15, 4, z).meta, c.at(16, 4, z).id, c.at(17, 4, z).meta),
                (13, 34, 11)
            );
            drop(c);
            if id == 29
                && let Some(dest) = std::env::var_os("KOUSAKA_QA_PISTON_EXTENDED")
            {
                export_region_fixture(dir.path(), Path::new(&dest))?;
            }
            b.use_face(15, 4, z + 1, 1).await?;
            for p in [&mut a, &mut b] {
                p.block_action(base, 1, 5).await?;
                p.expect_change(base, id, 5).await?;
                if id == 29 {
                    p.expect_change([16, 4, z], 35, 11).await?;
                    p.expect_change([17, 4, z], 0, 0).await?;
                    assert!(
                        !p.queued_change([16, 4, z], 0),
                        "air update interrupted the retracting payload"
                    );
                } else {
                    p.expect_change([16, 4, z], 0, 0).await?;
                }
            }
            a.travel([14.5, 4., 8.5], false).await?;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let a = Peer::join(game.addr, "Mechanic").await?;
        let b = Peer::join(game.addr, "Surveyor").await?;
        for p in [&a, &b] {
            assert_eq!((p.at(16, 4, 8).id, p.at(17, 4, 8).meta), (0, 11));
            assert_eq!((p.at(16, 4, 11).meta, p.at(17, 4, 11).id), (11, 0));
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_short_sticky_pulse_leaves_the_block_while_a_saved_extension_finishes_after_restart()
-> Result<()> {
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Clockmaker").await?;
        let mut b = Peer::join(game.addr, "Observer").await?;
        a.travel([15.5, 4., 6.5], false).await?;
        b.travel([14.5, 4., 9.5], false).await?;
        face(&mut a, 90.).await?;
        place(&mut a, 29, [15, 3, 9], 1).await?;
        place(&mut a, 5, [16, 3, 9], 1).await?;
        place(&mut a, 69, [15, 3, 10], 1).await?;
        let base = [15, 4, 9];
        b.expect_change(base, 29, 5).await?;
        b.change_at([15, 4, 10], 69).await?;
        // Keep the lever pulse one simulation tick wide even if either TCP
        // round trip takes longer than the entire extension on a busy host.
        let server = game.state.upgrade().unwrap();
        server.piston_tick_budget(Some(0));
        b.use_face(15, 4, 10, 1).await?;
        b.fence().await?;
        server.piston_tick_budget(Some(1));
        b.block_action(base, 0, 5).await?;
        b.use_face(15, 4, 10, 1).await?;
        b.fence().await?;
        server.piston_tick_budget(Some(1));
        for p in [&mut a, &mut b] {
            p.block_action(base, 1, 5).await?;
            p.expect_change([17, 4, 9], 5, 0).await?;
        }
        server.piston_tick_budget(None);
        b.expect_change(base, 29, 5).await?;
        let c = Peer::join(game.addr, "Visitor").await?;
        assert_eq!(c.at(16, 4, 9).id, 0);
        server.piston_tick_budget(Some(0));
        b.use_face(15, 4, 10, 1).await?;
        b.fence().await?;
        server.piston_tick_budget(Some(1));
        b.block_action(base, 0, 5).await?;
        drop(server);
        game.stop().await?;
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_PISTON_MOTION") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Clockmaker").await?;
        let mut b = Peer::join(game.addr, "Observer").await?;
        for p in [&mut a, &mut b] {
            if p.at(16, 4, 9).id != 34 {
                p.expect_change([16, 4, 9], 34, 13).await?;
            }
            assert_eq!(p.at(15, 4, 9).meta, 13);
        }
        b.use_face(15, 4, 10, 1).await?;
        for p in [&mut a, &mut b] {
            p.block_action(base, 1, 5).await?;
            p.expect_change([16, 4, 9], 5, 0).await?;
            p.expect_change([17, 4, 9], 0, 0).await?;
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn twelve_blocks_move_but_thirteen_blocks_obsidian_and_a_chest_hold_the_piston_back()
-> Result<()> {
    timeout(Duration::from_secs(26), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Foreman").await?;
        a.travel([14.5, 4., 6.5], false).await?;
        b.travel([14.5, 4., 9.5], false).await?;
        face(&mut a, 90.).await?;
        place(&mut a, 33, [15, 3, 9], 1).await?;
        place(&mut a, 69, [15, 3, 10], 1).await?;
        b.expect_change([15, 4, 9], 33, 5).await?;
        b.change_at([15, 4, 10], 69).await?;
        for id in [49, 54] {
            place(&mut a, id, [16, 3, 9], 1).await?;
            b.change_at([16, 4, 9], id as u8).await?;
            b.use_face(15, 4, 10, 1).await?;
            tokio::time::sleep(Duration::from_millis(235)).await;
            b.fence().await?;
            assert!(!b.block_actions.iter().any(|ev| ev.0 == [15, 4, 9]));
            b.use_face(15, 4, 10, 1).await?;
            b.fence().await?;
            a.dig(16, 4, 9).await?;
            b.expect_change([16, 4, 9], 0, 0).await?;
        }
        for x in 16..=28 {
            a.travel([f64::from(x) + 0.5, 4., 7.5], false).await?;
            place(&mut a, 5, [x, 3, 9], 1).await?;
            b.expect_change([x, 4, 9], 5, 0).await?;
        }
        b.use_face(15, 4, 10, 1).await?;
        tokio::time::sleep(Duration::from_millis(225)).await;
        b.fence().await?;
        assert!(!b.block_actions.iter().any(|ev| ev.0 == [15, 4, 9]));
        b.use_face(15, 4, 10, 1).await?;
        b.fence().await?;
        a.dig(28, 4, 9).await?;
        b.expect_change([28, 4, 9], 0, 0).await?;
        b.use_face(15, 4, 10, 1).await?;
        for p in [&mut a, &mut b] {
            p.block_action([15, 4, 9], 0, 5).await?;
            p.expect_change([16, 4, 9], 34, 5).await?;
        }
        let c = Peer::join(game.addr, "Inspector").await?;
        assert_eq!(c.at(15, 4, 9).meta, 13);
        for x in 17..=28 {
            assert_eq!(c.at(x, 4, 9).id, 5);
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_diagonally_powered_piston_waits_for_a_neighbor_and_breaking_its_head_returns_the_base()
-> Result<()> {
    timeout(Duration::from_secs(18), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Mechanic").await?;
        let mut b = Peer::join(game.addr, "Inspector").await?;
        a.travel([10.5, 4., 6.5], false).await?;
        b.travel([12.5, 4., 7.5], false).await?;
        let base = [10, 4, 9];
        face(&mut a, 90.).await?;
        place(&mut a, 33, [10, 3, 9], 1).await?;
        place(&mut a, 331, [11, 3, 9], 1).await?;
        place(&mut a, 1, [10, 3, 10], 1).await?;
        place(&mut a, 1, [10, 4, 10], 1).await?;
        place(&mut a, 69, [10, 5, 10], 1).await?;
        b.change_at([10, 6, 10], 69).await?;
        b.use_face(10, 6, 10, 1).await?;
        tokio::time::sleep(Duration::from_millis(220)).await;
        let c = Peer::join(game.addr, "Foreman").await?;
        assert_eq!((c.at(10, 4, 9).meta, c.at(11, 4, 9).id), (5, 55));
        place(&mut a, 1, [9, 3, 9], 1).await?;
        for p in [&mut a, &mut b] {
            p.block_action(base, 0, 5).await?;
            p.expect_change([11, 4, 9], 34, 5).await?;
            p.spawned_item((331, 1, 0)).await?;
        }
        b.dig(11, 4, 9).await?;
        for p in [&mut a, &mut b] {
            p.expect_change(base, 0, 0).await?;
            p.expect_change([11, 4, 9], 0, 0).await?;
            p.spawned_item((33, 1, 0)).await?;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let a = Peer::join(game.addr, "Mechanic").await?;
        assert_eq!((a.at(10, 4, 9).id, a.at(11, 4, 9).id), (0, 0));
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn an_original_moving_piston_and_its_payload_finish_and_retract_for_both_players()
-> Result<()> {
    use crate::world::World;
    use fastnbt::Value;
    timeout(Duration::from_secs(16), async {
        let temp = tempfile::tempdir()?;
        let dir = temp.path().join("motion");
        let (x, y, z) = if let Some(path) = std::env::var_os("KOUSAKA_QA_ORIGINAL_PISTON") {
            export_region_fixture(Path::new(&path), &dir)?;
            (1032, 4, 1032)
        } else {
            std::fs::create_dir(&dir)?;
            {
                let mut w = World::open(&dir)?;
                w.fixture_blocks(&[
                    (environment::p(8, 4, 8), 29, 13),
                    (environment::p(9, 4, 8), 36, 13),
                    (environment::p(10, 4, 8), 36, 11),
                    (environment::p(8, 4, 9), 69, 13),
                ])?;
            }
            let r = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(dir.join("region/r.0.0.mca"))?;
            let mut r = fastanvil::Region::from_stream(r)?;
            let mut root: Value = fastnbt::from_bytes(&r.read_chunk(0, 0)?.unwrap())?;
            let Value::Compound(root_tag) = &mut root else {
                unreachable!()
            };
            let Some(Value::Compound(level)) = root_tag.get_mut("Level") else {
                unreachable!()
            };
            let rows = [(9, 34, 13), (10, 35, 11)].map(|(px, id, meta)| {
                Value::Compound(std::collections::HashMap::from([
                    ("id".into(), Value::String("Piston".into())),
                    ("x".into(), Value::Int(px)),
                    ("y".into(), Value::Int(4)),
                    ("z".into(), Value::Int(8)),
                    ("blockId".into(), Value::Int(id)),
                    ("blockData".into(), Value::Int(meta)),
                    ("facing".into(), Value::Int(5)),
                    ("extending".into(), Value::Byte(1)),
                    ("progress".into(), Value::Float(0.)),
                ]))
            });
            level.insert("TileEntities".into(), Value::List(rows.to_vec()));
            r.write_chunk(0, 0, &fastnbt::to_bytes(&root)?)?;
            (8, 4, 8)
        };
        {
            let w = World::open(&dir)?;
            for (name, dx) in [("mechanic", 0.5), ("observer", 2.5)] {
                environment::supplies(&w, name, [f64::from(x) + dx, 4., f64::from(z) - 2.5], &[])?;
            }
        }
        let game = Running::start(&dir).await?;
        let mut a = Peer::join(game.addr, "Mechanic").await?;
        let mut b = Peer::join(game.addr, "Observer").await?;
        for p in [&mut a, &mut b] {
            if p.at(x + 1, y, z).id != 34 {
                p.expect_change([x + 1, i32::from(y), z], 34, 13).await?;
            }
            if p.at(x + 2, y, z).id != 35 {
                p.expect_change([x + 2, i32::from(y), z], 35, 11).await?;
            }
            assert_eq!(p.at(x, y, z).meta, 13);
        }
        a.use_face(x, y, z + 1, 1).await?;
        for p in [&mut b, &mut a] {
            p.block_action([x, i32::from(y), z], 1, 5).await?;
            p.expect_change([x + 1, i32::from(y), z], 35, 11).await?;
            p.expect_change([x + 2, i32::from(y), z], 0, 0).await?;
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn orient_pistons_on_all_six_faces_and_raise_a_vertical_payload() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Installer").await?;
        let mut b = Peer::join(game.addr, "Foreman").await?;
        let base = [9, 4, 9];
        a.travel([9.5, 4., 6.5], false).await?;
        for (yaw, axis) in [(0., 2), (90., 5), (180., 3), (270., 4)] {
            face(&mut a, yaw).await?;
            place(&mut a, 33, [9, 3, 9], 1).await?;
            b.expect_change(base, 33, axis).await?;
            a.dig(9, 4, 9).await?;
            b.expect_change(base, 0, 0).await?;
        }
        a.travel([10.5, 6., 9.5], true).await?;
        place(&mut a, 33, [9, 3, 9], 1).await?;
        b.expect_change(base, 33, 1).await?;
        place(&mut a, 35, base, 1).await?;
        b.expect_change([9, 5, 9], 35, 0).await?;
        place(&mut a, 69, [9, 3, 10], 1).await?;
        b.change_at([9, 4, 10], 69).await?;
        b.use_face(9, 4, 10, 1).await?;
        b.block_action(base, 0, 1).await?;
        b.expect_change([9, 6, 9], 35, 0).await?;
        b.expect_change([9, 5, 9], 34, 1).await?;
        a.dig(9, 4, 9).await?;
        b.expect_change(base, 0, 0).await?;
        b.expect_change([9, 5, 9], 0, 0).await?;
        a.travel([10.5, 4., 9.5], false).await?;
        for y in 3..6 {
            place(&mut a, 1, [11, y, 9], 1).await?;
        }
        place(&mut a, 29, [11, 6, 9], 1).await?;
        b.expect_change([11, 7, 9], 29, 0).await?;
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_piston_pushes_the_other_player_across_a_chunk_edge_without_a_camera_teleport()
-> Result<()> {
    timeout(Duration::from_secs(16), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Engineer").await?;
        let mut b = Peer::join(game.addr, "Rider").await?;
        a.travel([14.5, 4., 7.5], false).await?;
        b.travel([15.5, 4., 11.5], false).await?;
        face(&mut a, 90.).await?;
        place(&mut a, 33, [14, 3, 9], 1).await?;
        place(&mut a, 69, [14, 3, 10], 1).await?;
        b.expect_change([14, 4, 9], 33, 5).await?;
        b.change_at([14, 4, 10], 69).await?;
        b.travel([15.5, 4., 9.5], false).await?;
        a.mob_position(b.entity, |p| p == [496, 128, 304]).await?;
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_RIDER_LAB") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        a.use_face(14, 4, 10, 1).await?;
        b.block_action([14, 4, 9], 0, 5).await?;
        a.mob_position(b.entity, |p| p == [532, 128, 304]).await?;
        b.fence().await?;
        assert_eq!(b.corrections, 0);
        let mut late = Peer::join(game.addr, "Witness").await?;
        // The rider is already still. Its named spawn can be the only position packet.
        late.mob_position(b.entity, |pos| pos == [532, 128, 304])
            .await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let b = Peer::join(game.addr, "Rider").await?;
        assert_eq!(b.pos, [16.625, 4., 9.5]);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn riders_clear_an_upward_head_stay_on_top_of_a_sliding_block_and_stop_at_a_wall()
-> Result<()> {
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Mechanic").await?;
        let mut b = Peer::join(game.addr, "Volunteer").await?;
        a.travel([8.5, 6., 8.5], true).await?;
        b.travel([9.5, 4., 5.5], false).await?;
        place(&mut a, 29, [8, 3, 8], 1).await?;
        b.expect_change([8, 4, 8], 29, 1).await?;
        a.travel([8.5, 4., 5.5], false).await?;
        place(&mut a, 69, [8, 3, 9], 1).await?;
        b.change_at([8, 4, 9], 69).await?;
        b.travel([8.5, 5., 8.5], false).await?;
        a.mob_position(b.entity, |v| v == [272, 160, 272]).await?;
        a.use_face(8, 4, 9, 1).await?;
        a.mob_position(b.entity, |v| v == [272, 196, 272]).await?;
        a.travel([13.5, 4., 7.5], false).await?;
        face(&mut a, 90.).await?;
        place(&mut a, 29, [13, 3, 9], 1).await?;
        place(&mut a, 35, [14, 3, 9], 1).await?;
        place(&mut a, 69, [13, 3, 10], 1).await?;
        b.expect_change([14, 4, 9], 35, 0).await?;
        b.travel([14.5, 5., 9.5], false).await?;
        a.mob_position(b.entity, |v| v == [464, 160, 304]).await?;
        a.use_face(13, 4, 10, 1).await?;
        b.expect_change([15, 4, 9], 35, 0).await?;
        b.fence().await?;
        a.fence().await?;
        assert_eq!(a.movement[&b.entity], [464, 160, 304]);
        a.use_face(13, 4, 10, 1).await?;
        b.block_action([13, 4, 9], 1, 5).await?;
        b.expect_change([14, 4, 9], 35, 0).await?;
        a.dig(14, 4, 9).await?;
        b.expect_change([14, 4, 9], 0, 0).await?;
        place(&mut a, 4, [15, 3, 9], 1).await?;
        b.expect_change([15, 4, 9], 4, 0).await?;
        b.travel([14.5, 4., 9.5], false).await?;
        a.mob_position(b.entity, |v| v == [464, 128, 304]).await?;
        a.use_face(13, 4, 10, 1).await?;
        a.mob_position(b.entity, |v| v == [470, 128, 304]).await?;
        b.fence().await?;
        assert_eq!(b.corrections, 0);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_piston_pushes_a_pig_across_a_chunk_border_and_both_farmers_find_it_after_restart()
-> Result<()> {
    timeout(Duration::from_secs(16), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Farmer").await?;
        let mut b = Peer::join(game.addr, "Neighbor").await?;
        a.travel([14.5, 4., 7.5], false).await?;
        b.travel([16.1, 4., 10.6], false).await?;
        b.select(296, 0).await?;
        face(&mut a, 90.).await?;
        place(&mut a, 29, [14, 3, 9], 1).await?;
        place(&mut a, 69, [14, 3, 10], 1).await?;
        a.select(383, 90).await?;
        a.use_face(15, 3, 9, 1).await?;
        let pig = a.mob().await?;
        let seen = b.mob().await?;
        assert_eq!((pig.id, pig.kind, pig.pos), (seen.id, 90, [496, 128, 304]));
        a.select(280, 0).await?;
        a.use_face(14, 4, 10, 1).await?;
        for p in [&mut a, &mut b] {
            p.mob_position(pig.id, |pos| pos == [532, 128, 304]).await?;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut b = Peer::join(game.addr, "Neighbor").await?;
        let mut a = Peer::join(game.addr, "Farmer").await?;
        for p in [&mut a, &mut b] {
            let saved = p.mob().await?;
            assert_eq!((saved.kind, saved.pos), (90, [532, 128, 304]));
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn players_toss_wool_down_in_front_of_a_piston_and_recover_it_in_the_next_chunk() -> Result<()>
{
    timeout(Duration::from_secs(16), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Machine").await?;
        let mut b = Peer::join(game.addr, "Courier").await?;
        a.travel([14.5, 4., 6.5], false).await?;
        face(&mut a, 90.).await?;
        place(&mut a, 33, [14, 3, 9], 1).await?;
        place(&mut a, 69, [14, 3, 10], 1).await?;
        // Leave room for the random sideways drift of a tossed item to keep it in both strokes.
        b.travel([15.25, 5., 9.5], true).await?;
        b.select(35, 11).await?;
        let mut look = vec![12];
        look.extend(0f32.to_be_bytes());
        look.extend(90f32.to_be_bytes());
        look.push(0);
        b.socket.write_all(&look).await?;
        b.dig_status(0, 0, 0, 4).await?;
        b.travel([18.5, 4., 12.5], false).await?;
        let item = a.spawned_item((35, 1, 11)).await?;
        assert_eq!(b.spawned_item((35, 1, 11)).await?.0, item.0);
        tokio::time::sleep(Duration::from_millis(2100)).await;
        a.fence().await?;
        let before = a.movement[&item.0];
        eprintln!("Wool settled at {before:?} before extension");
        assert_eq!(before[1], 132);
        a.use_face(14, 4, 10, 1).await?;
        let after = a.mob_position(item.0, |pos| pos[0] >= 16 * 32).await?;
        let settled = a
            .mob_position(item.0, |pos| pos[0] >= before[0] + 36)
            .await?;
        assert!(after[0] <= settled[0]);
        assert_eq!(settled, [before[0] + 36, before[1], before[2]]);
        b.mob_position(item.0, |pos| pos == settled).await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Machine").await?;
        let mut b = Peer::join(game.addr, "Courier").await?;
        let (id, restored) = a.spawned_item((35, 1, 11)).await?;
        assert_eq!(restored, settled);
        b.travel(
            [
                f64::from(restored[0]) / 32.,
                4.,
                f64::from(restored[2]) / 32.,
            ],
            false,
        )
        .await?;
        let collector = b.entity;
        for p in [&mut a, &mut b] {
            p.collected(id, collector).await?;
        }
        game.stop().await
    })
    .await?
}
