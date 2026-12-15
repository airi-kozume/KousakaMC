//! A rising stem feeds a turnout with an uphill and a downhill branch.
use super::*;

fn graded(dir: &Path, entry: i32) -> Result<()> {
    let mut w = World::open(dir)?;
    let mut blocks = vec![];
    let mut carts = vec![];
    for lane in 0..4 {
        let sign = if lane % 2 == 0 { 1 } else { -1 };
        let x = if sign == 1 { 5 } else { 10 };
        let z = 3 + 8 * (lane / 2);
        let curve = [8, 9, 7, 6][lane as usize];
        blocks.push((p(x, 4, z), 1, 0));
        blocks.push((p(x, 5, z), 66, curve));
        for i in 1..=3 {
            let stem = if i == 1 {
                if sign == 1 { 2 } else { 3 }
            } else {
                1
            };
            blocks.push((
                p(x - sign * i, 4, z),
                if i == 3 && entry != 0 { 27 } else { 66 },
                stem,
            ));
            for arm in [-1, 1] {
                let y = if arm == 1 {
                    4
                } else if i == 1 {
                    5
                } else {
                    6
                };
                for h in 4..y {
                    blocks.push((p(x, h, z + arm * i), 1, 0));
                }
                blocks.push((
                    p(x, y, z + arm * i),
                    if i > 1 && entry != arm { 27 } else { 66 },
                    if i == 1 { 4 } else { 0 },
                ));
            }
        }
        blocks.push((p(x - sign * 4, 4, z), 27, 1));
        let (x, z) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
        carts.push(if entry == 0 {
            cart_marker([x - 3. * f64::from(sign), 4.5, z], 0.4 * f64::from(sign), 0)
        } else {
            cart_motion_marker(
                [
                    x,
                    if entry < 0 { 6.5 } else { 4.5 },
                    z + 2. * f64::from(entry),
                ],
                [0., 0., -0.4 * f64::from(entry)],
                0,
            )
        });
    }
    w.fixture_blocks(&blocks)?;
    for (name, x) in [("driver", 2.5), ("guard", 5.5), ("chief", 7.5)] {
        supplies(&w, name, [x, 4., -8.5], &[])?;
    }
    drop(w);
    encounters::seed_entities(dir, carts)?;
    if let Some(out) = std::env::var_os("KOUSAKA_QA_TURNOUT") {
        std::fs::create_dir_all(&out)?;
        export_region_fixture(dir, &Path::new(&out).join(entry.to_string()))?;
    }
    Ok(())
}

async fn read_carts(peer: &mut Peer, entry: i32) -> Result<Vec<i32>> {
    // Fresh observer positions on the original, sorted by X.
    let expected = match entry {
        -1 => [
            [83, 144, 112],
            [176, 144, 436],
            [336, 144, 436],
            [428, 144, 112],
        ],
        1 => [
            [84, 144, 368],
            [176, 208, 60],
            [336, 208, 60],
            [427, 144, 368],
        ],
        _ => [
            [176, 144, 428],
            [176, 208, 63],
            [336, 144, 428],
            [336, 208, 63],
        ],
    };
    while peer.objects.len() < 4 {
        peer.packet(0x17).await?;
        peer.read_object().await?;
    }
    peer.fence().await?;
    let mut cars = peer
        .objects
        .iter()
        .map(|o| {
            assert_eq!(o.kind, 10);
            assert!(!peer.removed.contains(&o.id));
            (peer.movement[&o.id], o.id)
        })
        .collect::<Vec<_>>();
    cars.sort_unstable();
    assert_eq!(cars.iter().map(|c| c.0).collect::<Vec<_>>(), expected);
    Ok(cars.into_iter().map(|c| c.1).collect())
}

