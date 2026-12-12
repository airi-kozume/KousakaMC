use super::{
    environment::{held, p, supplies},
    *,
};
use crate::{config::Mode, world::World};

async fn painting(peer: &mut Peer, dir: i32) -> Result<(i32, String)> {
    peer.packet(0x19).await?;
    let id = peer.socket.read_i32().await?;
    let name = peer::text(&mut peer.socket).await?;
    for v in [15, 4, 10, dir] {
        assert_eq!(peer.socket.read_i32().await?, v);
    }
    assert!(
        [
            "Kebab",
            "Aztec",
            "Alban",
            "Aztec2",
            "Bomb",
            "Plant",
            "Wasteland"
        ]
        .contains(&name.as_str())
    );
    Ok((id, name))
}

#[tokio::test]
async fn craft_colored_wool_painting_hang_across_chunk_edge_and_recover_after_restart() -> Result<()>
{
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[(p(15, 4, 10), 1, 0), (p(17, 4, 9), 58, 0)])?;
            let mut kit = [(280, 1, 0); 9];
            kit[4] = (35, 1, 12);
            supplies(&w, "maker", [17.5, 4., 10.5], &kit)?;
            supplies(&w, "guest", [18.5, 4., 11.5], &[(321, 1, 0)])?;
        }
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Maker").await?;
        let mut b = Peer::join(g.addr, "Guest").await?;
        let (w, slots) = a.open_container([17, 4, 9], 1, 9).await?;
        for i in 0..9i16 {
            assert!(
                a.click(w, 37 + i, 1 + i * 2, slots[(37 + i) as usize], false)
                    .await?
                    .0
            );
            assert!(a.click(w, 1 + i, 2 + i * 2, None, false).await?.0);
        }
        assert!(a.click(w, 0, 19, Some((321, 1, 0)), false).await?.0);
        assert!(a.click(w, 37, 20, None, false).await?.0);
        a.socket.write_all(&[0x65, w]).await?;
        held(&mut a, 0, 321, 0).await?;
        a.use_face(15, 4, 10, 1).await?;
        a.use_face(15, 4, 10, 5).await?;
        let art = painting(&mut a, 3).await?;
        assert_eq!(painting(&mut b, 3).await?, art);
        b.use_face(15, 4, 10, 5).await?;
        b.fence().await?;
        g.stop().await?;
        if let Some(dest) = std::env::var_os("KOUSAKA_EXPORT_PAINTING") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let g = Running::start(dir.path()).await?;
        let mut b = Peer::join(g.addr, "Guest").await?;
        let mut a = Peer::join(g.addr, "Maker").await?;
        assert_eq!(a.initial_inventory[36], None);
        assert_eq!(b.initial_inventory[36], Some((321, 1, 0)));
        let saved = painting(&mut b, 3).await?;
        assert_eq!(saved.1, art.1);
        assert_eq!(painting(&mut a, 3).await?, saved);
        b.attack(saved.0).await?;
        for peer in [&mut a, &mut b] {
            peer.wait_destroyed(saved.0).await?;
            assert_eq!(peer.drop_of_kind(321).await?.1, (321, 1, 0));
        }
        g.stop().await
    })
    .await?
}

#[tokio::test]
async fn losing_support_drops_creative_painting_for_both_observers() -> Result<()> {
    timeout(Duration::from_secs(16), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Creative))?;
            w.fixture_blocks(&[(p(15, 4, 10), 1, 0)])?;
            supplies(&w, "maker", [15.5, 4., 8.5], &[(321, 1, 0)])?;
            supplies(&w, "guest", [18.5, 4., 11.5], &[])?;
        }
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Maker").await?;
        let mut b = Peer::join(g.addr, "Guest").await?;
        a.use_face(15, 4, 10, 2).await?;
        let art = painting(&mut a, 0).await?;
        assert_eq!(painting(&mut b, 0).await?, art);
        b.dig(15, 4, 10).await?;
        for peer in [&mut a, &mut b] {
            peer.wait_destroyed(art.0).await?;
            assert_eq!(peer.drop_of_kind(321).await?.1, (321, 1, 0));
        }
        g.stop().await
    })
    .await?
}
