//! Construct and operate tracks from independent players' network connections.
use super::*;
use redstone::{craft_stack, place};

async fn state(peer: &mut Peer, pos: [i32; 3], id: u8, meta: u8) -> Result<()> {
    loop {
        let block = peer.at(pos[0], pos[1] as u8, pos[2]);
        if (block.id, block.meta) == (u16::from(id), meta) {
            return Ok(());
        }
        peer.change_at(pos, id).await?;
    }
}

#[tokio::test]
async fn track_builders_craft_three_tracks_and_throw_a_cross_chunk_junction() -> Result<()> {
    timeout(Duration::from_secs(25), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Tracklayer").await?;
        let mut b = Peer::join(game.addr, "Signalman").await?;
        a.travel([15.5, 4., 7.5], false).await?;
        b.travel([15.5, 4., 11.5], false).await?;
        place(&mut a, 58, [15, 3, 6], 1).await?;
        b.expect_change([15, 4, 6], 58, 0).await?;
        let sides: &[i16] = &[1, 3, 4, 6, 7, 9];
        craft_stack(&mut a, &[(265, &[1, 3, 4, 5, 6])], 328, 1).await?;
        craft_stack(&mut a, &[(61, &[2]), (328, &[5])], 343, 1).await?;
        craft_stack(&mut a, &[(54, &[2]), (328, &[5])], 342, 1).await?;
        for (id, count, material, center) in
            [(28, 6, 265, 70), (27, 6, 266, 280), (66, 16, 265, 280)]
        {
            let mut recipe: Vec<(i16, &[i16])> = vec![(material, sides), (center, &[5])];
            if id != 66 {
                recipe.push((331, &[8]));
            }
            craft_stack(&mut a, &recipe, id, count).await?;
        }
        // North, south, east are laid before the junction. The eastern arm crosses the chunk edge.
        for (x, z) in [(15, 8), (15, 10), (16, 9), (15, 9)] {
            a.use_face(x, 3, z, 1).await?;
        }
        for p in [&mut a, &mut b] {
            state(p, [15, 4, 9], 66, 6).await?;
            state(p, [16, 4, 9], 66, 1).await?;
        }
        place(&mut b, 69, [14, 3, 9], 1).await?;
        a.change_at([14, 4, 9], 69).await?;
        b.use_face(14, 4, 9, 1).await?;
        for p in [&mut a, &mut b] {
            state(p, [15, 4, 9], 66, 9).await?;
        }
        let late = Peer::join(game.addr, "Passenger").await?;
        assert_eq!(late.at(15, 4, 9).meta, 9);
        if let Some(path) = std::env::var_os("KOUSAKA_QA_RAIL_EXPORT") {
            export_region_fixture(dir.path(), Path::new(&path))?;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut b = Peer::join(game.addr, "Signalman").await?;
        let mut a = Peer::join(game.addr, "Tracklayer").await?;
        for p in [&a, &b] {
            assert_eq!((p.at(15, 4, 9).meta, p.at(16, 4, 9).meta), (9, 1));
        }
        b.use_face(14, 4, 9, 1).await?;
        for p in [&mut a, &mut b] {
            state(p, [15, 4, 9], 66, 6).await?;
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_powered_line_reaches_eight_more_tracks_and_loses_power_across_a_cut() -> Result<()> {
    timeout(Duration::from_secs(24), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Layer").await?;
        let mut b = Peer::join(game.addr, "Inspector").await?;
        b.travel([17.5, 4., 9.5], false).await?;
        a.select(27, 0).await?;
        for x in 11..=23 {
            a.travel([x as f64 + 0.5, 4., 8.5], false).await?;
            a.use_face(x, 3, 9, 1).await?;
        }
        b.change_at([23, 4, 9], 27).await?;
        a.travel([12.5, 4., 8.5], false).await?;
        place(&mut a, 69, [11, 3, 10], 1).await?;
        a.use_face(11, 4, 10, 1).await?;
        for p in [&mut a, &mut b] {
            for x in 11..=23 {
                state(p, [x, 4, 9], 27, if x <= 19 { 9 } else { 1 }).await?;
            }
        }
        b.dig(16, 4, 9).await?;
        for p in [&mut a, &mut b] {
            state(p, [16, 4, 9], 0, 0).await?;
            for x in 17..=23 {
                state(p, [x, 4, 9], 27, 1).await?;
            }
            state(p, [15, 4, 9], 27, 9).await?;
        }
        place(&mut b, 66, [16, 3, 9], 1).await?;
        a.change_at([16, 4, 9], 66).await?;
        a.fence().await?;
        assert_eq!(a.at(17, 4, 9).meta, 1);
        b.dig(16, 4, 9).await?;
        a.expect_change([16, 4, 9], 0, 0).await?;
        place(&mut b, 27, [16, 3, 9], 1).await?;
        for p in [&mut a, &mut b] {
            state(p, [19, 4, 9], 27, 9).await?;
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn graded_tracks_drop_both_rails_when_the_high_support_breaks() -> Result<()> {
    timeout(Duration::from_secs(22), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Grader").await?;
        let mut b = Peer::join(game.addr, "Crew").await?;
        a.travel([15.5, 4., 7.5], false).await?;
        b.travel([16.5, 4., 11.5], false).await?;
        for (id, x, z, face) in [
            (66, 16, 9, 2),
            (27, 14, 9, 3),
            (28, 15, 8, 4),
            (66, 15, 10, 5),
        ] {
            place(&mut a, 1, [x, 3, z], 1).await?;
            place(&mut a, id, [x, 4, z], 1).await?;
            place(&mut a, id, [15, 3, 9], 1).await?;
            for p in [&mut a, &mut b] {
                state(p, [15, 4, 9], id as u8, face).await?;
            }
            b.dig(x, 4, z).await?;
            for p in [&mut a, &mut b] {
                state(p, [15, 4, 9], 0, 0).await?;
                state(p, [x, 5, z], 0, 0).await?;
                let first = p.spawned_item((id, 1, 0)).await?.0;
                let second = p.spawned_item((id, 1, 0)).await?.0;
                assert_ne!(first, second);
            }
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_saved_turnout_routes_an_imported_line_and_keeps_the_bend_when_an_arm_is_removed()
-> Result<()> {
    use crate::world::World;
    timeout(Duration::from_secs(18), async {
        let temp = tempfile::tempdir()?;
        let dir = temp.path().join("rail-yard");
        let (x, z) = if let Some(path) = std::env::var_os("KOUSAKA_QA_ORIGINAL_RAILS") {
            export_region_fixture(Path::new(&path), &dir)?;
            (1032, 1032)
        } else {
            let mut w = World::open(&dir)?;
            let p = environment::p;
            w.fixture_blocks(&[
                (p(15, 4, 9), 66, 9),
                (p(16, 4, 9), 66, 1),
                (p(15, 4, 8), 66, 0),
                (p(15, 4, 10), 66, 0),
                (p(14, 4, 9), 69, 13),
            ])?;
            (15, 9)
        };
        {
            let w = World::open(&dir)?;
            for (name, dx) in [("points", 0.5), ("guard", 2.5)] {
                environment::supplies(&w, name, [f64::from(x) + dx, 4., f64::from(z) + 2.5], &[])?;
            }
        }
        let game = Running::start(&dir).await?;
        let mut a = Peer::join(game.addr, "Points").await?;
        let mut b = Peer::join(game.addr, "Guard").await?;
        for p in [&a, &b] {
            assert_eq!((p.at(x, 4, z).id, p.at(x, 4, z).meta), (66, 9));
        }
        a.use_face(x - 1, 4, z, 1).await?;
        for p in [&mut a, &mut b] {
            state(p, [x, 4, z], 66, 6).await?;
        }
        b.dig(x + 1, 4, z).await?;
        a.expect_change([x + 1, 4, z], 0, 0).await?;
        game.stop().await?;
        let game = Running::start(&dir).await?;
        let b = Peer::join(game.addr, "Guard").await?;
        assert_eq!((b.at(x, 4, z).meta, b.at(x + 1, 4, z).id), (6, 0));
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn ordinary_track_keeps_two_connections_when_the_fourth_approach_is_laid() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let temp = tempfile::tempdir()?;
        let game = Running::start(temp.path()).await?;
        let mut a = Peer::join(game.addr, "Fitter").await?;
        let mut b = Peer::join(game.addr, "Surveyor").await?;
        a.travel([15.5, 4., 7.5], false).await?;
        b.travel([16.5, 4., 11.5], false).await?;
        a.select(66, 0).await?;
        for (x, z) in [(15, 9), (15, 8), (15, 10), (14, 9), (16, 9)] {
            a.use_face(x, 3, z, 1).await?;
        }
        for p in [&mut a, &mut b] {
            state(p, [16, 4, 9], 66, 0).await?;
            assert_eq!((p.at(15, 4, 9).meta, p.at(14, 4, 9).meta), (0, 0));
        }
        a.dig(15, 4, 9).await?;
        b.expect_change([15, 4, 9], 0, 0).await?;
        a.use_face(15, 3, 9, 1).await?;
        for p in [&mut a, &mut b] {
            state(p, [15, 4, 9], 66, 6).await?;
            state(p, [16, 4, 9], 66, 1).await?;
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_rail_washes_away_and_both_builders_see_the_recovered_track() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let temp = tempfile::tempdir()?;
        let game = Running::start(temp.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Keeper").await?;
        a.travel([15.5, 4., 7.5], false).await?;
        b.travel([17.5, 4., 12.5], false).await?;
        for (x, block) in [(13, 89), (14, 46), (15, 20), (16, 5)] {
            place(&mut a, block, [x, 3, 9], 1).await?;
            b.change_at([x, 4, 9], block as u8).await?;
            place(&mut a, 66, [x, 4, 9], 1).await?;
        }
        for p in [&mut a, &mut b] {
            state(p, [16, 5, 9], 66, 0).await?;
            for x in 13..16 {
                assert_eq!(p.at(x, 5, 9).id, 0);
            }
        }
        place(&mut a, 66, [15, 3, 10], 1).await?;
        b.expect_change([15, 4, 10], 66, 0).await?;
        place(&mut a, 8, [16, 3, 10], 1).await?;
        let (item, pos) = a.spawned_item((66, 1, 0)).await?;
        assert_eq!(b.spawned_item((66, 1, 0)).await?.0, item);
        // Entity and block updates travel independently. Each builder must see
        // water in place of the rail as well as the recovered rail item.
        for p in [&mut a, &mut b] {
            if !matches!(p.at(15, 4, 10).id, 8 | 9) {
                p.change_at([15, 4, 10], 8).await?;
            }
            assert!(matches!(p.at(15, 4, 10).id, 8 | 9));
        }
        b.travel(
            [f64::from(pos[0]) / 32., 4., f64::from(pos[2]) / 32.],
            false,
        )
        .await?;
        let collector = b.entity;
        for p in [&mut a, &mut b] {
            p.collected(item, collector).await?;
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_piston_moves_track_onto_level_ground_and_drops_it_over_a_hole() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let temp = tempfile::tempdir()?;
        let game = Running::start(temp.path()).await?;
        let mut a = Peer::join(game.addr, "Mason").await?;
        let mut b = Peer::join(game.addr, "Loader").await?;
        a.travel([14.5, 4., 7.5], false).await?;
        b.travel([17.5, 4., 8.5], false).await?;
        redstone::face(&mut a, 90.).await?;
        for (z, kind) in [(8, 66), (11, 28)] {
            place(&mut a, 33, [14, 3, z], 1).await?;
            place(&mut b, kind, [15, 3, z], 1).await?;
            if z == 11 {
                b.dig(16, 3, z).await?;
                a.expect_change([16, 3, z], 0, 0).await?;
            }
            place(&mut a, 69, [14, 3, z + 1], 1).await?;
            b.change_at([14, 4, z + 1], 69).await?;
            b.use_face(14, 4, z + 1, 1).await?;
            for p in [&mut a, &mut b] {
                state(p, [15, 4, z], 34, 5).await?;
                if z == 8 {
                    state(p, [16, 4, z], 66, 0).await?;
                } else {
                    p.spawned_item((28, 1, 0)).await?;
                    assert_eq!(p.at(16, 4, z).id, 0);
                }
            }
        }
        game.stop().await
    })
    .await?
}
