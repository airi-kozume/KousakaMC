//! Music discs, playback range and record-player inventory over protocol 29.
use super::{
    environment::{held, p, supplies},
    *,
};
use crate::{config::Mode, world::World};

const BOX: [i32; 3] = [16, 4, 9];

async fn use_box(player: &mut Peer, at: [i32; 3]) -> Result<()> {
    player.use_face(at[0], at[1] as u8, at[2], 1).await
}

#[tokio::test]
async fn music_collectors_craft_a_jukebox_and_play_each_of_the_eleven_records() -> Result<()> {
    timeout(Duration::from_secs(32), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Collector").await?;
        let mut b = Peer::join(game.addr, "Listener").await?;
        a.step([14.5, 4., 8.5], true).await?;
        b.step([18.5, 4., 8.5], true).await?;
        redstone::place(&mut a, 58, [15, 3, 6], 1).await?;
        a.expect_change([15, 4, 6], 58, 0).await?;
        redstone::craft(&mut a, &[(5, &[1, 2, 3, 4, 6, 7, 8, 9]), (264, &[5])], 84).await?;
        a.use_face(16, 3, 9, 1).await?;
        a.expect_change(BOX, 84, 0).await?;
        b.expect_change(BOX, 84, 0).await?;
        for disc in 2256..=2266 {
            a.set_stack(36, disc, 1, 0).await?;
            a.hotbar = disc;
            use_box(&mut a, BOX).await?;
            for listener in [&mut a, &mut b] {
                listener.expect_change(BOX, 84, 1).await?;
                listener.world_effect(1005, disc.into(), Some(BOX)).await?;
                listener.effects.clear();
            }
            use_box(&mut b, BOX).await?;
            let mut observed = None;
            for listener in [&mut a, &mut b] {
                listener.expect_change(BOX, 84, 0).await?;
                listener.world_effect(1005, 0, Some(BOX)).await?;
                listener.effects.clear();
                let (eid, pos) = listener.spawned_item((disc, 1, 0)).await?;
                let velocity = listener.drop_velocity[&eid];
                assert_eq!(velocity[1], 25);
                assert!((16 * 32 + 4..=16 * 32 + 27).contains(&pos[0]));
                assert!((4 * 32 + 20..=4 * 32 + 43).contains(&pos[1]));
                if let Some(previous) = observed {
                    assert_eq!((eid, pos, velocity), previous);
                }
                observed = Some((eid, pos, velocity));
            }
        }
        game.stop().await?;
        let w = World::open(dir.path())?;
        assert_eq!(
            w.player("collector")?.unwrap().1.slots[36]
                .as_ref()
                .unwrap()
                .id,
            2266
        );
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn overlapping_clicks_release_one_saved_disc_and_breaking_the_box_releases_its_replacement()
-> Result<()> {
    timeout(Duration::from_secs(27), async {
        let temp = tempfile::tempdir()?;
        let dir = temp.path().join("listening-room");
        let imported = std::env::var_os("KOUSAKA_QA_ORIGINAL_RECORD_PLAYER");
        let at = if let Some(source) = &imported {
            export_region_fixture(Path::new(source), &dir)?;
            [1039, 4, 1039]
        } else {
            BOX
        };
        {
            let mut w = World::open_mode(&dir, Some(Mode::Survival))?;
            if imported.is_none() {
                w.fixture_blocks(&[(p(at[0], 4, at[2]), 84, 0)])?;
            }
            supplies(
                &w,
                "owner",
                [at[0] as f64 - 2.5, 4., at[2] as f64 + 0.5],
                &[(2256, 1, 0), (258, 1, 0)],
            )?;
            supplies(
                &w,
                "guest",
                [at[0] as f64 + 3.5, 4., at[2] as f64 + 0.5],
                &[(2266, 1, 0)],
            )?;
        }
        if imported.is_none() {
            let game = Running::configured(&dir, &[], Some(Mode::Survival)).await?;
            let mut a = Peer::join(game.addr, "Owner").await?;
            let mut b = Peer::join(game.addr, "Guest").await?;
            use_box(&mut a, at).await?;
            a.world_effect(1005, 2256, Some(at)).await?;
            b.world_effect(1005, 2256, Some(at)).await?;
            game.stop().await?;
            if let Some(dest) = std::env::var_os("KOUSAKA_QA_LOADED_JUKEBOX") {
                export_region_fixture(&dir, Path::new(&dest))?;
            }
            let w = World::open(&dir)?;
            assert!(w.player("owner")?.unwrap().1.slots[36].is_none());
        }
        let game = Running::configured(&dir, &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Owner").await?;
        let mut b = Peer::join(game.addr, "Guest").await?;
        for peer in [&mut a, &mut b] {
            assert_eq!(peer.at(at[0], 4, at[2]).meta, 1);
            peer.fence().await?;
            assert!(peer.effects.iter().all(|e| e.0 != 1005));
            held(peer, 6, -1, 0).await?;
        }
        tokio::try_join!(use_box(&mut a, at), use_box(&mut b, at))?;
        let first = a.spawned_item((2256, 1, 0)).await?;
        assert_eq!(b.spawned_item((2256, 1, 0)).await?, first);
        for peer in [&mut a, &mut b] {
            peer.world_effect(1005, 0, Some(at)).await?;
            peer.fence().await?;
            assert!(!peer.saw_drop(2256));
        }
        held(&mut b, 0, 2266, 0).await?;
        use_box(&mut b, at).await?;
        a.world_effect(1005, 2266, Some(at)).await?;
        held(&mut a, 1, 258, 0).await?;
        a.dig(at[0], 4, at[2]).await?;
        tokio::time::sleep(Duration::from_millis(650)).await;
        a.dig_status(at[0], 4, at[2], 2).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change(at, 0, 0).await?;
            peer.spawned_item((2266, 1, 0)).await?;
            peer.spawned_item((84, 1, 0)).await?;
        }
        game.stop().await?;
        let w = World::open(&dir)?;
        assert!(w.player("guest")?.unwrap().1.slots[36].is_none());
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn an_unstreamed_listener_hears_a_record_at_sixty_three_blocks_and_a_late_arrival_sees_the_box()
-> Result<()> {
    timeout(Duration::from_secs(16), async {
        let dir = tempfile::tempdir()?;
        let x = f64::from(BOX[0]);
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[(p(BOX[0], 4, BOX[2]), 84, 0)])?;
            supplies(&w, "host", [x - 2., 4., 9.5], &[(2257, 1, 0)])?;
            for (name, dx) in [("near", 63.), ("far", 64.), ("late", 2.)] {
                supplies(&w, name, [x + dx, 4., 9.5], &[])?;
            }
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Host").await?;
        let mut b = Peer::join(game.addr, "Near").await?;
        let mut c = Peer::join(game.addr, "Far").await?;
        assert!(!b.loaded((1, 0)));
        use_box(&mut a, BOX).await?;
        b.world_effect(1005, 2257, Some(BOX)).await?;
        c.fence().await?;
        assert!(c.effects.iter().all(|e| e.0 != 1005));
        let mut d = Peer::join(game.addr, "Late").await?;
        assert_eq!((d.at(16, 4, 9).id, d.at(16, 4, 9).meta), (84, 1));
        d.fence().await?;
        assert!(d.effects.iter().all(|e| e.0 != 1005));
        use_box(&mut d, BOX).await?;
        b.world_effect(1005, 0, Some(BOX)).await?;
        d.world_effect(1005, 0, Some(BOX)).await?;
        game.stop().await
    })
    .await?
}
