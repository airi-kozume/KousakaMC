//! Build real obsidian frames across region seams and verify both players' worlds.
use super::*;
use crate::{config::Mode, world::World};

#[tokio::test]
async fn two_builders_restore_a_cross_region_nether_frame_and_lose_the_portal_together()
-> Result<()> {
    timeout(Duration::from_secs(34), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Creative))?;
            environment::supplies(&w, "mason", [511.5, 4., 5.5], &[])?;
            environment::supplies(&w, "lighter", [512.5, 4., 10.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Mason").await?;
        let mut b = Peer::join(game.addr, "Lighter").await?;
        a.select(49, 0).await?;
        b.select(49, 0).await?;
        for x in 510..=513 {
            a.use_face(x, 3, 8, 1).await?;
            b.expect_change([x, 4, 8], 49, 0).await?;
        }
        for y in 5..=8 {
            for (p, x) in [(&mut a, 510), (&mut b, 513)] {
                p.use_face(x, y - 1, 8, 1).await?;
                p.expect_change([x, i32::from(y), 8], 49, 0).await?;
            }
        }
        for x in 511..=512 {
            a.use_face(x - 1, 8, 8, 5).await?;
            b.expect_change([x, 8, 8], 49, 0).await?;
        }
        b.select(259, 0).await?;
        b.use_face(512, 4, 8, 1).await?;
        for p in [&mut a, &mut b] {
            for y in 5..=7 {
                for x in 511..=512 {
                    p.expect_change([x, y, 8], 90, 0).await?;
                }
            }
            p.fence().await?;
            assert_eq!(p.at(512, 6, 8).light, 11);
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Mason").await?;
        let mut b = Peer::join(game.addr, "Lighter").await?;
        for p in [&mut a, &mut b] {
            for y in 5..=7 {
                for x in 511..=512 {
                    assert_eq!(p.at(x, y, 8).id, 90);
                }
            }
        }
        for (x, y) in [(510, 4), (510, 8), (513, 4), (513, 8)] {
            a.dig(x, y, 8).await?;
            b.expect_change([x, i32::from(y), 8], 0, 0).await?;
        }
        b.fence().await?;
        assert_eq!(b.at(511, 6, 8).id, 90);
        a.dig(510, 6, 8).await?;
        for p in [&mut a, &mut b] {
            for y in 5..=7 {
                for x in 511..=512 {
                    p.expect_change([x, y, 8], 0, 0).await?;
                }
            }
            p.fence().await?;
            assert_eq!(p.at(512, 6, 8).light, 0);
        }
        a.select(49, 0).await?;
        a.use_face(510, 5, 8, 1).await?;
        b.expect_change([510, 6, 8], 49, 0).await?;
        b.use_face(511, 4, 8, 1).await?;
        for p in [&mut a, &mut b] {
            p.expect_change([512, 7, 8], 90, 0).await?;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let c = Peer::join(game.addr, "Mason").await?;
        assert_eq!((c.at(510, 4, 8).id, c.at(512, 7, 8).id), (0, 90));
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn an_incomplete_z_frame_lights_a_fire_then_survival_players_complete_it() -> Result<()> {
    timeout(Duration::from_secs(22), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            let mut edges = Vec::new();
            for y in 5..=7 {
                for z in [-2, 1] {
                    edges.push((environment::p(8, y, z), 49, 0));
                }
            }
            for z in [-1, 0] {
                edges.push((environment::p(8, 4, z), 49, 0));
            }
            w.fixture_blocks(&edges)?;
            environment::supplies(&w, "smith", [5.5, 4., -0.5], &[(259, 1, 0)])?;
            environment::supplies(&w, "mason", [10.5, 4., -0.5], &[(49, 3, 0)])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Smith").await?;
        let mut b = Peer::join(game.addr, "Mason").await?;
        a.use_face(8, 4, -1, 1).await?;
        b.expect_change([8, 5, -1], 51, 0).await?;
        // Extinguish the failed attempt before completing the top.
        a.dig_status(8, 4, -1, 0).await?;
        b.expect_change([8, 5, -1], 0, 0).await?;
        // Use a corner to support the two upper edge blocks.
        b.use_face(8, 7, -2, 1).await?;
        b.expect_change([8, 8, -2], 49, 0).await?;
        b.use_face(8, 8, -2, 3).await?;
        b.expect_change([8, 8, -1], 49, 0).await?;
        b.use_face(8, 8, -1, 3).await?;
        a.expect_change([8, 8, 0], 49, 0).await?;
        a.use_face(8, 4, 0, 1).await?;
        for p in [&mut a, &mut b] {
            p.expect_change([8, 7, -1], 90, 0).await?;
        }
        game.stop().await?;
        let w = World::open(dir.path())?;
        assert_eq!(
            w.player("smith")?.unwrap().1.slots[36]
                .as_ref()
                .unwrap()
                .damage,
            2
        );
        assert!(w.player("mason")?.unwrap().1.slots[36].is_none());
        Ok(())
    })
    .await?
}
