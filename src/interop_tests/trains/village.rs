//! Two keepers compare residents on foot with passengers on a siding.
use super::*;

fn resident(x: f64, z: f64) -> Value {
    encounters::native_mob("Villager", [x, 4., z], &[])
}

fn lanes(dir: &Path) -> Result<()> {
    let mut blocks = vec![];
    let mut group = vec![];
    for x in (0..=12).step_by(2) {
        for z in 0..=14 {
            for y in [4, 5] {
                blocks.push((p(x, y, z), 1, 0));
            }
        }
    }
    for x in (1..=11).step_by(2) {
        for z in [0, 14] {
            for y in [4, 5] {
                blocks.push((p(x, y, z), 1, 0));
            }
        }
        for z in 0..6 {
            blocks.push((p(x, 6, z), 1, 0));
        }
        blocks.push((p(x, 4, 6), 64, 1));
        blocks.push((p(x, 5, 6), 64, 8));
        let center = f64::from(x) + 0.5;
        if x <= 5 {
            for z in 7..14 {
                blocks.push((p(x, 4, z), 66, 0));
            }
            group.push(cart_motion_marker(
                [center, 4.5, if x == 1 { 7.70 } else { 12.47 }],
                [0., 0., -0.16],
                0,
            ));
        }
        group.push(resident(center, if x == 1 { 6.73 } else { 11.5 }));
    }
    group.push(encounters::native_mob(
        "Boat",
        [14., 4.301, 12.75],
        &[(
            "Motion",
            Value::List([0., 0., -0.26].map(Value::Double).to_vec()),
        )],
    ));
    group.push(resident(14., 11.5));
    encounters::seed_entities(dir, group)?;
    let mut w = World::open(dir)?;
    w.fixture_blocks(&blocks)?;
    w.save_time(6000)?;
    for (name, x) in [("driver", 16.5), ("guard", 17.5)] {
        supplies(&w, name, [x, 4., 14.5], &[])?;
    }
    Ok(())
}

#[tokio::test]
async fn seated_residents_leave_their_doors_closed_at_night() -> Result<()> {
    timeout(Duration::from_secs(28), async {
        let dir = tempfile::tempdir()?;
        lanes(dir.path())?;
        let game = Running::with_operators(dir.path(), &["Driver"]).await?;
        let mut a = Peer::join(game.addr, "Driver").await?;
        let mut b = Peer::join(game.addr, "Guard").await?;
        let mut people = HashMap::new();
        for peer in [&mut a, &mut b] {
            let mut observed = HashMap::new();
            for _ in 0..7 {
                let m = peer.mob().await?;
                assert_eq!(m.kind, 120);
                let x = m.pos[0] / 32;
                if x <= 11 {
                    observed.insert(x, m.id);
                }
            }
            assert_eq!(observed.len(), 6);
            if people.is_empty() {
                people = observed;
            } else {
                assert_eq!(people, observed);
            }
            for x in [1, 3, 5] {
                peer.field(people[&x], 0, 4).await?;
                peer.mob_position(people[&x], |[_, y, _]| y == 134).await?;
            }
            peer.expect_drops(5, 3).await?;
            peer.expect_drops(280, 2).await?;
        }
        a.chat("/time set 18000").await?;
        for peer in [&mut a, &mut b] {
            for x in [7, 9, 11] {
                peer.mob_position(people[&x], |[_, _, z]| z < 6 * 32)
                    .await?;
            }
        }
        tokio::time::sleep(Duration::from_millis(1250)).await;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            for x in [1, 3, 5] {
                let id = people[&x];
                assert_eq!(peer.fields[&id][&0] & 4, 4);
                assert_eq!(peer.movement[&id][2], if x == 1 { 240 } else { 393 });
                assert_eq!(peer.at(x, 4, 6).meta, 1);
                assert!(
                    !peer
                        .effects
                        .iter()
                        .any(|&(id, at, _)| id == 1003 && at == [x, 5, 6]),
                    "{:?}",
                    peer.effects
                );
            }
        }
        game.stop().await
    })
    .await?
}