#[tokio::test]
async fn four_graded_turnouts() -> Result<()> {
    timeout(Duration::from_secs(40), async {
        for entry in [0, -1, 1] {
            let dir = tempfile::tempdir()?;
            graded(dir.path(), entry)?;
            let game = Running::start(dir.path()).await?;
            let mut a = Peer::join(game.addr, "Driver").await?;
            // On the rising stem, connect the second observer after motion
            // has begun. Their first position can differ by a tracking step.
            let rolling = if entry == 0 {
                let id = a.object_at(10, [80, 144, 112]).await?.id;
                a.mob_position(id, |pos| pos[0] > 80).await?;
                Some(id)
            } else {
                None
            };
            let mut b = Peer::join(game.addr, "Guard").await?;
            if let Some(id) = rolling {
                for peer in [&mut a, &mut b] {
                    let pos = peer.mob_position(id, |pos| pos == [176, 208, 63]).await?;
                    let start = peer.objects.iter().find(|o| o.id == id).unwrap().pos;
                    eprintln!("Uphill cart spawn {start:?}, tracked stop {pos:?}");
                }
            }
            tokio::time::sleep(Duration::from_millis(2500)).await;
            let mut c = Peer::join(game.addr, "Chief").await?;
            let ids = read_carts(&mut a, entry).await?;
            assert_eq!(ids, read_carts(&mut b, entry).await?);
            assert_eq!(ids, read_carts(&mut c, entry).await?);
            game.stop().await?;
            let game = Running::start(dir.path()).await?;
            let mut returning = Peer::join(game.addr, "Driver").await?;
            read_carts(&mut returning, entry).await?;
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}

fn powered(dir: &Path) -> Result<()> {
    let mut w = World::open(dir)?;
    let mut blocks = vec![
        (p(0, 4, 8), 1, 0),
        (p(1, 4, 9), 69, 5),
        (p(8, 4, 8), 1, 0),
        (p(8, 5, 8), 69, 5),
        (p(3, 4, 8), 1, 0),
        (p(7, 4, 8), 1, 0),
        (p(7, 5, 8), 66, 7),
    ];
    for (x, y, m) in [
        (1, 4, 1),
        (2, 4, 2),
        (3, 5, 1),
        (4, 4, 3),
        (5, 4, 1),
        (6, 4, 2),
    ] {
        blocks.push((p(x, y, 8), 27, m));
    }
    for z in 3..=13 {
        if z == 8 {
            continue;
        }
        let y = if z == 7 {
            5
        } else if z < 7 {
            6
        } else {
            4
        };
        for h in 4..y {
            blocks.push((p(7, h, z), 1, 0));
        }
        let slope = z == 7 || z == 9;
        blocks.push((
            p(7, y, z),
            if slope { 66 } else { 27 },
            if slope { 4 } else { 0 },
        ));
    }
    w.fixture_blocks(&blocks)?;
    for (name, x) in [("driver", 4.5), ("guard", 5.5), ("chief", 3.5)] {
        supplies(&w, name, [x, 4., 10.5], &[])?;
    }
    drop(w);
    encounters::seed_entities(dir, vec![cart_marker([1.5, 4.5, 8.5], 0., 0)])?;
    Ok(())
}

#[tokio::test]
async fn alternating_grades_feed_switch() -> Result<()> {
    timeout(Duration::from_secs(32), async {
        for up in [false, true] {
            let dir = tempfile::tempdir()?;
            powered(dir.path())?;
            if !up && let Some(out) = std::env::var_os("KOUSAKA_QA_TURNOUT") {
                std::fs::create_dir_all(&out)?;
                export_region_fixture(dir.path(), &Path::new(&out).join("powered"))?;
            }
            let game = Running::start(dir.path()).await?;
            let mut a = Peer::join(game.addr, "Driver").await?;
            let mut b = Peer::join(game.addr, "Guard").await?;
            let cart = a.object_at(10, [48, 144, 272]).await?.id;
            assert_eq!(b.object_at(10, [48, 144, 272]).await?.id, cart);
            if up {
                b.use_face(8, 5, 8, 1).await?;
                for peer in [&mut a, &mut b] {
                    peer.expect_change([7, 5, 8], 66, 8).await?;
                }
            }
            a.use_face(1, 4, 9, 1).await?;
            let stop = if up { [240, 208, 203] } else { [240, 144, 344] };
            for peer in [&mut a, &mut b] {
                peer.mob_position(cart, |pos| pos == stop).await?;
                check_power(peer, up);
            }
            let mut c = Peer::join(game.addr, "Chief").await?;
            assert_eq!(c.object_at(10, stop).await?.id, cart);
            check_power(&c, up);
            game.stop().await?;
            let game = Running::start(dir.path()).await?;
            let mut returning = Peer::join(game.addr, "Driver").await?;
            returning.object_at(10, stop).await?;
            check_power(&returning, up);
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}

fn check_power(p: &Peer, up: bool) {
    for (x, meta) in (1..=6).zip([9, 10, 9, 11, 9, 10]) {
        let rail = p.at(x, if x == 3 { 5 } else { 4 }, 8);
        assert_eq!((rail.id, rail.meta), (27, meta));
    }
    assert_eq!(p.at(7, 5, 8).meta, if up { 8 } else { 7 });
    assert_eq!(p.at(8, 5, 8).meta, if up { 13 } else { 5 });
}
