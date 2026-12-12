//! Observe stationary and moving water from the bank and in a channel.
use super::*;
use crate::world::World;
use environment::{p, supplies};
use fastnbt::Value;

fn course(dir: &Path, shape: &str) -> Result<()> {
    let mut w = World::open(dir)?;
    let mut terrain = Vec::new();
    let mut fleet = Vec::new();
    let stationary = [
        ("Motion", Value::List(vec![Value::Double(0.); 3])),
        ("Rotation", Value::List(vec![Value::Float(0.); 2])),
    ];
    if shape == "diagonal" {
        for x in 1..=8 {
            for z in 1..=8 {
                if x + z <= 9 {
                    terrain.push((p(x, 3, z), 9, (x + z - 2) as u8));
                }
            }
        }
        fleet.push(encounters::native_mob("Boat", [3.5, 3.6, 3.5], &stationary));
    } else {
        for (lane, direction) in [(2, 1), (6, -1), (10, 0), (14, 1)] {
            for x in 1..=8 {
                let depth = match direction {
                    1 => x - 1,
                    -1 => 8 - x,
                    _ => 0,
                };
                for side in lane - 1..=lane + 1 {
                    let pos = if shape == "south" {
                        p(side, 3, x)
                    } else {
                        p(x, 3, side)
                    };
                    terrain.push((pos, 9, depth as u8));
                }
            }
            if lane == 14 {
                continue;
            }
            let (x, z) = if shape == "south" {
                (f64::from(lane) + 0.5, 4.5)
            } else {
                (4.5, f64::from(lane) + 0.5)
            };
            if shape == "diamonds" {
                // A stack on the channel bed and two falling stacks either
                // side of the measured item/water contact boundary.
                for (item, height, offset) in
                    [(264, 3.125, 0.), (265, 4.1249, -1.), (266, 4.1251, 1.)]
                {
                    let stack = crate::inventory::Item::new(item, 1, 0);
                    let mut drop = stationary.to_vec();
                    drop.extend([
                        ("Item", Value::Compound(stack.native_stack()?)),
                        ("Health", Value::Short(5)),
                        ("Age", Value::Short(30)),
                        ("OnGround", Value::Byte(i8::from(offset == 0.))),
                    ]);
                    fleet.push(encounters::native_mob(
                        "Item",
                        [x, height, z + offset],
                        &drop,
                    ));
                }
                continue;
            }
            let pos = if shape == "shallow" {
                [if lane == 2 { 6.8 } else { 2.2 }, 3.88, z]
            } else {
                [x, 4.15, z]
            };
            fleet.push(encounters::native_mob("Boat", pos, &stationary));
        }
    }
    w.fixture_blocks(&terrain)?;
    let bank = if shape == "diamonds" { 10. } else { 0. };
    supplies(&w, "sailor", [bank + 4.5, 4., 12.5], &[])?;
    supplies(&w, "mate", [bank + 2.5, 4., 12.5], &[])?;
    drop(w);
    encounters::seed_entities(dir, fleet)?;
    if let Some(out) = std::env::var_os("KOUSAKA_QA_CURRENTS") {
        export_region_fixture(dir, &Path::new(&out).join(shape))?;
    }
    Ok(())
}

