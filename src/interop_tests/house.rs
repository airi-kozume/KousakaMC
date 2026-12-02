//! A recorded-seed multiplayer build covering two adjacent Anvil columns.
use super::*;

async fn place(
    peers: &mut [Peer; 2],
    actor: usize,
    base: [i32; 3],
    side: u8,
    target: [i32; 3],
    block: (u8, u8),
) -> Result<()> {
    let [x, y, z] = base;
    peers[actor].select(block.0.into(), block.1.into()).await?;
    peers[actor].use_face(x, y as u8, z, side).await?;
    for peer in peers.iter_mut() {
        peer.expect_change(target, block.0, block.1).await?;
        peer.refresh().await?;
    }
    Ok(())
}

#[tokio::test]
async fn build_visit_and_resume_house_seed_12529() -> Result<()> {
    timeout(Duration::from_secs(60), async {
        let initial_seed = std::env::var("KOUSAKA_QA_SEED")
            .ok()
            .map(|value| value.parse::<u32>())
            .transpose()?
            .unwrap_or(12529);
        eprintln!("House run seed {initial_seed}, initial state fresh four-layer flat world");
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut peers = [
            Peer::join(game.addr, "Mason").await?,
            Peer::join(game.addr, "Glazier").await?,
        ];
        peers[0].travel([15.5, 4., 8.5], false).await?;
        peers[1].travel([17.5, 4., 8.5], false).await?;
        let mut seed = initial_seed;
        let mut build_log = Vec::new();
        for y in 4..=6 {
            for x in 14..=18 {
                for z in 6..=10 {
                    if x != 14 && x != 18 && z != 6 && z != 10 || (x == 16 && z == 6 && y < 6) {
                        continue;
                    }
                    let block = if y == 5 && (x + z) % 2 == 0 {
                        (20, 0)
                    } else {
                        (5, 0)
                    };
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    let actor = (seed >> 31) as usize;
                    let (base, side) = if (x, y, z) == (16, 6, 6) {
                        ([15, 6, 6], 5)
                    } else {
                        ([x, y - 1, z], 1)
                    };
                    place(&mut peers, actor, base, side, [x, y, z], block)
                        .await
                        .with_context(|| {
                            format!(
                                "seed {initial_seed}: actor {actor} placed {block:?} at {x},{y},{z}"
                            )
                        })?;
                    build_log.push(([x, y, z], block));
                }
            }
        }
        for x in 14..=18 {
            for z in 6..=10 {
                let (base, side) = if x == 14 {
                    ([x, 6, z], 1)
                } else {
                    ([x - 1, 7, z], 5)
                };
                place(&mut peers, 1, base, side, [x, 7, z], (5, 0)).await?;
                build_log.push(([x, 7, z], (5, 0)));
            }
        }
        peers[0].select(324, 0).await?;
        peers[0].use_face(16, 3, 6, 1).await?;
        for p in &mut peers {
            p.expect_change([16, 4, 6], 64, 1).await?;
            p.expect_change([16, 5, 6], 64, 8).await?;
            p.refresh().await?;
        }
        place(&mut peers, 1, [16, 3, 8], 1, [16, 4, 8], (89, 0)).await?;
        build_log.extend([
            ([16, 4, 6], (64, 1)),
            ([16, 5, 6], (64, 8)),
            ([16, 4, 8], (89, 0)),
        ]);
        // Walk across zero into negative region coordinates, fly out of view, then return.
        for x in [8.5, -2.5, -14.5, -27.5, -40.5] {
            peers[0].travel([x, 8., 8.5], true).await?;
        }
        peers[0].fence().await?;
        assert!(!peers[0].loaded((1, 0)));
        assert!(peers[0].loaded((-3, 0)));
        // Independently change the house while the first player cannot see it.
        peers[1].use_face(16, 5, 6, 2).await?;
        peers[1].expect_change([16, 4, 6], 64, 5).await?;
        peers[1].expect_change([16, 5, 6], 64, 8).await?;
        for x in [-27.5, -13.5, 0.5, 13.5, 16.5] {
            peers[0].travel([x, 8., 8.5], true).await?;
        }
        peers[0].fence().await?;
        assert_eq!(peers[0].at(16, 4, 6).meta, 5);
        peers[0].travel([15.5, 4., 8.5], false).await?;
        peers[1].travel([17.5, 4., 8.5], false).await?;
        let oven = [15, 4, 7];
        let chest = [17, 4, 7];
        for (actor, p, id) in [(0, oven, 61), (1, chest, 54)] {
            peers[actor].select(id, 0).await?;
            peers[actor].use_face(p[0], 3, p[2], 1).await?;
            for peer in &mut peers {
                peer.expect_change(p, id as u8, 2).await?;
            }
            build_log.push((p, (id as u8, 2)));
        }
        let sand = Some((12, 1, 0));
        let coal = Some((263, 1, 0));
        let glass = Some((20, 1, 0));
        for (actor, item, slot) in [(0, sand, 0), (1, coal, 1)] {
            peers[actor].select(item.unwrap().0, 0).await?;
            let (w, _) = peers[actor].open_container(oven, 2, 3).await?;
            assert_eq!(peers[actor].click(w, 30, 1, item, false).await?.2, item);
            assert!(peers[actor].click(w, slot, 2, None, false).await?.0);
            peers[actor].socket.write_all(&[0x65, w]).await?;
        }
        for peer in &mut peers {
            peer.expect_change(oven, 62, 2).await?;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut mason = Peer::join(game.addr, "Mason").await?;
        let mut glazier = Peer::join(game.addr, "Glazier").await?;
        let (w, _) = mason.open_container(oven, 2, 3).await?;
        loop {
            mason.packet(0x68).await?;
            if mason.contents(w).await?[2] == glass {
                break;
            }
        }
        assert_eq!(mason.click(w, 2, 1, glass, false).await?.2, glass);
        mason.socket.write_all(&[0x65, w]).await?;
        let (wm, _) = mason.open_container(chest, 0, 27).await?;
        let (wg, _) = glazier.open_container(chest, 0, 27).await?;
        assert!(mason.click(wm, 0, 1, None, false).await?.0);
        loop {
            glazier.packet(0x68).await?;
            if glazier.contents(wg).await?[0] == glass {
                break;
            }
        }
        assert_eq!(glazier.click(wg, 0, 1, glass, false).await?.2, glass);
        assert!(glazier.click(wg, 54, 2, None, false).await?.0);
        glazier.socket.write_all(&[0x65, wg]).await?;
        mason.socket.write_all(&[0x65, wm]).await?;
        let window = [17, 4, 9];
        glazier.use_face(17, 3, 9, 1).await?;
        for peer in [&mut mason, &mut glazier] {
            peer.expect_change(window, 20, 0).await?;
        }
        build_log.push((window, (20, 0)));
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        for name in ["Mason", "Glazier", "HouseGuest"] {
            let p = Peer::join(game.addr, name).await?;
            for &([x, y, z], (id, meta)) in &build_log {
                let block = p.at(x, y as u8, z);
                let expected = if [x, y, z] == [16, 4, 6] { 5 } else { meta };
                assert_eq!(
                    (block.id, block.meta),
                    (if [x, y, z] == oven { 62 } else { id as u16 }, expected),
                    "seed {initial_seed} at {x},{y},{z}"
                );
            }
            assert_eq!(p.at(17, 4, 8).light, 14);
        }
        game.stop().await
    })
    .await?
}
use anyhow::Context;