fn settlement(dir: &Path, n: i32) -> Result<()> {
    let mut blocks = vec![];
    let mut group = vec![];
    for i in 0..n {
        let x = 3 + 2 * (i % 4);
        let z = 4 + 3 * (i / 4);
        for dz in -1..=1 {
            blocks.push((p(x, 4, z + dz), 66, 0));
        }
        let x = f64::from(x) + 0.5;
        let z = f64::from(z);
        group.push(cart_motion_marker([x, 4.5, z + 0.48], [0., 0., -0.16], 0));
        group.push(resident(x, z - 0.49));
    }
    encounters::seed_entities(dir, group)?;
    let mut w = World::open(dir)?;
    for i in 0..21 {
        let x = 2 + i / 2;
        let (z, side, roof) = if i % 2 == 0 { (1, 1, 0) } else { (15, 3, 16) };
        blocks.extend([
            (p(x, 4, z), 64, side),
            (p(x, 5, z), 64, 8),
            (p(x, 7, roof), 1, 0),
        ]);
    }
    w.fixture_blocks(&blocks)?;
    for (name, x) in [("driver", 16.5), ("guard", 17.5)] {
        supplies(&w, name, [x, 4., 14.5], &[])?;
    }
    Ok(())
}

#[tokio::test]
async fn mounted_residents_still_count_toward_the_defender_population() -> Result<()> {
    timeout(Duration::from_secs(25), async {
        for n in [15, 16] {
            let dir = tempfile::tempdir()?;
            settlement(dir.path(), n)?;
            let game = Running::start(dir.path()).await?;
            let mut a = Peer::join(game.addr, "Driver").await?;
            let mut b = Peer::join(game.addr, "Guard").await?;
            for peer in [&mut a, &mut b] {
                for _ in 0..n {
                    let m = peer.mob().await?;
                    assert_eq!(m.kind, 120);
                    peer.field(m.id, 0, 4).await?;
                    peer.mob_position(m.id, |[_, y, _]| y == 134).await?;
                }
            }
            // Same opportunity and free destination as the free-roaming control.
            let spawned = game.state.upgrade().unwrap().replay_guardians(66270)?;
            assert_eq!(spawned, n == 16);
            if spawned {
                let g = a.mob().await?;
                assert_eq!((g.id, g.kind, g.meta[&16]), (b.mob().await?.id, 99, 0));
            }
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}

// Observe both subjects on each connection. The rider stays still, the
// pedestrian reaches shelter in small steps before the full position update.
async fn refreshes(peer: &mut Peer, rider: i32, walker: i32) -> Result<()> {
    let mut walking = false;
    let mut seated = false;
    let mut inside = false;
    while !seated || !inside {
        let (packet, id, pos) = peer.next_movement().await?;
        if id == rider && packet == 0x22 {
            assert_eq!(pos, [48, 134, 240]);
            assert!(!seated);
            seated = true;
        }
        if id == walker {
            if packet == 0x22 {
                assert!(walking && pos[2] < 6 * 32);
                assert!(!inside);
                inside = true;
            } else {
                walking = true;
            }
        }
    }
    Ok(())
}

#[tokio::test]
async fn keepers_receive_full_positions_after_short_steps_and_while_seated() -> Result<()> {
    timeout(Duration::from_secs(38), async {
        let dir = tempfile::tempdir()?;
        lanes(dir.path())?;
        let game = Running::with_operators(dir.path(), &["Driver"]).await?;
        let start = std::time::Instant::now();
        let mut a = Peer::join(game.addr, "Driver").await?;
        let mut b = Peer::join(game.addr, "Guard").await?;
        let mut lanes = HashMap::new();
        for peer in [&mut a, &mut b] {
            for _ in 0..7 {
                let m = peer.mob().await?;
                assert_eq!(m.kind, 120);
                let x = m.pos[0] / 32;
                assert_eq!(*lanes.entry(x).or_insert(m.id), m.id);
            }
            peer.field(lanes[&1], 0, 4).await?;
        }
        a.chat("/time set 18000").await?;
        tokio::try_join!(
            refreshes(&mut a, lanes[&1], lanes[&7]),
            refreshes(&mut b, lanes[&1], lanes[&7])
        )?;
        eprintln!(
            "Both keepers received absolute positions after {:?}",
            start.elapsed()
        );
        assert!(start.elapsed() >= Duration::from_secs(19));
        game.stop().await
    })
    .await?
}
