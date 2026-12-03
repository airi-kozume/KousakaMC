//! Enter an activated portal, explore and return with isolated terrain and shared inventory.
use super::*;
use crate::{
    config::Mode,
    interop_tests::environment::supplies,
    world::{BlockPos, World},
};

#[tokio::test]
async fn step_through_an_end_portal_explore_together_and_rejoin_in_the_end() -> Result<()> {
    timeout(Duration::from_secs(65), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            let mut frames = vec![];
            for i in -1..=1 {
                for (dx, dz, meta) in [(i, -2, 0), (2, i, 1), (i, 2, 2), (-2, i, 3)] {
                    frames.push((
                        BlockPos {
                            x: 8 + dx,
                            y: 4,
                            z: 8 + dz,
                        },
                        120,
                        if dx == 0 && dz == -2 { meta } else { meta | 4 },
                    ));
                }
            }
            w.fixture_blocks(&frames)?;
            supplies(&w, "scout", [8.5, 4., 4.5], &[(381, 1, 0), (20, 3, 0)])?;
            supplies(&w, "keeper", [8.5, 4., 5.5], &[])?;
        }
        let game = Running::with_operators(dir.path(), &["Keeper"]).await?;
        let mut a = Peer::join(game.addr, "Scout").await?;
        let mut b = Peer::join(game.addr, "Keeper").await?;
        a.use_face(8, 4, 6, 1).await?;
        for p in [&mut a, &mut b] {
            p.expect_change([8, 4, 8], 119, 0).await?;
        }
        a.step([8.5, 4.2, 7.5], false).await?;
        a.arrive(1, "default").await?;
        assert_eq!(a.pos, [100., 50., 0.]);
        for x in 98..=102 {
            for z in -2..=2 {
                assert_eq!(a.at(x, 48, z).id, 49);
                for y in 49..=51 {
                    let air = a.at(x, y, z);
                    assert_eq!((air.id, air.sky), (0, 0));
                }
            }
        }
        b.fence().await?;
        assert_eq!(b.at(8, 4, 8).id, 119);
        a.chat("I found the End").await?;
        loop {
            b.packet(3).await?;
            if text(&mut b.socket).await? == "<Scout> I found the End" {
                break;
            }
        }
        b.chat("/list").await?;
        loop {
            b.packet(3).await?;
            if text(&mut b.socket).await? == "2 player(s) online" {
                break;
            }
        }
        b.chat("/give Scout 260 1").await?;
        let (_, apple) = a.drop_of_kind(260).await?;
        assert_eq!(apple, (260, 1, 0));
        a.socket.write_all(&[16, 0, 1]).await?;
        a.hotbar = 20;
        a.use_face(102, 48, 1, 1).await?;
        a.expect_change([102, 49, 1], 20, 0).await?;
        b.step([8.5, 4.2, 7.5], false).await?;
        b.arrive(1, "default").await?;
        // Each entry rebuilds the 5x5 landing platform, including its three-block headroom.
        a.expect_change([102, 49, 1], 0, 0).await?;
        assert_eq!(b.at(102, 49, 1).id, 0);
        let surface = (20..100)
            .rev()
            .find(|&y| a.at(104, y, 2).id == 121)
            .unwrap();
        for p in [&mut a, &mut b] {
            p.step([103.5, f64::from(surface) + 1., 2.5], true).await?;
        }
        a.use_face(104, surface, 2, 1).await?;
        for p in [&mut a, &mut b] {
            p.expect_change([104, i32::from(surface) + 1, 2], 20, 0)
                .await?;
        }
        game.stop().await?;
        assert!(dir.path().join("DIM1/region/r.0.0.mca").is_file());
        assert!(!dir.path().join("DIM1/level.dat").exists());
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join_dimension(game.addr, "Scout", "default", 1).await?;
        let mut b = Peer::join_dimension(game.addr, "Keeper", "default", 1).await?;
        for p in [&mut a, &mut b] {
            assert_eq!(p.at(104, surface + 1, 2).id, 20);
        }
        let mut home = Peer::join(game.addr, "Resident").await?;
        assert_eq!(home.at(8, 4, 8).id, 119);
        home.step([12.5, 4., 2.5], true).await?;
        for x in (16..=104).step_by(8) {
            home.step([f64::from(x) + 0.5, 4., 2.5], true).await?;
        }
        home.fence().await?;
        assert_eq!(home.at(104, surface + 1, 2).id, 0);
        game.stop().await?;
        let w = World::open(dir.path())?;
        let (_, inv) = w.player("scout")?.unwrap();
        assert_eq!(inv.dimension, crate::world::Dimension::End);
        assert_eq!(
            inv.slots[37].as_ref().map(|s| (s.id, s.count)),
            Some((20, 1))
        );
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn void_death_in_each_game_mode_returns_to_a_saved_overworld_bed() -> Result<()> {
    timeout(Duration::from_secs(45), async {
        for mode in [Mode::Creative, Mode::Survival] {
            let dir = tempfile::tempdir()?;
            {
                let mut w = World::open_mode(dir.path(), Some(mode))?;
                let head = BlockPos { x: 13, y: 4, z: 9 };
                w.fixture_blocks(&[(BlockPos { z: 8, ..head }, 26, 0), (head, 26, 8)])?;
                for (name, x) in [("walker", 162.5), ("witness", 164.5)] {
                    let mut inv = crate::inventory::PlayerState::empty();
                    inv.bed_spawn = Some(head);
                    inv.dimension = crate::world::Dimension::End;
                    inv.slots[36] = Some(crate::inventory::Item::new(4, 1, 0));
                    w.save_player(
                        name,
                        &crate::play::Pose {
                            pos: [x, 2., 0.5],
                            look: [0.; 2],
                        },
                        &inv,
                    )?;
                }
            }
            let game = Running::configured(dir.path(), &[], Some(mode)).await?;
            let mut a = Peer::join_dimension(game.addr, "Walker", "default", 1).await?;
            let mut b = Peer::join_dimension(game.addr, "Witness", "default", 1).await?;
            for y in (0..=68).step_by(4) {
                a.step([162.5, -f64::from(y), 0.5], false).await?;
            }
            for hp in [16, 12, 8, 4, 0] {
                assert_eq!(a.health().await?.0, hp);
            }
            b.status(a.entity, 3).await?;
            let mut request = vec![9, 0, 0, 0, 1, 1, u8::from(mode.creative()), 1, 0];
            utf(&mut request, "default");
            a.socket.write_all(&request).await?;
            a.step([162.5, -72., 0.5], false).await?;
            a.arrive(0, "flat").await?;
            assert!((a.pos[0] - 13.).abs() < 2. && (a.pos[2] - 9.).abs() < 2. && a.pos[1] >= 4.);
            assert_eq!(a.at(13, 4, 9).id, 26);
            game.stop().await?;
            let w = World::open(dir.path())?;
            let (_, inv) = w.player("walker")?.unwrap();
            assert_eq!(inv.dimension, crate::world::Dimension::Overworld);
            assert_eq!(inv.life.health, 20);
            assert_eq!(inv.slots[36], None);
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn end_delvers_mine_end_stone_and_both_observe_an_exploding_bed() -> Result<()> {
    timeout(Duration::from_secs(30), async {
        let dir = tempfile::tempdir()?;
        {
            let root = World::open_mode(dir.path(), Some(Mode::Survival))?;
            let mut end = World::open_end(dir.path(), Some(Mode::Survival))?;
            for (name, x) in [("miner", 100.5), ("helper", 98.5)] {
                let mut inv = crate::inventory::PlayerState::empty();
                inv.dimension = crate::world::Dimension::End;
                inv.slots[36] = Some(crate::inventory::Item::new(257, 1, 0));
                inv.slots[37] = Some(crate::inventory::Item::new(355, 1, 0));
                end.prepare_end_arrival(name, &inv)?;
                root.save_player(
                    name,
                    &crate::play::Pose {
                        pos: [x, 49., 0.5],
                        look: [0.; 2],
                    },
                    &inv,
                )?;
            }
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join_dimension(game.addr, "Miner", "default", 1).await?;
        let mut b = Peer::join_dimension(game.addr, "Helper", "default", 1).await?;
        assert_eq!(a.at(100, 50, -3).id, 121);
        a.dig(100, 50, -3).await?;
        tokio::time::sleep(Duration::from_millis(900)).await;
        a.dig_status(100, 50, -3, 2).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([100, 50, -3], 0, 0).await?;
        }
        let (item, stack) = a.drop_of_kind(121).await?;
        assert_eq!(stack, (121, 1, 0));
        assert_eq!(b.drop_of_kind(121).await?.0, item);
        a.socket.write_all(&[16, 0, 1]).await?;
        a.hotbar = 355;
        a.use_face(99, 48, -1, 1).await?;
        for p in [&mut a, &mut b] {
            p.expect_change([99, 49, -1], 26, 0).await?;
        }
        a.use_face(99, 49, -1, 1).await?;
        let blast = a.blast().await?;
        assert_eq!(blast.radius, 5.);
        assert_eq!(blast.center, [99.5, 49.5, 1.5]);
        assert_eq!(blast, b.blast().await?);
        for p in [&mut a, &mut b] {
            p.fence().await?;
            assert_eq!(p.at(99, 49, -1).id, 0);
            assert_eq!(p.at(99, 49, 0).id, 0);
            assert_eq!(p.at(99, 48, -1).id, 49);
        }
        game.stop().await?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let a = Peer::join_dimension(game.addr, "Miner", "default", 1).await?;
        let mut b = Peer::join_dimension(game.addr, "Helper", "default", 1).await?;
        assert_eq!(a.at(99, 49, -1).id, 0);
        b.fence().await?;
        assert_eq!(b.at(100, 50, -3).id, 0);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn two_end_explorers_observe_naturally_spawned_endermen_and_the_island_edge() -> Result<()> {
    timeout(Duration::from_secs(45), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Creative))?;
            for (name, x) in [("seeker", 6.5), ("scribe", 7.5)] {
                let mut inv = crate::inventory::PlayerState::empty();
                inv.dimension = crate::world::Dimension::End;
                w.save_player(
                    name,
                    &crate::play::Pose {
                        pos: [x, 69., 8.5],
                        look: [0.; 2],
                    },
                    &inv,
                )?;
            }
        }
        let game = Running::settings(dir.path(), &[], Some(Mode::Creative), 3, true).await?;
        let mut a = Peer::join_dimension(game.addr, "Seeker", "default", 1).await?;
        let mut b = Peer::join_dimension(game.addr, "Scribe", "default", 1).await?;
        let first = loop {
            let m = a.mob().await?;
            if m.kind == 58 {
                break m;
            }
            assert_eq!(m.kind, 63);
        };
        loop {
            let seen = b.mob().await?;
            assert!(matches!(seen.kind, 58 | 63));
            if seen.id == first.id {
                break;
            }
        }
        for x in (8..=168).step_by(8) {
            for p in [&mut a, &mut b] {
                p.travel([f64::from(x) + 0.5, 72., 8.5], true).await?;
                p.fence().await?;
            }
        }
        for p in [&a, &b] {
            assert!((0..100).all(|y| p.at(168, y, 8).id == 0));
        }
        for x in (88..=168).rev().step_by(8) {
            a.travel([f64::from(x) + 0.5, 72., 8.5], true).await?;
        }
        a.fence().await?;
        assert!((10..80).any(|y| a.at(88, y, 8).id == 121));
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn exit_portal_shows_credits_again_after_disconnect_and_keeps_inventory_on_return()
-> Result<()> {
    timeout(Duration::from_secs(35), async {
        let dir = tempfile::tempdir()?;
        let exit = BlockPos {
            x: 99,
            y: 49,
            z: -1,
        };
        {
            let root = World::open_mode(dir.path(), Some(Mode::Survival))?;
            let mut end = World::open_end(dir.path(), Some(Mode::Survival))?;
            for (name, x) in [("reader", 101.5), ("witness", 98.5)] {
                let mut inv = crate::inventory::PlayerState::empty();
                inv.dimension = crate::world::Dimension::End;
                inv.slots[36] = Some(crate::inventory::Item::new(264, 3, 0));
                end.prepare_end_arrival(name, &inv)?;
                root.save_player(
                    name,
                    &crate::play::Pose {
                        pos: [x, 49., 0.5],
                        look: [0.; 2],
                    },
                    &inv,
                )?;
            }
            end.fixture_blocks(&[(exit, 119, 0)])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join_dimension(game.addr, "Reader", "default", 1).await?;
        let mut b = Peer::join_dimension(game.addr, "Witness", "default", 1).await?;
        b.fence().await?;
        a.step([99.5, 49.2, -0.5], false).await?;
        a.packet(0x46).await?;
        assert_eq!(a.socket.read_u16().await?, 0x0400);
        b.wait_destroyed(a.entity).await?;
        a.step([98.5, 49., 0.5], true).await?;
        a.fence().await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut b = Peer::join_dimension(game.addr, "Witness", "default", 1).await?;
        let mut a = Peer::join_dimension(game.addr, "Reader", "default", 1).await?;
        assert_eq!(a.pos, [99.5, 49.2, -0.5]);
        a.packet(0x46).await?;
        assert_eq!(a.socket.read_u16().await?, 0x0400);
        let mut finish = vec![9, 0, 0, 0, 1, 1, 0, 1, 0];
        utf(&mut finish, "default");
        a.socket.write_all(&finish).await?;
        a.arrive(0, "flat").await?;
        b.fence().await?;
        assert_eq!(b.at(99, 49, -1).id, 119);
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let a = Peer::join(game.addr, "Reader").await?;
        assert_eq!(a.hotbar, 264);
        game.stop().await?;
        let root = World::open(dir.path())?;
        let (_, inv) = root.player("reader")?.unwrap();
        assert_eq!(inv.dimension, crate::world::Dimension::Overworld);
        assert_eq!(
            inv.slots[36].as_ref().map(|s| (s.id, s.count)),
            Some((264, 3))
        );
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn climb_a_generated_obsidian_spire_relight_its_fire_and_shatter_the_crystal() -> Result<()> {
    timeout(Duration::from_secs(45), async {
        let dir = tempfile::tempdir()?;
        let p = BlockPos {
            x: -23,
            y: 86,
            z: -25,
        }; // Generated spire in seed 0.
        let center = [-22.5, 86., -24.5];
        let fixed = center.map(|n| (n * 32.) as i32);
        {
            let w = World::open_mode(dir.path(), Some(Mode::Creative))?;
            for (name, x) in [("climber", -21.5), ("watcher", -9.5)] {
                let mut inv = crate::inventory::PlayerState::empty();
                inv.dimension = crate::world::Dimension::End;
                w.save_player(
                    name,
                    &crate::play::Pose {
                        pos: [x, 66., -24.5],
                        look: [0.; 2],
                    },
                    &inv,
                )?;
            }
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join_dimension(game.addr, "Climber", "default", 1).await?;
        let mut b = Peer::join_dimension(game.addr, "Watcher", "default", 1).await?;
        for v in [&mut a, &mut b] {
            let c = v.object_at(51, fixed).await?;
            assert_eq!((c.owner, c.motion), (0, None));
            assert_eq!(v.at(p.x, p.y - 1, p.z).id, 7);
            assert_eq!(v.at(p.x + 2, p.y - 2, p.z).id, 49);
            assert_eq!(v.at(p.x + 3, p.y - 2, p.z).id, 0);
            assert_eq!(v.at(p.x, p.y, p.z).id, 51);
        }
        game.stop().await?;
        if let Some(dest) = std::env::var_os("KOUSAKA_EXPORT_END_SPIRE") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join_dimension(game.addr, "Climber", "default", 1).await?;
        let mut b = Peer::join_dimension(game.addr, "Watcher", "default", 1).await?;
        let id = a.object_at(51, fixed).await?.id;
        assert_eq!(b.object_at(51, fixed).await?.id, id);
        for peer in [&mut a, &mut b] {
            let x = peer.pos[0];
            for y in [77., 87.] {
                peer.travel([x, y, -24.5], true).await?;
            }
        }
        b.attack(id).await?;
        b.fence().await?;
        assert!(!b.removed.contains(&id));
        a.dig(p.x, p.y - 1, p.z).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([p.x, i32::from(p.y), p.z], 0, 0).await?;
            peer.expect_change([p.x, i32::from(p.y), p.z], 51, 0)
                .await?;
        }
        a.select(20, 0).await?;
        a.use_face(p.x + 1, p.y - 2, p.z, 1).await?;
        for v in [&mut a, &mut b] {
            v.expect_change([p.x + 1, i32::from(p.y) - 1, p.z], 20, 0)
                .await?;
        }
        a.use_face(p.x + 1, p.y - 1, p.z, 1).await?;
        for v in [&mut a, &mut b] {
            v.expect_change([p.x + 1, i32::from(p.y), p.z], 20, 0)
                .await?;
        }
        a.attack(id).await?;
        let blast = a.blast().await?;
        assert_eq!((blast.center, blast.radius), (center, 6.));
        assert_eq!(b.blast().await?, blast);
        for v in [&mut a, &mut b] {
            v.wait_destroyed(id).await?;
            // Entity tracking and block broadcasts can arrive in either order.
            v.expect_change([p.x + 1, i32::from(p.y), p.z], 0, 0)
                .await?;
            v.fence().await?;
            assert_eq!(v.at(p.x, p.y, p.z).id, 0);
            assert_eq!(v.at(p.x + 1, p.y, p.z).id, 0);
            assert_eq!(v.at(p.x + 1, p.y - 1, p.z).id, 20);
            assert_eq!(v.at(p.x, p.y - 1, p.z).id, 7);
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut late = Peer::join_dimension(game.addr, "Watcher", "default", 1).await?;
        late.object(51, 0).await?; // Other nearby crystals still render after restart.
        late.fence().await?;
        assert!(late.objects.iter().all(|o| o.pos != fixed));
        assert_eq!(late.at(p.x, p.y, p.z).id, 0);
        assert_eq!(late.at(p.x + 1, p.y, p.z).id, 0);
        assert_eq!(late.at(p.x + 1, p.y - 1, p.z).id, 20);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_survival_climber_dies_in_a_crystal_blast_while_the_distant_witness_returns() -> Result<()>
{
    timeout(Duration::from_secs(35), async {
        let dir = tempfile::tempdir()?;
        {
            let root = World::open_mode(dir.path(), Some(Mode::Survival))?;
            for (name, x) in [("climber", -21.5), ("witness", -7.5)] {
                let mut inv = crate::inventory::PlayerState::empty();
                inv.dimension = crate::world::Dimension::End;
                root.save_player(
                    name,
                    &crate::play::Pose {
                        pos: [x, 86., -24.5],
                        look: [0.; 2],
                    },
                    &inv,
                )?;
            }
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join_dimension(game.addr, "Climber", "default", 1).await?;
        let mut b = Peer::join_dimension(game.addr, "Witness", "default", 1).await?;
        let fixed = [-720, 2752, -784];
        let c = a.object_at(51, fixed).await?;
        assert_eq!(b.object_at(51, fixed).await?.id, c.id);
        // A freshly connected player has three seconds of spawn protection.
        tokio::time::sleep(Duration::from_millis(3200)).await;
        a.attack(c.id).await?;
        let blast = a.blast().await?;
        if a.vitals.is_none_or(|v| v.0 > 0) {
            assert_eq!(a.health().await?.0, 0);
        }
        assert_eq!(b.blast().await?, blast);
        b.status(a.entity, 3).await?;
        b.wait_destroyed(c.id).await?;
        b.step([-16.5, 86., -24.5], true).await?;
        b.fence().await?;
        assert_eq!(b.at(-23, 85, -25).id, 7);
        assert_eq!(b.vitals.unwrap().0, 20);
        let mut respawn = vec![9, 0, 0, 0, 1, 1, 0, 1, 0];
        utf(&mut respawn, "default");
        a.socket.write_all(&respawn).await?;
        a.arrive(0, "flat").await?;
        game.stop().await?;
        let root = World::open(dir.path())?;
        let (_, b) = root.player("witness")?.unwrap();
        assert_eq!(b.dimension, crate::world::Dimension::End);
        assert_eq!(b.life.health, 20);
        Ok(())
    })
    .await?
}