async fn flow(shape: &str) -> Result<()> {
    let dir = tempfile::tempdir()?;
    course(dir.path(), shape)?;
    let game = Running::start(dir.path()).await?;
    let (mut a, mut b) = tokio::try_join!(
        Peer::join(game.addr, "Sailor"),
        Peer::join(game.addr, "Mate")
    )?;
    let axis = if shape == "east" { 0 } else { 2 };
    if axis == 0 {
        a.step([4.5, 3., 14.5], true).await?;
    } else {
        // Board one hull and let the flow carry it without paddling.
        a.step([4.5, 4., 8.5], true).await?;
        a.step([4.5, 4., 4.5], true).await?;
        // A chat echo can arrive before the first vehicle update. Board
        // only after the client has received the actual southbound hull.
        let boat = loop {
            if let Some(hull) = a.objects.iter().find(|o| o.kind == 1 && o.pos[0] == 80) {
                break hull.id;
            }
            a.packet(0x17).await?;
            a.read_object().await?;
        };
        a.use_entity(boat).await?;
        a.mounted(boat).await?;
        b.field(a.entity, 0, 4).await?;
    }
    for peer in [&mut a, &mut b] {
        while peer.observed_drops(280).await?.len() < 4 {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        peer.fence().await?;
        let mut lanes = 0;
        for o in peer.objects.iter().filter(|o| o.kind == 1) {
            let lane = (o.pos[2 - axis] - 80) / 128;
            lanes |= 1 << lane;
            let v: Vec<_> = peer
                .velocities
                .iter()
                .filter(|(id, _)| *id == o.id)
                .map(|(_, v)| v[axis])
                .collect();
            assert_eq!(
                peer.removed.contains(&o.id),
                lane != 2,
                "lane {lane} velocity {v:?}"
            );
            match lane {
                0 => assert!(v.iter().any(|u| *u >= 1600) && v.iter().all(|u| *u >= 0)),
                1 => assert!(v.iter().any(|u| *u <= -1600) && v.iter().all(|u| *u <= 0)),
                2 => assert!(v.iter().all(|u| *u == 0)),
                _ => unreachable!(),
            }
        }
        assert_eq!(lanes, 7);
        assert_eq!(peer.observed_drops(5).await?.len(), 6);
        assert_eq!(peer.observed_drops(280).await?.len(), 4);
    }
    if axis == 0 {
        assert_eq!(b.movement[&a.entity], [144, 96, 464]);
    } else {
        // A crash releases the seat through destruction. Only ordinary
        // dismounts and injury exits send a separate attach-to-none packet.
        b.field(a.entity, 0, 0).await?;
        let boat = a
            .objects
            .iter()
            .find(|o| o.kind == 1 && o.pos[0] == 80)
            .unwrap();
        assert!(a.removed.contains(&boat.id) && b.removed.contains(&boat.id));
        assert_eq!(a.mounts, [(a.entity, boat.id)]);
    }
    game.stop().await
}

#[tokio::test]
async fn parallel_channels_move_hulls_in_opposite_directions_and_leave_a_still_control()
-> Result<()> {
    for direction in ["east", "south"] {
        timeout(Duration::from_secs(12), flow(direction)).await??;
    }
    Ok(())
}

#[tokio::test]
async fn diagonal_flow_accelerates_both_axes_equally_before_the_bend() -> Result<()> {
    timeout(Duration::from_secs(9), async {
        let dir = tempfile::tempdir()?;
        course(dir.path(), "diagonal")?;
        let game = Running::start(dir.path()).await?;
        let (mut a, mut b) = tokio::try_join!(
            Peer::join(game.addr, "Sailor"),
            Peer::join(game.addr, "Mate")
        )?;
        tokio::time::sleep(Duration::from_millis(850)).await;
        for peer in [&mut a, &mut b] {
            let hull = peer.object(1, 0).await?;
            peer.fence().await?;
            let samples: Vec<_> = peer
                .velocities
                .iter()
                .filter_map(|(id, [x, _, z])| (*id == hull.id && *x == *z && *x > 0).then_some(*x))
                .collect();
            assert!(
                samples.len() >= 2 && samples.iter().any(|&x| (500..=850).contains(&x)),
                "{samples:?}"
            );
            assert!(!peer.removed.contains(&hull.id));
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn shallow_channels_start_pushing_before_the_hull_gets_any_lift() -> Result<()> {
    timeout(Duration::from_secs(10), async {
        let dir = tempfile::tempdir()?;
        course(dir.path(), "shallow")?;
        let game = Running::start(dir.path()).await?;
        let (mut a, mut b) = tokio::try_join!(
            Peer::join(game.addr, "Sailor"),
            Peer::join(game.addr, "Mate")
        )?;
        tokio::time::sleep(Duration::from_millis(1000)).await;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            let mut lanes = 0;
            for boat in peer.objects.iter().filter(|o| o.kind == 1) {
                let lane = (boat.pos[2] - 80) / 128;
                lanes |= 1 << lane;
                let initial = peer
                    .velocities
                    .iter()
                    .filter(|(id, [_, vy, _])| *id == boat.id && *vy < 0)
                    .map(|(_, v)| v[0])
                    .next();
                match lane {
                    0 => assert!(
                        matches!(initial, Some(110 | 220 | 329 | 436 | 543)),
                        "{initial:?}"
                    ),
                    1 => assert!(
                        matches!(initial, Some(-110 | -220 | -329 | -436 | -543)),
                        "{initial:?}"
                    ),
                    2 => assert!(initial.is_none() || initial == Some(0)),
                    _ => unreachable!(),
                }
                assert!(!peer.removed.contains(&boat.id));
            }
            assert_eq!(lanes, 7);
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn observers_follow_loose_items_along_the_channel_bed_and_resume_the_drift() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let dir = tempfile::tempdir()?;
        course(dir.path(), "diamonds")?;
        for run in 0..2 {
            let game = Running::start(dir.path()).await?;
            let (mut a, mut b) = tokio::try_join!(
                Peer::join(game.addr, "Sailor"),
                Peer::join(game.addr, "Mate")
            )?;
            tokio::time::sleep(Duration::from_millis(if run == 0 { 2100 } else { 700 })).await;
            for peer in [&mut a, &mut b] {
                let mut metals = [[0; 2]; 2];
                for item in 264..=266 {
                    let records = peer.observed_drops(item).await?;
                    assert_eq!(records.len(), 3, "run {run} item {item} {records:?}");
                    let mut lanes = 0;
                    for (id, count, start) in records {
                        let [x, _, z] = peer.movement[&id];
                        assert_eq!(z, start[2]);
                        assert_eq!(count, 1);
                        let lane = z / 128;
                        lanes |= 1 << lane;
                        let direction = [1, -1, 0][lane as usize];
                        if direction == 0 {
                            assert_eq!(x, 144);
                            continue;
                        }
                        let drift = direction * (x - 144);
                        if item != 264 {
                            metals[lane as usize][(item - 265) as usize] = id;
                        }
                        if run == 0 {
                            assert!(
                                (24..=80).contains(&drift),
                                "lane {lane} item {item} drift {drift}"
                            );
                        } else {
                            assert!(direction * (start[0] - 144) >= 24);
                            assert!(direction * (x - start[0]) > 0);
                        }
                    }
                    assert_eq!(lanes, 7);
                }
                peer.fence().await?;
                for ([iron, gold], sign) in metals.into_iter().zip([1, -1]) {
                    let lead = sign * (peer.movement[&iron][0] - peer.movement[&gold][0]);
                    assert!((1..=8).contains(&lead), "item contact lead {lead}");
                }
            }
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}

fn falls(dir: &Path) -> Result<()> {
    let mut w = World::open(dir)?;
    let mut terrain = Vec::new();
    let mut fleet = Vec::new();
    let stationary = [
        ("Motion", Value::List(vec![Value::Double(0.); 3])),
        ("Rotation", Value::List(vec![Value::Float(0.); 2])),
    ];
    for (index, (level, wall)) in [(0, 1), (8, 0), (8, 1), (15, 20)].into_iter().enumerate() {
        let x = 1 + index as i32 * 4;
        for y in 18..=36 {
            for z in 2..=3 {
                terrain.push((p(x, y, z), 9, level));
                terrain.push((p(x + 1, y, z), 9, level));
                if wall != 0 {
                    terrain.push((p(x - 1, y, z), wall, 0));
                }
                if index == 0 {
                    terrain.push((p(x + 2, y, z), 1, 0));
                    terrain.push((p(x + z - 2, y, 1), 1, 0));
                    terrain.push((p(x + z - 2, y, 4), 1, 0));
                }
            }
        }
        fleet.push(encounters::native_mob(
            "Boat",
            [f64::from(x) + 1., 24.5, 3.],
            &stationary,
        ));
        for y in 4..=98 {
            terrain.push((p(x, y, 8), 9, level.max(8)));
            if wall != 0 {
                terrain.push((p(x - 1, y, 8), if index == 0 { 79 } else { wall }, 0));
            }
            terrain.push((p(x, y, 11), 9, 8));
            if index >= 2 {
                terrain.push((p(x - 1, y, 11), 1, 0));
            }
            terrain.push((p(x + 1, y, 11), 9, if index % 2 == 0 { 1 } else { 7 }));
        }
        let mut drop = stationary.to_vec();
        drop.extend([
            (
                "Item",
                Value::Compound(crate::inventory::Item::new(264, 1, 0).native_stack()?),
            ),
            ("Health", Value::Short(5)),
            ("Age", Value::Short(30)),
        ]);
        for z in [8.5, 11.5] {
            fleet.push(encounters::native_mob(
                "Item",
                [f64::from(x) + 0.5, 96., z],
                &drop,
            ));
        }
        // Contain lateral updates at the ledge so water from the
        // neighboring lanes cannot redirect the stacks after a few ticks.
        for edge in [x, x + 1] {
            for z in [13, 15] {
                terrain.push((p(edge, 4, z), 1, 0));
            }
        }
        terrain.push((p(x - 1, 4, 14), 1, 0));
        terrain.push((p(x, 4, 14), 9, if index < 2 { 0 } else { 7 }));
        if index % 2 == 1 {
            terrain.push((p(x + 1, 3, 14), 9, 0));
        } else {
            // A flat open end allows a source to spread horizontally,
            // so close the control channel with a solid bank.
            terrain.push((p(x + 1, 4, 14), 1, 0));
        }
        fleet.push(encounters::native_mob(
            "Item",
            [f64::from(x) + 0.5, 4.125, 14.5],
            &drop,
        ));
    }
    w.fixture_blocks(&terrain)?;
    supplies(&w, "sailor", [8.5, 4., 6.5], &[])?;
    supplies(&w, "mate", [5.5, 4., 6.5], &[])?;
    drop(w);
    encounters::seed_entities(dir, fleet)?;
    if let Some(out) = std::env::var_os("KOUSAKA_QA_CURRENTS") {
        export_region_fixture(dir, &Path::new(&out).join("falls"))?;
    }
    Ok(())
}

#[tokio::test]
async fn waterfalls_and_ledges_move_boats_and_stacks_at_different_rates() -> Result<()> {
    let dir = tempfile::tempdir()?;
    falls(dir.path())?;
    timeout(Duration::from_secs(20), async {
        let game = Running::start(dir.path()).await?;
        let (mut a, mut b) = tokio::try_join!(
            Peer::join(game.addr, "Sailor"),
            Peer::join(game.addr, "Mate")
        )?;
        // Sample the initial lateral drift concurrently. Waiting for one
        // entire spectator trial before starting the next can capture a
        // stack after it crossed into the neighboring outflow.
        async fn observe(peer: &mut Peer) -> Result<()> {
            let mut drops = peer.expect_drops(264, 12).await?;
            let still = drops
                .iter()
                .find(|d| d.2[0] == 48 && d.2[2] == 272)
                .unwrap()
                .0;
            peer.mob_position(still, |p| p[1] <= 2890).await?;
            peer.fence().await?;
            drops.sort_by_key(|d| (d.2[2] / 32, d.2[0]));
            let end: Vec<_> = drops
                .into_iter()
                .map(|(id, _, _)| peer.movement[&id])
                .collect();
            let mut boats: Vec<_> = peer
                .objects
                .iter()
                .filter(|o| o.kind == 1)
                .map(|o| peer.movement[&o.id])
                .collect();
            boats.sort();
            eprintln!("boats {boats:?} drops {end:?}");
            assert_eq!(boats.len(), 4);
            assert!(boats[0][1] > 800 && boats[1][1] > 800);
            assert_eq!(&boats[2..], &[[320, 784, 96], [448, 784, 96]]);
            assert!(end[0][1] > end[2][1] + 30);
            assert_eq!(end[0][1], end[1][1]);
            assert_eq!(end[2][1], end[3][1]);
            for i in 0..2 {
                let fast = end[4 + i];
                let slow = end[6 + i];
                assert!(fast[0] - end[i][0] > slow[0] - end[i + 2][0]);
                assert!(slow[0] > end[i + 2][0] && fast[1] > slow[1] + 30);
                let dry = end[8 + 2 * i];
                let lip = end[9 + 2 * i];
                assert_eq!(dry[0], end[2 * i][0]);
                assert!(lip[0] > end[2 * i + 1][0]);
            }
            Ok(())
        }
        tokio::try_join!(observe(&mut a), observe(&mut b))?;
        game.stop().await
    })
    .await?
}

fn washed_rails(dir: &Path) -> Result<()> {
    let mut w = World::open(dir)?;
    let mut terrain = vec![];
    let mut fleet = vec![];
    for (z, kind, flow, x, y, speed) in [
        (1, 0, 1, 4.5, 3.35, 0.),
        (3, 1, -1, 4.5, 3.35, 0.),
        (5, 2, 0, 4.5, 3.35, 0.2),
        (7, 2, 1, 4.5, 16., 0.2),
        (9, 1, -1, 4.5, 16., 0.2),
        (11, 0, 0, 4.5, 16., 0.2),
        (13, 0, 1, 7.5, 3.35, 1.),
        (15, 0, 0, 4.5, 3.35, 1.),
    ] {
        for i in 1..=8 {
            let depth = match flow {
                1 => i - 1,
                -1 => 8 - i,
                _ => 0,
            };
            terrain.push((p(i, 3, z), 9, depth as u8));
        }
        for (x, y) in [(x, y), (11.5, f64::max(y, 4.35))] {
            fleet.push(encounters::native_mob(
                "Minecart",
                [x, y, f64::from(z) + 0.5],
                &[
                    ("Type", Value::Int(kind)),
                    (
                        "Motion",
                        Value::List([speed, 0., 0.].map(Value::Double).to_vec()),
                    ),
                    ("Rotation", Value::List(vec![Value::Float(0.); 2])),
                    ("OnGround", Value::Byte(i8::from(y < 5. && z != 15))),
                    ("PushX", Value::Double(0.)),
                    ("PushZ", Value::Double(0.)),
                    ("Fuel", Value::Short(0)),
                ],
            ));
        }
    }
    w.fixture_blocks(&terrain)?;
    supplies(&w, "driver", [1.5, 4., -3.5], &[])?;
    supplies(&w, "watcher", [3.5, 4., -3.5], &[])?;
    supplies(&w, "chief", [5.5, 4., -3.5], &[])?;
    drop(w);
    encounters::seed_entities(dir, fleet)?;
    if let Some(path) = std::env::var_os("KOUSAKA_QA_WASHED_RAILS") {
        export_region_fixture(dir, Path::new(&path))?;
    }
    Ok(())
}

async fn check_cart_positions(peer: &mut Peer, settled: bool) -> Result<Vec<i32>> {
    while peer.objects.len() < 16 {
        peer.packet(0x17).await?;
        peer.read_object().await?;
    }
    let mut markers = peer
        .objects
        .iter()
        .map(|c| (c.pos[2], c.pos[0], c.id, c.kind))
        .collect::<Vec<_>>();
    markers.sort_unstable();
    let landing = [
        (144, 368),
        (144, 368),
        (150, 374),
        (247, 469),
        (247, 469),
        (247, 469),
        (252, 380),
        (169, 393),
    ];
    for (i, &(z, _, id, kind)) in markers.iter().enumerate() {
        assert_eq!(z, 48 + 64 * (i / 2) as i32);
        assert_eq!(kind, [10, 11, 12, 12, 11, 10, 10, 10][i / 2]);
        let (wet, dry) = landing[i / 2];
        let pos = if i % 2 == 0 {
            [wet, 107, z]
        } else {
            [dry, 139, z]
        };
        if settled {
            assert_eq!(peer.movement[&id], pos);
        } else {
            timeout(Duration::from_secs(5), peer.mob_position(id, |p| p == pos))
                .await
                .unwrap_or_else(|_| {
                    panic!(
                        "cart at z={z} missed {pos:?}, last {:?}",
                        peer.movement.get(&id)
                    )
                })?;
        }
    }
    Ok(markers.into_iter().map(|(_, _, id, _)| id).collect())
}

#[tokio::test]
async fn unrailed_carts_brake_on_both_water_beds_and_dry_grass() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let temp = tempfile::tempdir()?;
        washed_rails(temp.path())?;
        let game = Running::start(temp.path()).await?;
        let mut a = Peer::join(game.addr, "Driver").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        let ids = check_cart_positions(&mut a, false).await?;
        assert_eq!(ids, check_cart_positions(&mut b, false).await?);
        let mut c = Peer::join(game.addr, "Chief").await?;
        assert_eq!(ids, check_cart_positions(&mut c, true).await?);
        game.stop().await?;
        let game = Running::start(temp.path()).await?;
        for name in ["Driver", "Watcher"] {
            let mut peer = Peer::join(game.addr, name).await?;
            check_cart_positions(&mut peer, true).await?;
        }
        game.stop().await
    })
    .await?
}

fn web_vehicle(name: &str, pos: [f64; 3], speed: f64, kind: i32) -> Value {
    encounters::native_mob(
        name,
        pos,
        &[
            ("Type", Value::Int(kind)),
            (
                "Motion",
                Value::List([speed, 0., 0.].map(Value::Double).to_vec()),
            ),
            ("Rotation", Value::List(vec![Value::Float(0.); 2])),
            ("OnGround", Value::Byte(0)),
            ("Items", Value::List(vec![])),
            ("PushX", Value::Double(0.)),
            ("PushZ", Value::Double(0.)),
            ("Fuel", Value::Short(0)),
        ],
    )
}

fn vehicle_web(dir: &Path, boat: bool) -> Result<()> {
    let mut w = World::open(dir)?;
    let mut terrain = vec![];
    let mut fleet = vec![];
    let (name, half, floor) = if boat {
        ("Boat", 0.75, 4.301)
    } else {
        ("Minecart", 0.49, 4.351)
    };
    for z in [2, 6, 10, 14] {
        for x in [2, 6, 10, 14] {
            if z == 2 {
                for y in 5..=8 {
                    terrain.push((p(x, y, z), 30, 0));
                }
            } else if x < 14 && z < 14 {
                terrain.push((p(x, if z == 6 { 5 } else { 4 }, z), 30, 0));
            }
            let center = f64::from(x) + 0.5;
            // One edge penetrates 0.0015 blocks, the other only 0.0005.
            let (cx, y, speed) = match (z, x) {
                (_, 2) => (center, 16., 0.),
                (_, 6) => (center, 8.5, 0.),
                (2, 10) => (10. - half + 0.0015, 8.5, 0.),
                (2, 14) => (14. - half + 0.0005, 8.5, 0.),
                _ => (center, floor, 0.24),
            };
            fleet.push(web_vehicle(
                name,
                [cx, y, f64::from(z) + 0.5],
                speed,
                ((z + x) / 4) % 3,
            ));
        }
    }
    w.fixture_blocks(&terrain)?;
    for (name, x) in [("driver", 4.5), ("watcher", 6.5), ("chief", 8.5)] {
        supplies(&w, name, [x, 4., 4.5], &[])?;
    }
    drop(w);
    encounters::seed_entities(dir, fleet)?;
    if let Some(out) = std::env::var_os("KOUSAKA_QA_WEB_VEHICLES") {
        export_region_fixture(
            dir,
            &Path::new(&out).join(if boat { "boat" } else { "cart" }),
        )?;
    }
    Ok(())
}

async fn web_ids(peer: &mut Peer) -> Result<Vec<i32>> {
    while peer.objects.len() < 16 {
        peer.packet(0x17).await?;
        peer.read_object().await?;
    }
    let mut ids: Vec<_> = peer
        .objects
        .iter()
        .map(|v| (v.pos[2], v.pos[0], v.id))
        .collect();
    ids.sort_unstable();
    Ok(ids.into_iter().map(|(_, _, id)| id).collect())
}

#[tokio::test]
async fn webbed_vehicles_slow_on_contact_and_fall_after_release() -> Result<()> {
    timeout(Duration::from_secs(35), async {
        for boat in [true, false] {
            let floor = if boat { 137 } else { 139 };
            let temp = tempfile::tempdir()?;
            vehicle_web(temp.path(), boat)?;
            let game = Running::start(temp.path()).await?;
            let mut a = Peer::join(game.addr, "Driver").await?;
            let mut b = Peer::join(game.addr, "Watcher").await?;
            let ids = web_ids(&mut a).await?;
            assert_eq!(ids, web_ids(&mut b).await?);
            for peer in [&mut a, &mut b] {
                peer.mob_position(ids[12], |v| v[1] == floor).await?;
            }
            tokio::time::sleep(Duration::from_millis(1900)).await;
            let mut c = Peer::join(game.addr, "Chief").await?;
            assert_eq!(ids, web_ids(&mut c).await?);
            for peer in [&mut a, &mut b, &mut c] {
                peer.fence().await?;
                for (i, &id) in ids.iter().enumerate() {
                    let [x, y, z] = peer.movement[&id];
                    let range = match i {
                        0 => 282..=298,
                        1 | 2 => 257..=272,
                        4 => 172..=188,
                        5 => 186..=202,
                        8 | 9 => 148..=169,
                        _ => floor..=floor,
                    };
                    assert!(range.contains(&y), "{boat} lane {i} at {x} {y} {z}");
                    if i >= 4 && i % 4 >= 2 {
                        assert_eq!(
                            x,
                            match i {
                                10 => 344,
                                6 | 14 => 351,
                                _ => 479,
                            }
                        );
                    }
                }
            }
            game.stop().await?;
            let game = Running::start(temp.path()).await?;
            let mut a = Peer::join(game.addr, "Driver").await?;
            let mut b = Peer::join(game.addr, "Watcher").await?;
            let ids = web_ids(&mut a).await?;
            assert_eq!(ids, web_ids(&mut b).await?);
            assert!(a.movement[&ids[4]][1] > 165);
            a.dig(2, 5, 6).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([2, 5, 6], 0, 0).await?;
                peer.mob_position(ids[4], |v| v[1] == floor).await?;
                assert!(peer.movement[&ids[5]][1] > 180);
            }
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}

#[derive(Clone, Copy, PartialEq)]
enum RailEnd {
    Web,
    Steps,
    Incline,
    Landing,
}

fn rail_end(dir: &Path, course: RailEnd) -> Result<()> {
    let elevated = course == RailEnd::Steps;
    let mut w = World::open(dir)?;
    let mut terrain = vec![];
    let mut fleet = vec![];
    for z in (0..16).step_by(2) {
        if course == RailEnd::Landing {
            for x in [1, 2, 3, 4, 5, 10, 11, 12, 13, 14] {
                terrain.push((p(x, 4, z), 66, 1));
            }
            let height = [4.5, 5.999, 6., 6.04, 7., 8., 16., 32.][(z / 2) as usize];
            for (x, speed) in [(2.5, 0.22), (13.5, -0.22)] {
                fleet.push(web_vehicle(
                    "Minecart",
                    [x, height, f64::from(z) + 0.5],
                    speed,
                    0,
                ));
            }
            continue;
        }
        if course == RailEnd::Incline {
            for x in 1..=3 {
                terrain.push((p(x, 4, z), 66, 1));
            }
            for x in [5, 6, 7, 12, 13, 14] {
                terrain.push((p(x, 4, z), 1, 0));
                if x >= 12 {
                    terrain.push((p(x, 5, z), 66, 1));
                }
            }
            for x in [4, 11] {
                terrain.push((p(x, 4, z), 66, 2));
            }
            let speed = [0.25, 0.30, 0.24, 0.28, 0.32, 0.36, 0.40, 0.44][(z / 2) as usize];
            for (x, y, v) in [(3.5, 4.5, speed), (12.5, 5.5, -speed)] {
                fleet.push(web_vehicle("Minecart", [x, y, f64::from(z) + 0.5], v, 0));
            }
            continue;
        }
        for x in [1, 2, 3, 4, 11, 12, 13, 14] {
            if elevated {
                terrain.push((p(x, 10, z), 1, 0));
            }
            terrain.push((p(x, if elevated { 11 } else { 4 }, z), 66, 1));
        }
        if elevated {
            for x in 5..=10 {
                terrain.push((p(x, 10 - (z / 2) as u8, z), 1, 0));
            }
            for (x, v) in [(4.95, 0.2), (11.05, -0.2)] {
                fleet.push(web_vehicle("Minecart", [x, 11.5, f64::from(z) + 0.5], v, 0));
            }
            continue;
        }
        terrain.push((p(5, if z < 8 { 4 } else { 5 }, z), 30, 0));
        if z >= 8 {
            terrain.push((p(10, 4, z), 30, 0));
        }
        let speed = [0.20, 0.26, 0.32, 0.40][(z % 8 / 2) as usize];
        let [east, west] = match z {
            2 => [1, 2],
            4 | 6 => [2, 2],
            8 => [1, 0],
            _ => [0, 0],
        };
        for (x, v, kind) in [(2.5, speed, east), (13.5, -speed, west)] {
            fleet.push(web_vehicle(
                "Minecart",
                [x, 4.5, f64::from(z) + 0.5],
                v,
                kind,
            ));
        }
    }
    w.fixture_blocks(&terrain)?;
    for (name, x) in [("driver", 2.5), ("watcher", 5.5), ("chief", 7.5)] {
        supplies(&w, name, [x, 4., -8.5], &[])?;
    }
    drop(w);
    encounters::seed_entities(dir, fleet)?;
    if let Some(out) = std::env::var_os("KOUSAKA_QA_WEB_RAILS") {
        export_region_fixture(
            dir,
            &Path::new(&out).join(match course {
                RailEnd::Web => "web",
                RailEnd::Steps => "steps",
                RailEnd::Incline => "incline",
                RailEnd::Landing => "landing",
            }),
        )?;
    }
    Ok(())
}

async fn rail_stops(peer: &mut Peer, ids: &[i32], course: RailEnd) -> Result<()> {
    let endpoints = [
        (146, 144),
        (345, 139),
        (151, 144),
        (370, 144),
        (145, 144),
        (356, 144),
        (145, 144),
        (348, 139),
        (166, 139),
        (365, 144),
        (170, 139),
        (360, 144),
        (179, 139),
        (358, 144),
        (187, 139),
        (359, 144),
    ];
    peer.fence().await?;
    for (i, &id) in ids.iter().enumerate() {
        let (x, y) = if course == RailEnd::Incline {
            let x = [
                168, 327, 173, 322, 166, 330, 169, 327, 173, 328, 176, 319, 183, 324, 181, 323,
            ][i];
            (x, if i % 2 == 0 { 171 } else { 139 })
        } else if course == RailEnd::Landing {
            let east = [197, 197, 198, 197, 197, 196, 195, 212][i / 2];
            (if i % 2 == 0 { east } else { 511 - east }, 139)
        } else if course == RailEnd::Steps {
            let east = [177, 179, 179, 180, 180, 181, 181, 181][i / 2];
            (
                if i % 2 == 0 { east } else { 511 - east },
                363 - 32 * (i / 2) as i32,
            )
        } else {
            endpoints[i]
        };
        assert_eq!(
            peer.movement[&id],
            [x, y, 16 + 64 * (i / 2) as i32],
            "cart {i}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn leading_edge_of_cart_catches_a_web_before_the_rail_ends() -> Result<()> {
    timeout(Duration::from_secs(35), async {
        for course in [
            RailEnd::Web,
            RailEnd::Steps,
            RailEnd::Incline,
            RailEnd::Landing,
        ] {
            let dir = tempfile::tempdir()?;
            rail_end(dir.path(), course)?;
            let game = Running::start(dir.path()).await?;
            let mut a = Peer::join(game.addr, "Driver").await?;
            let mut b = Peer::join(game.addr, "Watcher").await?;
            let ids = web_ids(&mut a).await?;
            assert_eq!(ids, web_ids(&mut b).await?);
            if course == RailEnd::Landing {
                // The Y=32 launch settles within six millionths of a packed
                // position boundary. Its last visible step takes 65 ticks.
                a.mob_position(ids[14], |pos| pos == [212, 139, 464])
                    .await?;
            } else {
                tokio::time::sleep(Duration::from_secs(3)).await;
            }
            let mut c = Peer::join(game.addr, "Chief").await?;
            assert_eq!(ids, web_ids(&mut c).await?);
            for peer in [&mut a, &mut b, &mut c] {
                rail_stops(peer, &ids, course).await?;
            }
            game.stop().await?;
            let game = Running::start(dir.path()).await?;
            for name in ["Driver", "Watcher"] {
                let mut peer = Peer::join(game.addr, name).await?;
                let ids = web_ids(&mut peer).await?;
                rail_stops(&mut peer, &ids, course).await?;
            }
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}
