//! Independent players drive trains across chunk seams and reopen their native saves.
use super::*;
use crate::world::World;
use environment::{p, supplies};
use fastnbt::Value;
use std::collections::HashMap;

#[tokio::test]
async fn two_observers_recover_carts_with_large_native_motion() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        let lanes = [
            (2, 4.),
            (4, 10.),
            (6, 10.0001),
            (8, -10.),
            (10, -10.0001),
            (12, 1e100),
        ];
        {
            let mut w = World::open(dir.path())?;
            let mut track = Vec::new();
            for (z, _) in lanes {
                track.extend((-35..=55).map(|x| (p(x, 4, z), 66, 1)));
            }
            w.fixture_blocks(&track)?;
            for name in ["driver", "guard"] {
                supplies(&w, name, [12., 4., 14.5], &[])?;
            }
        }
        encounters::seed_entities(
            dir.path(),
            lanes
                .iter()
                .map(|&(z, speed)| {
                    encounters::native_mob(
                        "Minecart",
                        [10.5, 4.5, f64::from(z) + 0.5],
                        &[
                            ("Type", Value::Int(0)),
                            (
                                "Motion",
                                Value::List([speed, 0., 0.].map(Value::Double).to_vec()),
                            ),
                            ("Rotation", Value::List(vec![Value::Float(0.); 2])),
                        ],
                    )
                })
                .collect(),
        )?;
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_TRAIN_LANES") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Driver").await?;
        let mut b = Peer::join(game.addr, "Guard").await?;
        for peer in [&mut a, &mut b] {
            for (z, speed) in lanes {
                let fixed_z = z * 32 + 16;
                while !peer
                    .objects
                    .iter()
                    .any(|o| o.kind == 10 && o.pos[2] == fixed_z)
                {
                    peer.packet(0x17).await?;
                    peer.read_object().await?;
                }
                let id = peer
                    .objects
                    .iter()
                    .find(|o| o.kind == 10 && o.pos[2] == fixed_z)
                    .unwrap()
                    .id;
                if speed.abs() <= 10. {
                    peer.mob_position(id, |v| {
                        if speed == 10. {
                            v[0] > 44 * 32
                        } else if speed < 0. {
                            v[0] < -23 * 32
                        } else {
                            v[0] > 16 * 32
                        }
                    })
                    .await?;
                } else {
                    peer.fence().await?;
                    assert_eq!(peer.movement[&id], [336, 144, fixed_z]);
                }
            }
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_furnace_cart_pushes_a_passenger_past_a_parked_cart_on_the_parallel_line() -> Result<()> {
    timeout(Duration::from_secs(21), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open(dir.path())?;
            let track = [9, 10]
                .into_iter()
                .flat_map(|z| (10..42).map(move |x| (p(x, 4, z), 66, 1)))
                .collect::<Vec<_>>();
            w.fixture_blocks(&track)?;
            for (name, x, z) in [
                ("passenger", 17., 7.),
                ("stoker", 12.5, 11.5),
                ("clerk", 22., 12.5),
            ] {
                supplies(&w, name, [x, 4., z], &[])?;
            }
        }
        let game = Running::start(dir.path()).await?;
        let mut b = Peer::join(game.addr, "Passenger").await?;
        let mut a = Peer::join(game.addr, "Stoker").await?;
        b.select(328, 0).await?;
        b.use_face(17, 4, 9, 1).await?;
        let coach = b.object(10, 0).await?.id;
        b.use_entity(coach).await?;
        b.mounted(coach).await?;
        a.field(b.entity, 0, 4).await?;
        a.travel([21.5, 4., 12.5], false).await?;
        a.select(342, 0).await?;
        a.use_face(21, 4, 10, 1).await?;
        let parked = a.object(11, 0).await?.id;
        a.travel([12.5, 4., 11.5], false).await?;
        a.select(343, 0).await?;
        a.use_face(14, 4, 9, 1).await?;
        let engine = a.object(12, 0).await?.id;
        a.select(263, 0).await?;
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_UNLIT_TRAIN") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        a.use_entity(engine).await?;
        for peer in [&mut a, &mut b] {
            peer.field(engine, 16, 1).await?;
            peer.mob_position(coach, |v| v[0] >= 22 * 32).await?;
            peer.mob_position(engine, |v| v[0] >= 21 * 32).await?;
            assert_eq!(peer.movement[&parked], [688, 144, 336]);
        }
        let mut late = Peer::join(game.addr, "Clerk").await?;
        late.field(b.entity, 0, 4).await?;
        late.mob_position(b.entity, |v| v[0] >= 22 * 32 && v[1] == 118)
            .await?;
        for (kind, id) in [(10, coach), (11, parked), (12, engine)] {
            assert_eq!(late.object(kind, 0).await?.id, id);
        }
        game.stop().await?;
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_TRAIN_EXPORT") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let game = Running::start(dir.path()).await?;
        let mut b = Peer::join(game.addr, "Passenger").await?;
        let coach = b.object(10, 0).await?;
        let engine = b.object(12, 0).await?;
        assert!(coach.pos[0] > engine.pos[0] && engine.pos[0] >= 21 * 32);
        assert_eq!(b.object(11, 0).await?.pos, [688, 144, 336]);
        b.travel([f64::from(coach.pos[0]) / 32., 4., 7.5], false)
            .await?;
        b.use_entity(coach.id).await?;
        b.mounted(coach.id).await?;
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn two_opposing_furnace_carts_hold_their_spacing_across_restart() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open(dir.path())?;
            w.fixture_blocks(&(8..27).map(|x| (p(x, 4, 9), 66, 1)).collect::<Vec<_>>())?;
            for (name, x) in [("east", 12.5), ("west", 19.5)] {
                supplies(&w, name, [x, 4., 11.5], &[])?;
            }
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "East").await?;
        let mut b = Peer::join(game.addr, "West").await?;
        b.select(343, 0).await?;
        b.use_face(17, 4, 9, 1).await?;
        let lead = b.object(12, 0).await?.id;
        a.select(343, 0).await?;
        a.use_face(14, 4, 9, 1).await?;
        let rear = a.object_at(12, [464, 155, 304]).await?.id;
        a.select(263, 0).await?;
        b.select(263, 0).await?;
        b.use_entity(lead).await?;
        a.use_entity(rear).await?;
        for peer in [&mut a, &mut b] {
            peer.mob_position(rear, |v| v[0] > 475).await?;
            peer.mob_position(lead, |v| v[0] < 551).await?;
        }
        tokio::time::sleep(Duration::from_millis(1700)).await;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            let (back, front) = (peer.movement[&rear][0], peer.movement[&lead][0]);
            assert!(
                (465..529).contains(&back) && (30..45).contains(&(front - back)),
                "opposing engines at {back} and {front}"
            );
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut b = Peer::join(game.addr, "West").await?;
        while b.objects.iter().filter(|o| o.kind == 12).count() < 2 {
            b.packet(0x17).await?;
            b.read_object().await?;
        }
        let cars: Vec<_> = b
            .objects
            .iter()
            .filter(|o| o.kind == 12)
            .map(|o| o.id)
            .collect();
        for id in &cars {
            b.field(*id, 16, 1).await?;
        }
        tokio::time::sleep(Duration::from_millis(800)).await;
        b.fence().await?;
        assert!((30..45).contains(&(b.movement[&cars[0]][0] - b.movement[&cars[1]][0]).abs()));
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn two_survivors_launch_a_loaded_wagon_with_an_ordinary_booster_cart() -> Result<()> {
    use crate::config::Mode;
    timeout(Duration::from_secs(22), async {
        let dir = tempfile::tempdir()?;
        let wool = (35, 23, 11);
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            let mut line: Vec<_> = (11..50)
                .map(|x| (p(x, 4, 9), if x < 16 { 27 } else { 66 }, 1))
                .collect();
            line.extend([
                (p(10, 4, 9), 1, 0),
                (p(50, 4, 9), 1, 0),
                (p(11, 4, 10), 69, 5),
            ]);
            w.fixture_blocks(&line)?;
            supplies(&w, "switchman", [11.5, 4., 12.5], &[(328, 1, 0)])?;
            supplies(&w, "clerk", [17.5, 4., 12.5], &[(342, 1, 0), wool])?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut b = Peer::join(game.addr, "Clerk").await?;
        let mut a = Peer::join(game.addr, "Switchman").await?;
        b.use_face(17, 4, 9, 1).await?;
        let wagon = b.object(11, 0).await?.id;
        let (window, _) = freight::open(&mut b, wagon).await?;
        assert!(b.click(window, 55, 1, Some(wool), false).await?.0);
        assert!(b.click(window, 26, 2, None, false).await?.0);
        b.socket.write_all(&[0x65, window]).await?;
        a.use_face(11, 4, 9, 1).await?;
        let rear = a.object(10, 0).await?.id;
        a.use_face(11, 4, 10, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.mob_position(wagon, |v| v[0] >= 30 * 32).await?;
            peer.mob_position(rear, |v| v[0] >= 29 * 32).await?;
            assert!(
                peer.velocities
                    .iter()
                    .any(|(id, velocity)| *id == wagon && velocity[0] == 31200),
                "wagon reached the packet speed limit"
            );
        }
        game.stop().await?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut b = Peer::join(game.addr, "Clerk").await?;
        let mut a = Peer::join(game.addr, "Switchman").await?;
        let wagon = b.object(11, 0).await?;
        eprintln!("reloaded wagon {:?}", wagon.pos);
        let rear = a.object(10, 0).await?;
        eprintln!("reloaded rear {:?}", rear.pos);
        assert!(wagon.pos[0] > rear.pos[0] && rear.pos[0] >= 29 * 32);
        tokio::time::sleep(Duration::from_millis(1100)).await;
        b.fence().await?;
        let finish = b.movement[&wagon.id][0];
        assert!(
            (finish - wagon.pos[0]).abs() < 3 * 32,
            "excess native motion carried over at restart"
        );
        let x = f64::from(finish) / 32.;
        for peer in [&mut a, &mut b] {
            while (peer.pos[0] - x).abs() > 4. {
                let step = (x - peer.pos[0]).clamp(-4., 4.);
                peer.travel([peer.pos[0] + step, 4., 12.], false).await?;
                peer.fence().await?;
            }
            peer.travel([x, 4., 12.], false).await?;
            peer.fence().await?;
            eprintln!("player {} inspects freight at {x}", peer.entity);
            let (_, goods) = freight::open(peer, wagon.id).await?;
            assert_eq!(goods[26], Some(wool));
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn two_porters_unload_a_saved_engine_driven_freight_train_at_its_stop() -> Result<()> {
    use crate::config::Mode;
    timeout(Duration::from_secs(21), async {
        let temp = tempfile::tempdir()?;
        let dir = temp.path().join("yard");
        let (end, z) = if let Some(source) = std::env::var_os("KOUSAKA_QA_ORIGINAL_TRAIN") {
            export_region_fixture(Path::new(&source), &dir)?;
            (1057, 1032)
        } else {
            let mut w = World::open(&dir)?;
            let mut track: Vec<_> = (10..32).map(|x| (p(x, 4, 9), 66, 1)).collect();
            track.push((p(32, 4, 9), 1, 0));
            w.fixture_blocks(&track)?;
            drop(w);
            let cart = |x, speed, kind, mut extra: Vec<(&str, Value)>| {
                extra.push(("Type", Value::Int(kind)));
                extra.push((
                    "Motion",
                    Value::List([speed, 0., 0.].map(Value::Double).to_vec()),
                ));
                encounters::native_mob("Minecart", [x, 4.5, 9.5], &extra)
            };
            let wool = Value::Compound(HashMap::from([
                ("Slot".into(), Value::Byte(26)),
                ("id".into(), Value::Short(35)),
                ("Count".into(), Value::Byte(23)),
                ("Damage".into(), Value::Short(11)),
            ]));
            encounters::seed_entities(
                &dir,
                vec![
                    cart(14.5, 0., 1, vec![("Items", Value::List(vec![wool]))]),
                    cart(
                        11.5,
                        0.16,
                        2,
                        vec![
                            ("Fuel", Value::Short(2100)),
                            ("PushX", Value::Double(0.16)),
                            ("PushZ", Value::Double(0.)),
                        ],
                    ),
                ],
            )?;
            (32, 9)
        };
        {
            let w = World::open(&dir)?;
            for (name, dz) in [("clerk", 2.5), ("porter", -1.5)] {
                supplies(&w, name, [f64::from(end) - 1., 4., f64::from(z) + dz], &[])?;
            }
        }
        let game = Running::configured(&dir, &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Clerk").await?;
        let mut b = Peer::join(game.addr, "Porter").await?;
        let wagon = a.object(11, 0).await?;
        let engine = b.object(12, 0).await?;
        for peer in [&mut a, &mut b] {
            peer.field(engine.id, 16, 1).await?;
            peer.mob_position(wagon.id, |v| v[0] == end * 32 - 16)
                .await?;
            peer.mob_position(engine.id, |v| v[0] > (end - 2) * 32)
                .await?;
        }
        let (wa, goods) = freight::open(&mut a, wagon.id).await?;
        assert_eq!(goods[26], Some((35, 23, 11)));
        let (wb, _) = freight::open(&mut b, wagon.id).await?;
        assert!(a.click(wa, 26, 1, Some((35, 23, 11)), false).await?.0);
        assert!(a.click(wa, 54, 2, None, false).await?.0);
        loop {
            b.packet(0x68).await?;
            if b.contents(wb).await?[26].is_none() {
                break;
            }
        }
        game.stop().await?;
        let game = Running::configured(&dir, &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Clerk").await?;
        assert_eq!(a.initial_inventory[36], Some((35, 23, 11)));
        let wagon = a.object(11, 0).await?;
        assert_eq!(freight::open(&mut a, wagon.id).await?.1[26], None);
        game.stop().await
    })
    .await?
}

fn cart_marker(pos: [f64; 3], speed: f64, kind: i32) -> Value {
    cart_motion_marker(pos, [speed, 0., 0.], kind)
}
fn cart_motion_marker(pos: [f64; 3], motion: [f64; 3], kind: i32) -> Value {
    encounters::native_mob(
        "Minecart",
        pos,
        &[
            ("Type", Value::Int(kind)),
            ("Motion", Value::List(motion.map(Value::Double).to_vec())),
            ("Rotation", Value::List(vec![Value::Float(0.); 2])),
            ("Items", Value::List(vec![])),
            ("Fuel", Value::Short(0)),
            ("PushX", Value::Double(0.)),
            ("PushZ", Value::Double(0.)),
        ],
    )
}

fn meet_on_grade(dir: &Path, grade: i32) -> Result<()> {
    let mut world = World::open(dir)?;
    let mut rails = vec![];
    let mut fleet = vec![];
    let pairs = [
        (0.22, 0.22),
        (0.30, 0.30),
        (0.40, 0.40),
        (0.38, 0.15),
        (0.15, 0.38),
        (0.40, 0.25),
        (0.32, 0.12),
        (0.28, 0.35),
    ];
    for (row, (left, right)) in pairs.into_iter().enumerate() {
        let z = row as i32 * 2;
        for i in 1..=14 {
            let x = if grade < 0 { 15 - i } else { i };
            let high = grade != 0 && i > 7;
            if high {
                rails.push((p(x, 4, z), 1, 0));
            }
            let direction = if grade != 0 && i == 7 {
                if grade < 0 { 3 } else { 2 }
            } else {
                1
            };
            let rail = if (3..=12).contains(&i) { 66 } else { 27 };
            rails.push((p(x, if high { 5 } else { 4 }, z), rail, direction));
        }
        let (a, b) = match row {
            5 => (1, 1),
            6 => (2, 0),
            7 => (0, 2),
            _ => (0, 0),
        };
        for (mut x, y, mut speed, kind) in [
            (4.5, 4.5, left, a),
            (10.5, if grade == 0 { 4.5 } else { 5.5 }, -right, b),
        ] {
            if grade < 0 {
                x = 16. - x;
                speed = -speed;
            }
            fleet.push(cart_marker([x, y, f64::from(z) + 0.5], speed, kind));
        }
    }
    world.fixture_blocks(&rails)?;
    for (name, x) in [("driver", 2.5), ("guard", 5.5), ("chief", 7.5)] {
        supplies(&world, name, [x, 4., -8.5], &[])?;
    }
    drop(world);
    encounters::seed_entities(dir, fleet)?;
    if let Some(out) = std::env::var_os("KOUSAKA_QA_CART_MEET") {
        export_region_fixture(dir, &Path::new(&out).join(grade.to_string()))?;
    }
    Ok(())
}

async fn meeting_ids(peer: &mut Peer, grade: i32) -> Result<Vec<i32>> {
    while peer.objects.len() < 16 {
        peer.packet(0x17).await?;
        peer.read_object().await?;
    }
    let mut ids = peer
        .objects
        .iter()
        .map(|o| {
            (
                o.pos[2],
                if grade < 0 { -o.pos[0] } else { o.pos[0] },
                o.pos[1],
                o.id,
            )
        })
        .collect::<Vec<_>>();
    ids.sort_unstable();
    Ok(ids.into_iter().map(|(_, _, _, id)| id).collect())
}

async fn check_meeting(peer: &mut Peer, grade: i32, ids: &[i32]) -> Result<()> {
    peer.fence().await?;
    // The same launch on level track and with the two grades mirrored.
    // Some cars are still coasting at roughly 90 ticks.
    let targets = if grade == 0 {
        [
            179, 298, 277, 402, 178, 300, 149, 273, 93, 168, 241, 365, 219, 293, 146, 254,
        ]
    } else {
        [
            94, 166, 94, 169, 81, 119, 131, 363, 93, 138, 147, 364, 219, 247, 146, 266,
        ]
    };
    let xs = ids
        .iter()
        .map(|id| {
            let x = peer.movement[id][0];
            if grade < 0 { 511 - x } else { x }
        })
        .collect::<Vec<_>>();
    for (i, &id) in ids.iter().enumerate() {
        let [_, y, z] = peer.movement[&id];
        assert_eq!(z, 16 + 64 * (i / 2) as i32);
        assert!(!peer.removed.contains(&id));
        let tolerance = if i == 15 {
            0
        } else if grade != 0 && i == 6 {
            22
        } else {
            11
        };
        assert!(
            (xs[i] - targets[i]).abs() <= tolerance,
            "grade {grade}, cart {i}, observed {xs:?}"
        );
        if grade == 0 || ![7, 11, 13, 15].contains(&i) {
            assert_eq!(y, 144);
        } else if i != 13 {
            assert_eq!(y, 176);
        }
    }
    Ok(())
}

#[tokio::test]
async fn paired_carts_clip_on_level_track_and_both_ends_of_a_grade() -> Result<()> {
    timeout(Duration::from_secs(42), async {
        for grade in [0, 1, -1] {
            let dir = tempfile::tempdir()?;
            meet_on_grade(dir.path(), grade)?;
            let game = Running::start(dir.path()).await?;
            let mut a = Peer::join(game.addr, "Driver").await?;
            let mut b = Peer::join(game.addr, "Guard").await?;
            let ids = meeting_ids(&mut a, grade).await?;
            assert_eq!(ids, meeting_ids(&mut b, grade).await?);
            tokio::time::sleep(Duration::from_millis(4500)).await;
            let mut late = Peer::join(game.addr, "Chief").await?;
            assert_eq!(ids, meeting_ids(&mut late, grade).await?);
            for peer in [&mut a, &mut b, &mut late] {
                check_meeting(peer, grade, &ids).await?;
            }
            game.stop().await?;
            let game = Running::start(dir.path()).await?;
            let mut returning = Peer::join(game.addr, "Driver").await?;
            let ids = meeting_ids(&mut returning, grade).await?;
            check_meeting(&mut returning, grade, &ids).await?;
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}

const APPROACHES: [(f64, f64, f64); 8] = [
    (1.2, 0.35, 0.35),
    (1.3, 0.35, 0.35),
    (1.4, 0.4, 0.4),
    (1.5, 0.4, 0.),
    (1.7, 0.4, 0.4),
    (1.9, 0.4, 0.4),
    (1.3, 0.4, 0.2),
    (1.3, 0.2, 0.4),
];

fn off_track(dir: &Path, course: &str) -> Result<()> {
    let stack = course != "free";
    let mut world = World::open(dir)?;
    let mut fleet = vec![];
    let offset = if course.starts_with("offset") {
        0.25
    } else {
        0.
    };
    let offsets = [0., 0.005, 0.01, offset, 0.975, 0.99, 0., 0.];
    for (row, (gap, left, right)) in APPROACHES.into_iter().enumerate() {
        let z = 2. * row as f64 + 0.5;
        let (a, b) = match row {
            5 => (1, 1),
            6 => (2, 0),
            7 => (0, 2),
            _ => (0, 0),
        };
        fleet.push(if course == "deck" {
            boat_marker(7., z, 0.)
        } else {
            cart_marker([7., 4.351, z], if stack { 0. } else { left }, a)
        });
        let y = if row == 3 { 8.351 } else { 8.5 };
        fleet.push(if stack {
            cart_marker([7. + offsets[row], y, z], 0., b)
        } else {
            cart_marker([7. + gap, 4.351, z], -right, b)
        });
    }
    let pads = [7, 9, 11, 13].map(|x| (p(x, 7, 6), 1, 0));
    world.fixture_blocks(if stack { &pads } else { &pads[1..] })?;
    for (name, x) in [("driver", 9.5), ("guard", 11.5), ("chief", 13.5)] {
        supplies(
            &world,
            name,
            if stack { [x, 8., 6.5] } else { [x, 4., -8.5] },
            &[],
        )?;
    }
    drop(world);
    encounters::seed_entities(dir, fleet)?;
    if let Some(out) = std::env::var_os("KOUSAKA_QA_OFFRAIL") {
        std::fs::create_dir_all(&out)?;
        export_region_fixture(dir, &Path::new(&out).join(course))?;
    }
    Ok(())
}

async fn off_positions(peer: &mut Peer, ids: &[i32], course: &str) -> Result<()> {
    let stack = course != "free";
    peer.fence().await?;
    let mut xs = if stack {
        [
            224, 224, 224, 224, 224, 224, 224, 224, 224, 255, 221, 261, 224, 224, 224, 224,
        ]
    } else {
        [
            220, 260, 223, 263, 233, 273, 244, 287, 239, 279, 233, 274, 234, 273, 222, 261,
        ]
    };
    if course == "deck" {
        xs[10] = 224;
        xs[11] = 255;
    } else if course == "offset" {
        xs[6] = 195;
        xs[7] = 243;
    } else if course == "offset-empty" {
        xs[7] = 232;
    }
    for (i, &id) in ids.iter().enumerate() {
        assert!(!peer.removed.contains(&id));
        let y = if course == "deck" {
            if i % 2 == 0 { 137 } else { 158 }
        } else if stack && i % 2 == 1 && i != 11 && !(course == "offset" && i == 7) {
            161
        } else {
            139
        };
        assert_eq!(
            peer.movement[&id],
            [xs[i], y, 16 + 64 * (i / 2) as i32],
            "cart {i}, stack={stack}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn derailed_carts_meet_and_a_passenger_lands_on_a_parked_cart() -> Result<()> {
    timeout(Duration::from_secs(32), async {
        for course in ["offset", "offset-empty", "free", "stacked", "deck"] {
            let ridden = matches!(course, "stacked" | "offset" | "deck");
            let dir = tempfile::tempdir()?;
            off_track(dir.path(), course)?;
            let game = Running::start(dir.path()).await?;
            let mut a = Peer::join(game.addr, "Driver").await?;
            let mut b = Peer::join(game.addr, "Guard").await?;
            let ids = meeting_ids(&mut a, 0).await?;
            assert_eq!(ids, meeting_ids(&mut b, 0).await?);
            if ridden {
                a.use_entity(ids[7]).await?;
                a.mounted(ids[7]).await?;
                b.field(a.entity, 0, 4).await?;
            }
            if course != "free" {
                a.dig(7, 7, 6).await?;
            }
            tokio::time::sleep(Duration::from_secs(if course == "offset" { 3 } else { 2 })).await;
            let mut late = Peer::join(game.addr, "Chief").await?;
            assert_eq!(ids, meeting_ids(&mut late, 0).await?);
            for peer in [&mut a, &mut b, &mut late] {
                off_positions(peer, &ids, course).await?;
            }
            if ridden {
                late.field(a.entity, 0, 4).await?;
                a.use_entity(ids[7]).await?;
                a.mounted(-1).await?;
            }
            game.stop().await?;
            let game = Running::start(dir.path()).await?;
            let mut returning = Peer::join(game.addr, "Driver").await?;
            let ids = meeting_ids(&mut returning, 0).await?;
            off_positions(&mut returning, &ids, course).await?;
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}

fn boat_marker(x: f64, z: f64, speed: f64) -> Value {
    boat_at([x, 4.301, z], speed)
}
fn boat_at(pos: [f64; 3], speed: f64) -> Value {
    encounters::native_mob(
        "Boat",
        pos,
        &[
            (
                "Motion",
                Value::List([speed, 0., 0.].map(Value::Double).to_vec()),
            ),
            ("Rotation", Value::List(vec![Value::Float(0.); 2])),
        ],
    )
}

fn mixed_traffic(dir: &Path, boat_first: bool) -> Result<()> {
    let mut world = World::open(dir)?;
    world.fixture_blocks(&[(p(2, 4, 0), 1, 0)])?;
    let mut fleet = vec![];
    for (row, (gap, left, right)) in APPROACHES.into_iter().enumerate() {
        let z = row as f64 * 2. + 0.5;
        for (x, speed, boat) in [(7., left, boat_first), (7. + gap, -right, !boat_first)] {
            fleet.push(if boat {
                boat_marker(x, z, speed)
            } else {
                cart_marker([x, 4.351, z], speed, 0)
            });
        }
    }
    for (name, x) in [("driver", 2.5), ("guard", 5.5), ("chief", 7.5)] {
        supplies(&world, name, [x, 4., -8.5], &[])?;
    }
    drop(world);
    encounters::seed_entities(dir, fleet)?;
    if let Some(out) = std::env::var_os("KOUSAKA_QA_MIXED") {
        std::fs::create_dir_all(&out)?;
        export_region_fixture(
            dir,
            &Path::new(&out).join(if boat_first {
                "boat-first"
            } else {
                "cart-first"
            }),
        )?;
    }
    Ok(())
}

async fn mixed_observation(peer: &mut Peer, boat_first: bool) -> Result<Vec<i32>> {
    let carts = if boat_first {
        [240, 243, 243, 272, 276, 276, 252, 265]
    } else {
        [246, 225, 229, 232, 249, 249, 225, 225]
    };
    let boats = if boat_first {
        [246, 0, 0, 0, 0, 0, 0, 225]
    } else {
        [240, 0, 0, 272, 0, 0, 265, 0]
    };
    let broken = boats.iter().filter(|&&x| x == 0).count();
    while peer.objects.len() < 16 - broken {
        peer.packet(0x17).await?;
        peer.read_object().await?;
    }
    for (item, count) in [(5, 3), (280, 2)] {
        let drops = peer.expect_drops(item, count * broken).await?;
        assert!(drops.iter().all(|(_, size, _)| *size == 1));
    }
    let mut survivors = peer
        .objects
        .iter()
        .filter(|o| !peer.removed.contains(&o.id))
        .map(|o| (o.kind, peer.movement[&o.id], o.id))
        .collect::<Vec<_>>();
    survivors.sort_unstable_by_key(|(kind, xyz, _)| (xyz[2], *kind));
    assert_eq!(survivors.len(), 16 - broken, "{survivors:?}");
    for &(kind, [x, y, z], _) in &survivors {
        let row = ((z - 16) / 64) as usize;
        assert_eq!(z, 16 + 64 * row as i32);
        match kind {
            1 => assert_eq!([x, y], [boats[row], 137]),
            10 => {
                assert_eq!(y, 139);
                // Fresh wreckage can intercept the last part of the
                // cart’s travel, within one step on the original.
                let dx = x - carts[row];
                let range = match (boat_first, row) {
                    (true, 1 | 2) => 0..=13,
                    (true, 6) => 0..=7,
                    (false, 4 | 5) => -13..=0,
                    _ => 0..=0,
                };
                assert!(range.contains(&dx), "{survivors:?}");
            }
            _ => panic!("unexpected vehicle {kind}"),
        }
    }
    Ok(survivors.into_iter().map(|(_, _, id)| id).collect())
}

#[tokio::test]
async fn opposing_hulls_and_carts_stop_at_contact_and_only_fast_boats_break() -> Result<()> {
    timeout(Duration::from_secs(28), async {
        for boat_first in [false, true] {
            let dir = tempfile::tempdir()?;
            mixed_traffic(dir.path(), boat_first)?;
            let game = Running::start(dir.path()).await?;
            let mut a = Peer::join(game.addr, "Driver").await?;
            let mut b = Peer::join(game.addr, "Guard").await?;
            tokio::time::sleep(Duration::from_secs(2)).await;
            let mut c = Peer::join(game.addr, "Chief").await?;
            let ids = mixed_observation(&mut a, boat_first).await?;
            assert_eq!(ids, mixed_observation(&mut b, boat_first).await?);
            assert_eq!(ids, mixed_observation(&mut c, boat_first).await?);
            for id in &ids {
                assert_eq!(a.movement[id], b.movement[id]);
                assert_eq!(a.movement[id], c.movement[id]);
            }
            game.stop().await?;
            let game = Running::start(dir.path()).await?;
            let mut returning = Peer::join(game.addr, "Driver").await?;
            mixed_observation(&mut returning, boat_first).await?;
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}

fn bend_course(dir: &Path, case: &str) -> Result<()> {
    let mirror = case == "east";
    let mut world = World::open(dir)?;
    let mut fleet = vec![];
    let mut rails = Vec::new();
    let pairs = [
        (0.22, 0.22),
        (0.30, 0.30),
        (0.40, 0.40),
        (0.38, 0.15),
        (0.15, 0.38),
        (0.40, 0.25),
        (0.32, 0.12),
        (0.28, 0.35),
    ];
    for (row, (left, right)) in pairs.into_iter().enumerate() {
        let x = if mirror { 3 } else { 4 } + 8 * (row as i32 % 2);
        let z = 4 * (row as i32 / 2);
        let sign = if mirror { -1 } else { 1 };
        for i in 1..=4 {
            rails.push((p(x - sign * i, 4, z), if i < 3 { 66 } else { 27 }, 1));
        }
        for i in 1..=3 {
            rails.push((p(x, 4, z + i), if i < 2 { 66 } else { 27 }, 0));
        }
        rails.push((p(x, 4, z), 66, if mirror { 6 } else { 7 }));
        let (a, b) = match row {
            5 => (1, 1),
            6 => (2, 0),
            7 => (0, 2),
            _ => (0, 0),
        };
        let (x, z) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
        fleet.push(cart_marker(
            [x - 2. * f64::from(sign), 4.5, z],
            left * f64::from(sign),
            a,
        ));
        fleet.push(cart_motion_marker([x, 4.5, z + 1.], [0., 0., -right], b));
    }
    world.fixture_blocks(&rails)?;
    for (name, x) in [("driver", 2.5), ("guard", 5.5), ("chief", 7.5)] {
        supplies(&world, name, [x, 4., -8.5], &[])?;
    }
    drop(world);
    encounters::seed_entities(dir, fleet)?;
    if case == "resume" {
        // All approaches are still straight after one step. Persist their
        // partially consumed momentum before starting the network trial.
        let mut w = World::open(dir)?;
        w.view(1, (0, 0), 0, &Default::default())?;
        w.step_vehicles(1, &[])?;
        w.save_time(1)?;
        drop(w);
        let mut file =
            fastanvil::Region::from_stream(std::fs::File::open(dir.join("region/r.0.0.mca"))?)?;
        let root: HashMap<String, HashMap<String, Value>> =
            fastnbt::from_bytes(&file.read_chunk(0, 0)?.unwrap())?;
        let Value::List(entities) = &root["Level"]["Entities"] else {
            panic!("missing fleet")
        };
        let Value::Compound(first) = &entities[0] else {
            panic!("missing first cart")
        };
        let Value::List(speed) = &first["Motion"] else {
            panic!("missing cart motion")
        };
        let Value::Double(v) = speed[0] else {
            panic!("invalid cart speed")
        };
        assert!((v - 0.22 * 0.9599999785423279).abs() < 1e-12);
    }
    if let Some(out) = std::env::var_os("KOUSAKA_QA_BEND_MEET") {
        std::fs::create_dir_all(&out)?;
        export_region_fixture(dir, &Path::new(&out).join(case))?;
    }
    Ok(())
}

async fn bend_observation(peer: &mut Peer, case: &str) -> Result<Vec<i32>> {
    let ids = meeting_ids(peer, 0).await?;
    peer.fence().await?;
    let mut cars = ids
        .iter()
        .map(|id| {
            let [x, y, z] = peer.movement[id];
            assert_eq!(y, 144);
            assert!(!peer.removed.contains(id));
            let lane = 2 * (z / 128) + x / 256;
            let local = x % 256;
            (
                lane,
                if case == "east" { 255 - local } else { local },
                z % 128,
                *id,
            )
        })
        .collect::<Vec<_>>();
    cars.sort_unstable();
    let endpoints = [
        (63, 16),
        (144, 68),
        (63, 16),
        (144, 69),
        (50, 16),
        (93, 16),
        (60, 16),
        (119, 16),
        (48, 16),
        (114, 16),
        (56, 16),
        (119, 16),
        (112, 16),
        (144, 64),
        (62, 16),
        (118, 16),
    ];
    for (i, &(row, x, z, _)) in cars.iter().enumerate() {
        let (target_x, target_z) = endpoints[i];
        assert_eq!(row, (i / 2) as i32);
        let tolerance = if matches!(i, 7 | 9 | 11 | 15) { 9 } else { 2 };
        assert!(
            (x - target_x).abs() <= tolerance && (z - target_z).abs() <= 2,
            "{case} cart {i} {cars:?}"
        );
    }
    Ok(cars.into_iter().map(|(_, _, _, id)| id).collect())
}

#[tokio::test]
async fn two_cart_approaches_meet_on_mirrored_bends_and_after_an_approach_save() -> Result<()> {
    timeout(Duration::from_secs(55), async {
        for case in ["west", "east", "resume"] {
            let dir = tempfile::tempdir()?;
            bend_course(dir.path(), case)?;
            let game = Running::start(dir.path()).await?;
            let mut a = Peer::join(game.addr, "Driver").await?;
            let mut b = Peer::join(game.addr, "Guard").await?;
            let ids = meeting_ids(&mut a, 0).await?;
            let seen = meeting_ids(&mut b, 0).await?;
            assert!(ids.iter().all(|id| seen.contains(id)));
            if case == "resume" {
                // Verify that the native file contained the first step and
                // that the fresh server streamed it before advancing.
                assert!(a.objects.iter().any(|o| o.pos == [87, 144, 16]));
                assert!(a.objects.iter().any(|o| o.pos == [144, 144, 40]));
            }
            tokio::time::sleep(Duration::from_secs(5)).await;
            let mut c = Peer::join(game.addr, "Chief").await?;
            let ids = bend_observation(&mut a, case).await?;
            assert_eq!(ids, bend_observation(&mut b, case).await?);
            assert_eq!(ids, bend_observation(&mut c, case).await?);
            game.stop().await?;
            let game = Running::start(dir.path()).await?;
            let mut returning = Peer::join(game.addr, "Driver").await?;
            bend_observation(&mut returning, case).await?;
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}

mod animals;
mod junction;
mod loose;
mod village;
