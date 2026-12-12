//! Listen to block actions through independent protocol 29 connections.
use super::{
    environment::{held, p, supplies},
    *,
};
use crate::{config::Mode, world::World};

const NOTE: [i32; 3] = [16, 4, 9];

async fn quiet(peers: &mut [&mut Peer]) -> Result<()> {
    tokio::time::sleep(Duration::from_millis(160)).await;
    for peer in peers {
        peer.fence().await?;
        assert!(
            peer.block_actions.is_empty(),
            "unexpected {:?}",
            peer.block_actions
        );
    }
    Ok(())
}

#[tokio::test]
async fn musicians_craft_tune_wrap_mute_and_share_a_saved_note() -> Result<()> {
    timeout(Duration::from_secs(30), async {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path().join("stage");
        if let Some(source) = std::env::var_os("KOUSAKA_QA_ORIGINAL_NOTE") {
            export_region_fixture(Path::new(&source), &dir)?;
        } else {
            let game = Running::start(&dir).await?;
            let mut a = Peer::join(game.addr, "Maker").await?;
            let mut b = Peer::join(game.addr, "Listener").await?;
            a.step([14.5, 4., 8.5], true).await?;
            b.step([18.5, 4., 8.5], true).await?;
            redstone::place(&mut a, 58, [15, 3, 6], 1).await?;
            a.expect_change([15, 4, 6], 58, 0).await?;
            redstone::craft(&mut a, &[(5, &[1, 2, 3, 4, 6, 7, 8, 9]), (331, &[5])], 25).await?;
            a.use_face(16, 3, 9, 1).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change(NOTE, 25, 0).await?;
            }
            a.select(259, 0).await?;
            for step in 1..=26 {
                a.use_face(16, 4, 9, 1).await?;
                for peer in [&mut a, &mut b] {
                    peer.block_action(NOTE, 0, step % 25).await?;
                }
            }
            redstone::place(&mut a, 1, [16, 3, 10], 1).await?;
            redstone::place(&mut a, 1, [16, 4, 10], 1).await?;
            redstone::place(&mut a, 20, [16, 5, 10], 2).await?;
            b.expect_change([16, 5, 9], 20, 0).await?;
            b.use_face(16, 4, 9, 1).await?;
            quiet(&mut [&mut a, &mut b]).await?;
            a.dig(16, 5, 9).await?;
            b.expect_change([16, 5, 9], 0, 0).await?;
            b.use_face(16, 4, 9, 1).await?;
            for peer in [&mut a, &mut b] {
                peer.block_action(NOTE, 0, 3).await?;
            }
            game.stop().await?;
            if let Some(dest) = std::env::var_os("KOUSAKA_QA_SAVED_NOTE") {
                export_region_fixture(&dir, Path::new(&dest))?;
            }
        }
        {
            let w = World::open(&dir)?;
            supplies(&w, "maker", [14.5, 4., 8.5], &[(279, 1, 0)])?;
            supplies(&w, "guest", [18.5, 4., 8.5], &[])?;
        }
        let game = Running::configured(&dir, &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Maker").await?;
        let mut b = Peer::join(game.addr, "Guest").await?;
        for peer in [&mut a, &mut b] {
            let block = peer.at(16, 4, 9);
            assert_eq!((block.id, block.meta), (25, 0));
        }
        quiet(&mut [&mut a, &mut b]).await?;
        b.dig(16, 4, 9).await?;
        b.dig_status(16, 4, 9, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.block_action(NOTE, 0, 3).await?;
        }
        b.use_face(16, 4, 9, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.block_action(NOTE, 0, 4).await?;
        }
        held(&mut a, 0, 279, 0).await?;
        a.dig(16, 4, 9).await?;
        a.dig_status(16, 4, 9, 2).await?;
        for peer in [&mut a, &mut b] {
            peer.block_action(NOTE, 0, 4).await?;
            peer.expect_change(NOTE, 0, 0).await?;
            peer.spawned_item((25, 1, 0)).await?;
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn instrument_follows_the_current_support_and_creative_break_resets_pitch() -> Result<()> {
    timeout(Duration::from_secs(22), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Player").await?;
        let mut b = Peer::join(game.addr, "Guest").await?;
        a.step([14.5, 4., 8.5], true).await?;
        b.step([18.5, 4., 8.5], true).await?;
        let top = [16, 5, 9];
        for (block, instrument) in [(1, 1), (12, 2), (20, 3), (5, 4), (41, 0), (89, 3), (88, 2)] {
            redstone::place(&mut a, block, [16, 3, 9], 1).await?;
            redstone::place(&mut a, 25, NOTE, 1).await?;
            b.expect_change(top, 25, 0).await?;
            a.use_face(16, 5, 9, 1).await?;
            for peer in [&mut a, &mut b] {
                peer.block_action(top, instrument, 1).await?;
            }
            a.dig(16, 5, 9).await?;
            b.expect_change(top, 0, 0).await?;
            a.dig(16, 4, 9).await?;
            b.expect_change(NOTE, 0, 0).await?;
        }
        quiet(&mut [&mut a, &mut b]).await?;
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn two_switches_across_a_chunk_seam_sound_once_per_rising_edge() -> Result<()> {
    timeout(Duration::from_secs(16), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Electrician").await?;
        let mut b = Peer::join(game.addr, "Guest").await?;
        a.step([14.5, 4., 8.5], true).await?;
        b.step([18.5, 4., 8.5], true).await?;
        redstone::place(&mut a, 69, [15, 3, 9], 1).await?;
        let mount = a.change_at([15, 4, 9], 69).await?;
        a.use_face(15, 4, 9, 1).await?;
        a.expect_change([15, 4, 9], 69, mount | 8).await?;
        redstone::place(&mut a, 25, [16, 3, 9], 1).await?;
        b.expect_change(NOTE, 25, 0).await?;
        quiet(&mut [&mut a, &mut b]).await?;
        redstone::place(&mut a, 69, [17, 3, 9], 1).await?;
        for peer in [&mut a, &mut b] {
            peer.block_action(NOTE, 0, 0).await?;
        }
        b.use_face(16, 4, 9, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.block_action(NOTE, 0, 1).await?;
        }
        for x in [17, 15, 17] {
            a.use_face(x, 4, 9, 1).await?;
        }
        quiet(&mut [&mut a, &mut b]).await?;
        a.use_face(15, 4, 9, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.block_action(NOTE, 0, 1).await?;
        }
        quiet(&mut [&mut a, &mut b]).await?;
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn notes_reach_sixty_three_blocks_without_a_subscription_but_not_sixty_four() -> Result<()> {
    timeout(Duration::from_secs(14), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[(p(16, 4, 9), 25, 0)])?;
            for (name, x) in [("maker", 14.), ("near", 79.), ("far", 80.), ("late", 18.)] {
                supplies(&w, name, [x, 4., 9.5], &[])?;
            }
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Maker").await?;
        let mut b = Peer::join(game.addr, "Near").await?;
        let mut c = Peer::join(game.addr, "Far").await?;
        assert!(!b.loaded((1, 0)));
        a.use_face(16, 4, 9, 1).await?;
        b.block_action(NOTE, 0, 1).await?;
        a.block_action(NOTE, 0, 1).await?;
        let mut d = Peer::join(game.addr, "Late").await?;
        quiet(&mut [&mut c, &mut d]).await?;
        d.dig(16, 4, 9).await?;
        for peer in [&mut a, &mut b, &mut d] {
            peer.block_action(NOTE, 0, 1).await?;
        }
        quiet(&mut [&mut c]).await?;
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn listeners_compare_all_surveyed_supports_to_original_instrument_bytes() -> Result<()> {
    timeout(Duration::from_secs(23), async {
        let dir = tempfile::tempdir()?;
        let mut cases = Vec::new();
        let mut blocks = Vec::new();
        for (index, row) in include_str!("../../tests/note-instruments.tsv")
            .lines()
            .enumerate()
        {
            let (material, instrument) = row.split_once('\t').unwrap();
            let x = 12 + (index % 7) as i32;
            let z = 4 + (index / 7) as i32;
            blocks.extend([
                (p(x, 3, z), material.parse::<u8>()?, 0),
                (p(x, 4, z), 25, 0),
            ]);
            cases.push(([x, 4, z], instrument.parse::<u8>()?));
        }
        {
            let mut world = World::open_mode(dir.path(), Some(Mode::Survival))?;
            world.fixture_blocks(&blocks)?;
            supplies(&world, "player", [15.5, 5., 8.5], &[])?;
            supplies(&world, "guest", [17.5, 5., 8.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Player").await?;
        let mut b = Peer::join(game.addr, "Guest").await?;
        for (pos, instrument) in cases {
            a.use_face(pos[0], 4, pos[2], 1).await?;
            for peer in [&mut a, &mut b] {
                peer.block_action(pos, instrument, 1).await?;
            }
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn two_switches_hold_a_note_while_wool_burns_beside_the_instrument() -> Result<()> {
    timeout(Duration::from_secs(16), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            let mut blocks = Vec::new();
            for x in 15..=17 {
                blocks.push((p(x, 4, 9), 1, 0));
                let pair = if x == 16 { (25, 0) } else { (69, 5) };
                blocks.push((p(x, 5, 9), pair.0, pair.1));
            }
            blocks.extend([
                (p(16, 4, 10), 87, 0),
                (p(16, 4, 11), 1, 0),
                (p(16, 5, 11), 35, 0),
            ]);
            w.fixture_blocks(&blocks)?;
            supplies(&w, "keeper", [16.5, 4., 7.5], &[(259, 1, 0)])?;
            supplies(&w, "guest", [18.5, 4., 7.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Keeper").await?;
        let mut b = Peer::join(game.addr, "Guest").await?;
        game.state.upgrade().unwrap().seed_fire(31);
        let note = [16, 5, 9];
        b.use_face(16, 5, 9, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.block_action(note, 1, 1).await?;
        }
        b.use_face(15, 5, 9, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.block_action(note, 1, 1).await?;
        }
        held(&mut a, 0, 259, 0).await?;
        a.use_face(16, 4, 10, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([16, 5, 10], 51, 0).await?;
            peer.expect_change([16, 5, 11], 51, 1).await?;
            assert_eq!(peer.at(16, 5, 9).id, 25);
        }
        quiet(&mut [&mut a, &mut b]).await?;
        for x in [17, 15, 17] {
            b.use_face(x, 5, 9, 1).await?;
            quiet(&mut [&mut a, &mut b]).await?;
        }
        b.use_face(15, 5, 9, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.block_action(note, 1, 1).await?;
        }
        quiet(&mut [&mut a, &mut b]).await?;
        game.stop().await
    })
    .await?
}
