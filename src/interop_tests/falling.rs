//! Protocol 29 uses separate object IDs for sand and gravel.
use super::{
    environment::{held, p, supplies},
    *,
};
use crate::{config::Mode, world::World};

#[tokio::test]
async fn dig_out_a_stack_watch_the_objects_then_resume_both_falls_after_shutdown() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Creative))?;
            w.fixture_blocks(&[
                (p(16, 21, 8), 1, 0),
                (p(16, 22, 8), 12, 0),
                (p(16, 23, 8), 13, 0),
            ])?;
            supplies(&w, "miner", [14.5, 20., 8.5], &[])?;
            supplies(&w, "watcher", [18.5, 20., 8.5], &[])?;
        }
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Miner").await?;
        let mut b = Peer::join(g.addr, "Watcher").await?;
        a.dig(16, 21, 8).await?;
        for (kind, y) in [(70, 22), (71, 23)] {
            let body = a.object(kind, 0).await?;
            assert_eq!(body, b.object(kind, 0).await?);
            assert_eq!(body.pos, [528, 32 * y + 16, 272]);
            for peer in [&mut a, &mut b] {
                assert_eq!(peer.velocity(body.id).await?, [0; 3]);
                peer.expect_change([16, y, 8], 0, 0).await?;
            }
        }
        g.stop().await?;
        if let Some(dest) = std::env::var_os("KOUSAKA_EXPORT_FALL") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Miner").await?;
        let mut b = Peer::join(g.addr, "Visitor").await?;
        for (kind, y, tile) in [(70, 4, 12), (71, 5, 13)] {
            let body = a.object(kind, 0).await?;
            assert!(body.pos[1] > 6 * 32);
            for peer in [&mut a, &mut b] {
                let entity = peer.object(kind, 0).await?;
                assert_eq!(entity.id, body.id);
                peer.wait_destroyed(body.id).await?;
                peer.expect_change([16, y, 8], tile, 0).await?;
                assert!(!peer.saw_drop(tile as i16));
            }
        }
        g.stop().await?;
        let g = Running::start(dir.path()).await?;
        let mut b = Peer::join(g.addr, "Watcher").await?;
        b.fence().await?;
        assert_eq!(b.at(16, 4, 8).id, 12);
        assert_eq!(b.at(16, 5, 8).id, 13);
        for y in 21..=23 {
            assert_eq!(b.at(16, y, 8).id, 0);
        }
        assert!(b.objects.iter().all(|o| !matches!(o.kind, 70 | 71)));
        g.stop().await
    })
    .await?
}
#[tokio::test]
async fn sand_turns_into_items_on_a_torch_and_half_slab_but_replaces_water() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[
                (p(15, 8, 8), 1, 0),
                (p(15, 8, 10), 1, 0),
                (p(15, 8, 12), 1, 0),
                (p(16, 4, 8), 50, 5),
                (p(16, 4, 10), 44, 0),
                (p(16, 4, 12), 9, 0),
                (p(15, 4, 12), 1, 0),
                (p(17, 4, 12), 1, 0),
                (p(16, 4, 11), 1, 0),
                (p(16, 4, 13), 1, 0),
            ])?;
            supplies(&w, "miner", [12.5, 4., 10.5], &[(12, 3, 0)])?;
            supplies(&w, "watcher", [20.5, 4., 10.5], &[])?;
        }
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Miner").await?;
        let mut b = Peer::join(g.addr, "Watcher").await?;
        held(&mut a, 0, 12, 0).await?;
        for z in [8, 10, 12] {
            a.use_face(15, 8, z, 5).await?;
            let body = a.object(70, 0).await?;
            assert_eq!(b.object(70, 0).await?, body);
            for peer in [&mut a, &mut b] {
                peer.wait_destroyed(body.id).await?;
                if z == 12 {
                    peer.expect_change([16, 4, z], 12, 0).await?;
                } else {
                    assert_eq!(peer.drop_of_kind(12).await?.1, (12, 1, 0));
                }
                peer.objects.clear();
            }
        }
        g.stop().await?;
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Miner").await?;
        assert_eq!(a.initial_inventory[36], None);
        assert_eq!(a.at(16, 4, 8).id, 50);
        assert_eq!(a.at(16, 4, 10).id, 44);
        assert_eq!(a.at(16, 4, 12).id, 12);
        a.expect_drops(12, 2).await?;
        g.stop().await
    })
    .await?
}
