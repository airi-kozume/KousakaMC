//! Launch an original-era boat from the bank of a pond and observe it from shore.
use super::*;
use crate::{config::Mode, world::World};
use environment::{aim_bucket, p, supplies};

fn harbor(dir: &Path) -> Result<()> {
    let mut world = World::open_mode(dir, Some(Mode::Survival))?;
    let mut water = Vec::new();
    for x in 14..41 {
        for z in 5..16 {
            for y in [2, 3] {
                water.push((p(x, y, z), 9, 0));
            }
        }
    }
    world.fixture_blocks(&water)?;
    supplies(&world, "sailor", [12.5, 4., 9.5], &[(333, 1, 0)])?;
    supplies(&world, "mate", [12.5, 4., 12.5], &[])?;
    if let Some(dest) = std::env::var_os("KOUSAKA_QA_BOAT_HARBOR") {
        export_region_fixture(dir, Path::new(&dest))?;
    }
    Ok(())
}

#[tokio::test]
async fn two_survivors_launch_a_boat_on_water_and_recover_it_after_restart() -> Result<()> {
    timeout(Duration::from_secs(14), async {
        let dir = tempfile::tempdir()?;
        harbor(dir.path())?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Sailor").await?;
        let mut b = Peer::join(game.addr, "Mate").await?;
        a.use_face(14, 3, 9, 1).await?;
        aim_bucket(&mut a, -10., 333).await?;
        b.fence().await?;
        assert!(b.objects.iter().all(|o| o.kind != 1));
        aim_bucket(&mut a, 28., 333).await?;
        let boat = b.object(1, 0).await?;
        assert_eq!(a.object(1, 0).await?.id, boat.id);
        assert_eq!((boat.pos[0], boat.pos[2]), (496, 304));
        b.mob_position(boat.id, |v| v[1] < 136).await?;
        game.stop().await?;
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_BOAT_EXPORT") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Sailor").await?;
        let mut b = Peer::join(game.addr, "Mate").await?;
        assert_eq!(a.initial_inventory[36], None);
        let boat = b.object(1, 0).await?;
        assert_eq!(a.object(1, 0).await?.id, boat.id);
        a.use_entity(boat.id).await?;
        a.mounted(boat.id).await?;
        b.field(a.entity, 0, 4).await?;
        a.use_entity(boat.id).await?;
        a.mounted(-1).await?;
        game.stop().await
    })
    .await?
}

pub(super) async fn paddle(peer: &mut Peer, dx: f64, dz: f64) -> Result<()> {
    let mut packet = vec![0x0b];
    for value in [dx, -999., -999., dz] {
        packet.extend(value.to_be_bytes());
    }
    packet.push(0);
    peer.socket.write_all(&packet).await?;
    Ok(())
}

#[tokio::test]
async fn rider_and_observer_receive_the_boats_turn_with_its_movement() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        harbor(dir.path())?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut rider = Peer::join(game.addr, "Sailor").await?;
        let mut observer = Peer::join(game.addr, "Mate").await?;
        aim_bucket(&mut rider, 28., 333).await?;
        let boat = observer.object(1, 0).await?;
        rider.use_entity(boat.id).await?;
        rider.mounted(boat.id).await?;

        // A gentle drift changes position without turning the hull.
        paddle(&mut rider, 0.1, 0.).await?;
        for peer in [&mut rider, &mut observer] {
            peer.mob_position(boat.id, |v| v[0] >= boat.pos[0] + 4)
                .await?;
            assert_eq!(
                peer.looks.get(&boat.id).copied().unwrap_or_default(),
                [0, 0]
            );
        }

        // A push east swings the hull through a half turn. A second push bends the course south.
        for (dx, dz, axis, distance) in [(1., 0., 0, 80), (0., 1., 2, 32)] {
            paddle(&mut rider, dx, dz).await?;
            let mut observed = Vec::new();
            for peer in [&mut rider, &mut observer] {
                let mut turns = Vec::new();
                loop {
                    let (packet, id, pos) = peer.next_movement().await?;
                    if id != boat.id {
                        continue;
                    }
                    if packet == 0x21 {
                        let [yaw, pitch] = peer.looks[&id];
                        assert_eq!(pitch, 0);
                        turns.push(yaw);
                    }
                    if pos[axis] >= boat.pos[axis] + distance {
                        break;
                    }
                }
                if axis == 0 {
                    assert!(turns.iter().any(|&yaw| yaw > 128), "{turns:?}");
                    assert_eq!(turns.last(), Some(&128));
                } else {
                    assert!(
                        turns.last().is_some_and(|yaw| (150..180).contains(yaw)),
                        "{turns:?}"
                    );
                }
                observed.push(turns);
            }
            assert_eq!(observed[0], observed[1]);
        }
        let mut late = Peer::join(game.addr, "Dockhand").await?;
        late.object(1, 0).await?;
        late.fence().await?;
        assert_eq!(late.looks[&boat.id], observer.looks[&boat.id]);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_sailor_crosses_a_chunk_and_wrecks_on_shore_in_front_of_two_observers() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        harbor(dir.path())?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Sailor").await?;
        let mut b = Peer::join(game.addr, "Mate").await?;
        aim_bucket(&mut a, 28., 333).await?;
        let boat = b.object(1, 0).await?;
        assert_eq!((boat.pos[0], boat.pos[2]), (496, 304));
        b.mob_position(boat.id, |v| v[1] < 136).await?;
        a.use_entity(boat.id).await?;
        a.mounted(boat.id).await?;
        b.field(a.entity, 0, 4).await?;
        // Use the small horizontal deltas of a seated player's movement packet.
        // A stock client holding forward sent about 0.01568 per tick on the pond.
        let mut cadence = tokio::time::interval(Duration::from_millis(50));
        cadence.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let began = std::time::Instant::now();
        for _ in 0..40 {
            cadence.tick().await;
            paddle(&mut a, 0.01568, 0.).await?;
        }
        b.fence().await?;
        let travel = f64::from(b.movement[&boat.id][0] - boat.pos[0]) / 32.;
        // Concurrent tests can delay either clock and coalesce input packets. The timed
        // reference course measures speed separately; here keep steering until impact.
        // The former half-strength input cannot reach the wall-breaking speed at all.
        eprintln!("Boat displacement after 40 steering packets: {travel}");
        b.mob_position(a.entity, |v| v[0] > 17 * 32).await?;
        let mut late = Peer::join(game.addr, "Dockhand").await?;
        late.field(a.entity, 0, 4).await?;
        assert_eq!(late.object(1, 0).await?.id, boat.id);
        loop {
            for _ in 0..4 {
                cadence.tick().await;
                paddle(&mut a, 0.01568, 0.).await?;
            }
            a.fence().await?;
            if a.removed.contains(&boat.id) {
                eprintln!("Shore impact observed after {:?}", began.elapsed());
                break;
            }
        }
        for peer in [&mut a, &mut b, &mut late] {
            peer.wait_destroyed(boat.id).await?;
            let mut ids = std::collections::BTreeSet::new();
            for kind in [5, 5, 5, 280, 280] {
                let (id, pos) = peer.spawned_item((kind, 1, 0)).await?;
                assert_eq!((pos[0], pos[2]), (1288, 304));
                assert!(ids.insert(id));
            }
        }
        a.fence().await?;
        b.field_matches(a.entity, 0, |f| f & 4 == 0).await?;
        assert!(!a.mounts.contains(&(a.entity, -1)));
        game.stop().await?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut b = Peer::join(game.addr, "Mate").await?;
        b.fence().await?;
        assert!(b.objects.iter().all(|o| o.kind != 1));
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_boatwright_crafts_a_hull_and_two_players_salvage_it_on_the_bank() -> Result<()> {
    timeout(Duration::from_secs(16), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Boatwright").await?;
        let mut b = Peer::join(game.addr, "Carpenter").await?;
        a.travel([15.5, 4., 8.5], false).await?;
        redstone::place(&mut a, 58, [15, 3, 6], 1).await?;
        b.expect_change([15, 4, 6], 58, 0).await?;
        redstone::craft_stack(&mut a, &[(5, &[1, 3, 4, 5, 6])], 333, 1).await?;
        aim_bucket(&mut a, 45., 333).await?;
        let boat = b.object(1, 0).await?;
        assert_eq!(boat.pos, [560, 137, 272]);
        b.travel([18., 4., 10.5], false).await?;
        b.select(280, 0).await?;
        for _ in 0..6 {
            b.attack(boat.id).await?;
        }
        for peer in [&mut a, &mut b] {
            peer.wait_destroyed(boat.id).await?;
            for kind in [5, 5, 5, 280, 280] {
                assert_eq!(peer.spawned_item((kind, 1, 0)).await?.1, boat.pos);
            }
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let a = Peer::join(game.addr, "Boatwright").await?;
        assert_eq!(a.initial_inventory[36], Some((333, 1, 0)));
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_saved_unoccupied_boat_coasts_into_the_far_bank_before_the_crew_can_board() -> Result<()>
{
    use fastnbt::Value;
    timeout(Duration::from_secs(16), async {
        let temp = tempfile::tempdir()?;
        let dir = temp.path().join("pond");
        let (start, end) = if let Some(source) = std::env::var_os("KOUSAKA_QA_ORIGINAL_BOAT") {
            export_region_fixture(Path::new(&source), &dir)?;
            (33., 41)
        } else {
            let mut w = World::open(&dir)?;
            let mut water = Vec::new();
            for x in 6..25 {
                for z in 7..=12 {
                    water.push((p(x, 3, z), 9, 0));
                }
            }
            w.fixture_blocks(&water)?;
            drop(w);
            encounters::seed_entities(
                &dir,
                vec![encounters::native_mob(
                    "Boat",
                    [15.3, 4.2, 9.5],
                    &[
                        (
                            "Rotation",
                            Value::List(vec![Value::Float(-180.), Value::Float(0.)]),
                        ),
                        (
                            "Motion",
                            Value::List([0.392, 0., 0.].map(Value::Double).to_vec()),
                        ),
                    ],
                )],
            )?;
            (15., 25)
        };
        {
            let w = World::open(&dir)?;
            for (name, z) in [("sailor", 5.), ("mate", 14.)] {
                supplies(&w, name, [start, 4., z], &[])?;
            }
        }
        let game = Running::start(&dir).await?;
        let mut a = Peer::join(game.addr, "Sailor").await?;
        let mut b = Peer::join(game.addr, "Mate").await?;
        let boat = a.object(1, 0).await?;
        assert_eq!(boat.id, b.object(1, 0).await?.id);
        for peer in [&mut a, &mut b] {
            peer.mob_position(boat.id, |v| v[0] > (end - 3) * 32)
                .await?;
            peer.wait_destroyed(boat.id).await?;
            for kind in [5, 5, 5, 280, 280] {
                let (_, pos) = peer.spawned_item((kind, 1, 0)).await?;
                assert_eq!((pos[0], pos[2]), (end * 32 - 24, 304));
            }
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn original_boat_placement_accepts_snow_a_side_post_and_the_face_of_a_two_block_wall()
-> Result<()> {
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open(dir.path())?;
            w.fixture_blocks(&[
                (p(14, 4, 7), 78, 0),
                (p(14, 4, 11), 1, 0),
                (p(14, 4, 13), 1, 0),
                (p(14, 5, 13), 1, 0),
            ])?;
            supplies(&w, "sailor", [12.5, 4., 7.5], &[])?;
            supplies(&w, "mate", [10.5, 4., 9.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Sailor").await?;
        let mut b = Peer::join(game.addr, "Mate").await?;
        a.select(333, 0).await?;
        for (z, pitch, fixed_y) in [(7, 45., 137), (10, 45., 137), (13, 30., 169)] {
            a.travel([12.5, 4., f64::from(z) + 0.5], false).await?;
            aim_bucket(&mut a, pitch, 333).await?;
            let pos = [464, fixed_y, z * 32 + 16];
            let boat = b.object_at(1, pos).await?;
            assert_eq!(a.object_at(1, pos).await?.id, boat.id);
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_stone_wall_breaks_fast_boats_and_stops_slow_boats() -> Result<()> {
    use fastnbt::Value;
    timeout(Duration::from_secs(12), async {
        let temp = tempfile::tempdir()?;
        let dir = temp.path();
        let speeds = [0.10, 0.19, 0.199, 0.20, 0.201, 0.21, 0.40];
        {
            let mut w = World::open(dir)?;
            let mut blocks = Vec::new();
            for z in 0..16 {
                for x in 6..12 {
                    blocks.push((p(x, 3, z), 9, 0));
                }
                for y in 3..=5 {
                    blocks.push((p(12, y, z), 1, 0));
                }
            }
            w.fixture_blocks(&blocks)?;
            for (name, z) in [("sailor", 6.), ("mate", 10.)] {
                supplies(&w, name, [4., 4., z], &[])?;
            }
        }
        let boats = speeds
            .into_iter()
            .enumerate()
            .map(|(i, speed)| {
                encounters::native_mob(
                    "Boat",
                    [11.24, 4.15, 1.5 + 2. * i as f64],
                    &[
                        (
                            "Motion",
                            Value::List([speed, 0., 0.].map(Value::Double).to_vec()),
                        ),
                        ("Rotation", Value::List(vec![Value::Float(0.); 2])),
                    ],
                )
            })
            .collect();
        encounters::seed_entities(dir, boats)?;
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_BOAT_IMPACTS") {
            export_region_fixture(dir, Path::new(&dest))?;
        }
        let game = Running::start(dir).await?;
        let mut a = Peer::join(game.addr, "Sailor").await?;
        let mut b = Peer::join(game.addr, "Mate").await?;
        for peer in [&mut a, &mut b] {
            for item in [5, 5, 5, 280, 280].repeat(3) {
                peer.spawned_item((item, 1, 0)).await?;
            }
        }
        let mut late = Peer::join(game.addr, "Dockhand").await?;
        while late.objects.iter().filter(|o| o.kind == 1).count() < 4 {
            late.packet(0x17).await?;
            late.read_object().await?;
        }
        late.fence().await?;
        let mut afloat: Vec<_> = late
            .objects
            .iter()
            .filter(|o| o.kind == 1)
            .map(|o| o.pos[2] / 32)
            .collect();
        afloat.sort();
        assert_eq!(afloat, [1, 3, 5, 7]);
        game.stop().await
    })
    .await?
}

fn still_pond(dir: &Path, bank: i32) -> Result<()> {
    let mut w = World::open(dir)?;
    let mut water = Vec::new();
    for x in bank + 1..=26 {
        for z in 0..16 {
            for y in [2, 3] {
                water.push((p(x, y, z), 9, 0));
            }
        }
    }
    w.fixture_blocks(&water)?;
    supplies(&w, "sailor", [f64::from(bank) + 0.5, 4., 9.5], &[])?;
    supplies(&w, "mate", [f64::from(bank) - 1.5, 4., 11.5], &[])
}

fn paired_boats(dir: &Path, bank: i32, x: f64, pairs: &[(f64, f64, f64, f64)]) -> Result<()> {
    use fastnbt::Value;
    let mut fleet = Vec::new();
    still_pond(dir, bank)?;
    for &(z, gap, dz, speed) in pairs {
        for (x, z, v) in [(x, z, speed), (x + gap, z + dz, 0.)] {
            fleet.push(encounters::native_mob(
                "Boat",
                [x, 4.15, z],
                &[
                    (
                        "Motion",
                        Value::List([v, 0., 0.].map(Value::Double).to_vec()),
                    ),
                    ("Rotation", Value::List(vec![Value::Float(0.); 2])),
                ],
            ));
        }
    }
    encounters::seed_entities(dir, fleet)
}

#[tokio::test]
async fn neighboring_hulls_recoil_until_clear_and_only_fast_impacts_break_the_incoming_boat()
-> Result<()> {
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        let pairs = [
            (1.5, 1.5, 0., 0.),
            (3.5, 1.6, 0., 0.),
            (5.5, 1.699, 0., 0.),
            (7.5, 1.7, 0., 0.),
            (9.5, 1.701, 0., 0.),
            (11.5, 1.51, 0., 0.2),
            (13.5, 1.51, 0., 0.201),
        ];
        paired_boats(dir.path(), -1, 8., &pairs)?;
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_BOAT_PAIRS") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Sailor").await?;
        let mut b = Peer::join(game.addr, "Mate").await?;
        tokio::time::sleep(Duration::from_millis(650)).await;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            for lane in 0..7 {
                let mut xs: Vec<_> = peer
                    .objects
                    .iter()
                    .filter(|o| {
                        o.kind == 1 && o.pos[2] == 48 + 64 * lane && !peer.removed.contains(&o.id)
                    })
                    .map(|o| peer.movement[&o.id][0])
                    .collect();
                xs.sort_unstable();
                match lane {
                    4 => assert_eq!(xs, [256, 310]),
                    6 => assert!(matches!(xs.as_slice(),[x] if *x>310), "lane {lane}: {xs:?}"),
                    _ => assert!(
                        matches!(xs.as_slice(),[x,y] if *x<256 && *y>310),
                        "lane {lane}: {xs:?}"
                    ),
                }
            }
            for item in [5, 5, 5, 280, 280] {
                let (_, pos) = peer.spawned_item((item, 1, 0)).await?;
                // A later observer may receive the item after its first toss step.
                assert!((pos[2] - 432).abs() < 16);
            }
            assert!(!peer.saw_drop(5) && !peer.saw_drop(280));
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_rider_nudges_a_parked_boat_into_the_next_chunk_and_rejoins_it() -> Result<()> {
    timeout(Duration::from_secs(14), async {
        let dir = tempfile::tempdir()?;
        paired_boats(dir.path(), 8, 12., &[(9.5, 3.6, 0., 0.)])?;
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_BOAT_NUDGE") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Sailor").await?;
        let mut b = Peer::join(game.addr, "Mate").await?;
        let mut ids = Vec::new();
        for peer in [&mut a, &mut b] {
            while peer.objects.iter().filter(|o| o.kind == 1).count() < 2 {
                peer.packet(0x17).await?;
                peer.read_object().await?;
            }
            let mut hulls: Vec<_> = peer
                .objects
                .iter()
                .filter(|o| o.kind == 1)
                .map(|o| (o.pos[0], o.id))
                .collect();
            hulls.sort_unstable();
            assert_eq!((hulls[0].0, hulls[1].0), (384, 499));
            ids.push((hulls[0].1, hulls[1].1));
        }
        assert_eq!(ids[0], ids[1]);
        let (moving, parked) = ids[0];
        a.use_entity(moving).await?;
        a.mounted(moving).await?;
        for _ in 0..5 {
            paddle(&mut a, 0.1, 0.).await?;
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        for peer in [&mut a, &mut b] {
            peer.mob_position(parked, |p| p[0] > 16 * 32).await?;
            assert!(peer.movement[&moving][0] < 15 * 32);
            assert!(!peer.saw_drop(5));
        }
        a.use_entity(moving).await?;
        a.mounted(-1).await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut late = Peer::join(game.addr, "Mate").await?;
        while late.objects.iter().filter(|o| o.kind == 1).count() < 2 {
            late.packet(0x17).await?;
            late.read_object().await?;
        }
        assert_eq!(
            late.objects
                .iter()
                .filter(|o| o.kind == 1 && o.pos[0] > 16 * 32)
                .count(),
            1
        );
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn diagonal_hulls_separate_on_both_axes_and_almost_coincident_hulls_stay_still() -> Result<()>
{
    timeout(Duration::from_secs(12), async {
        let dir = tempfile::tempdir()?;
        paired_boats(
            dir.path(),
            -1,
            8.,
            &[
                (2., 1.699, 0.5, 0.),
                (6., 1.699, 1.699, 0.),
                (11., 0.0099, 0., 0.),
                (14., 0.01, 0., 0.),
            ],
        )?;
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_BOAT_DIAGONAL") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Sailor").await?;
        let mut b = Peer::join(game.addr, "Mate").await?;
        tokio::time::sleep(Duration::from_millis(550)).await;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            let boats: Vec<_> = peer.objects.iter().filter(|o| o.kind == 1).collect();
            assert_eq!(boats.len(), 8);
            for boat in boats {
                let [x, _, z] = peer.movement[&boat.id];
                let v = peer
                    .velocities
                    .iter()
                    .find_map(|(id, v)| (*id == boat.id && v[0] != 0).then_some(*v));
                match z {
                    352 => {
                        assert_eq!(x, 256);
                        assert!(v.is_none());
                    }
                    448 => {
                        assert_ne!(x, 256);
                        assert!(v.is_some());
                    }
                    _ => {
                        let [vx, _, vz] = v.unwrap();
                        assert_eq!(vx.signum(), vz.signum());
                        if z < 4 * 32 {
                            assert!((f64::from(vz) / f64::from(vx) - 0.5 / 1.699).abs() < 0.01);
                        } else {
                            assert_eq!(vx, vz);
                        }
                    }
                }
            }
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn observers_compare_seven_immersion_depths_and_a_descending_hull() -> Result<()> {
    use fastnbt::Value;
    timeout(Duration::from_secs(14), async {
        let dir = tempfile::tempdir()?;
        still_pond(dir.path(), -1)?;
        let heights = [3.65, 3.9, 4., 4.1, 4.2, 4.3, 4.5, 3.65];
        let fleet = heights
            .into_iter()
            .enumerate()
            .map(|(lane, y)| {
                let vy = if lane == 7 { -0.1 } else { 0. };
                encounters::native_mob(
                    "Boat",
                    [8., y, 1. + 2. * lane as f64],
                    &[
                        (
                            "Motion",
                            Value::List([0.1, vy, 0.].map(Value::Double).to_vec()),
                        ),
                        ("Rotation", Value::List(vec![Value::Float(0.); 2])),
                    ],
                )
            })
            .collect();
        encounters::seed_entities(dir.path(), fleet)?;
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_BOAT_IMMERSION") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let game = Running::start(dir.path()).await?;
        let (mut a, mut b) = tokio::try_join!(
            Peer::join(game.addr, "Sailor"),
            Peer::join(game.addr, "Mate")
        )?;
        tokio::time::sleep(Duration::from_millis(850)).await;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            let mut sampled = 0;
            for hull in peer.objects.iter().filter(|o| o.kind == 1) {
                let lane = (hull.pos[2] / 64) as usize;
                assert!(peer.movement[&hull.id][0] > hull.pos[0]);
                for (_, [vx, vy, vz]) in peer.velocities.iter().filter(|(id, _)| *id == hull.id) {
                    // The unpowered horizontal drift identifies the actual tick,
                    // independent of where the client joined the simulation.
                    let expected = match vx {
                        784 => [103, 103, 355, 118, -118, -118, -592, -102],
                        776 => [151, 151, 398, 173, -51, -173, -745, 4],
                        768 => [197, 197, 439, 225, 11, -225, -769, 57],
                        760 => [240, 369, 478, 275, 71, -275, -669, 108],
                        _ => continue,
                    };
                    assert_eq!(
                        (*vy, *vz),
                        (expected[lane], 0),
                        "lane {lane} at horizontal velocity {vx}"
                    );
                    sampled |= 1 << lane;
                }
            }
            assert_eq!(sampled, 0xff);
        }
        game.stop().await
    })
    .await?
}

async fn turn_course(turn_ticks: usize) -> Result<()> {
    let dir = tempfile::tempdir()?;
    harbor(dir.path())?;
    let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
    let mut rider = Peer::join(game.addr, "Sailor").await?;
    let mut observer = Peer::join(game.addr, "Mate").await?;
    aim_bucket(&mut rider, 28., 333).await?;
    let boat = observer.object(1, 0).await?;
    rider.use_entity(boat.id).await?;
    rider.mounted(boat.id).await?;
    let mut cadence = tokio::time::interval(Duration::from_millis(50));
    cadence.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    for step in 0..40 + turn_ticks {
        cadence.tick().await;
        if step < 40 {
            paddle(&mut rider, 0.01568, 0.).await?;
        } else {
            paddle(&mut rider, 0., 0.01568).await?;
        }
    }
    tokio::time::sleep(Duration::from_millis(170)).await;
    paddle(&mut rider, 0., 0.).await?;
    let mut angles = Vec::new();
    for peer in [&mut rider, &mut observer] {
        let mut looks = Vec::new();
        let mut coasted = false;
        loop {
            let (packet, id, pos) = peer.next_movement().await?;
            if id != boat.id {
                continue;
            }
            if packet == 0x21 {
                let [yaw, pitch] = peer.looks[&id];
                assert_eq!(pitch, 0);
                looks.push(yaw);
            }
            if pos[2] > 304 && packet == 0x1f {
                coasted = true;
            }
            if (turn_ticks == 1 && pos[2] >= 306) || (turn_ticks > 1 && pos[2] >= 366) {
                assert!(pos[0] > 18 * 32, "lost eastward momentum at {pos:?}");
                break;
            }
        }
        let east = looks
            .iter()
            .position(|yaw| *yaw == 128)
            .expect("initially faces east");
        let turn = &looks[east..];
        if turn_ticks == 1 {
            assert!(coasted);
            assert_eq!(turn, [128], "small changes remain below the yaw threshold");
        } else {
            assert!(
                turn.windows(2).all(|pair| pair[1] >= pair[0] + 4),
                "{turn:?}"
            );
            assert!((156..=174).contains(turn.last().unwrap()), "{turn:?}");
        }
        angles.push(looks);
    }
    assert_eq!(angles[0], angles[1]);
    game.stop().await
}

#[tokio::test]
async fn continuous_east_then_south_input_turns_the_hull_while_preserving_momentum() -> Result<()> {
    timeout(Duration::from_secs(14), turn_course(32)).await?
}

#[tokio::test]
async fn one_final_southward_input_changes_motion_without_an_extra_look_packet() -> Result<()> {
    timeout(Duration::from_secs(14), turn_course(1)).await?
}

fn boat_course(dir: &Path, course: &str) -> Result<()> {
    use fastnbt::Value;
    let ramp = course.ends_with("launch");
    let mut w = World::open_mode(dir, Some(Mode::Survival))?;
    let mut blocks = Vec::new();
    let mut fleet = Vec::new();
    let mut hull = |pos, v: [f64; 3]| {
        fleet.push(encounters::native_mob(
            "Boat",
            pos,
            &[
                ("Motion", Value::List(v.map(Value::Double).to_vec())),
                ("Rotation", Value::List(vec![Value::Float(0.); 2])),
            ],
        ))
    };
    if ramp {
        for x in 0..=7 {
            for z in 7..=12 {
                blocks.push((p(x, 13, z), 1, 0));
            }
        }
        hull([6.5, 14.3, 9.5], [0.; 3]);
    } else if course == "pads" {
        // Two hulls straddle the original collision height. The slowest
        // hull hits the same face without breaking.
        for (z, y, v) in [(3, 4.31562, 0.3), (7, 4.31563, 0.3), (11, 4.31562, 0.15)] {
            hull([6.1, y, f64::from(z) + 0.5], [v, 0.024, 0.]);
            blocks.push((p(7, 4, z), 111, 0));
        }
    } else {
        hull([6.5, 4.15, 9.5], [0.; 3]);
        blocks.push((p(14, 4, 9), 111, 0));
    }
    if course != "launch" {
        let bank = if ramp { 8 } else { 5 };
        for x in bank..=31 {
            for z in 0..16 {
                for y in [2, 3] {
                    blocks.push((p(x, y, z), 9, 0));
                }
            }
        }
    }
    w.fixture_blocks(&blocks)?;
    let y = if ramp { 14. } else { 4. };
    supplies(&w, "sailor", [4.5, y, 9.5], &[])?;
    supplies(&w, "mate", [2.5, y, 11.5], &[])?;
    drop(w);
    encounters::seed_entities(dir, fleet)?;
    if let Some(dest) = std::env::var_os("KOUSAKA_QA_BOAT_COURSES") {
        export_region_fixture(dir, &Path::new(&dest).join(course))?;
    }
    Ok(())
}

#[tokio::test]
async fn lily_pad_height_separates_a_clear_pass_a_slow_stop_and_a_fast_wreck() -> Result<()> {
    timeout(Duration::from_secs(12), async {
        let dir = tempfile::tempdir()?;
        boat_course(dir.path(), "pads")?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Sailor").await?;
        let mut b = Peer::join(game.addr, "Mate").await?;
        for peer in [&mut a, &mut b] {
            for kind in [5, 5, 5, 280, 280] {
                let (_, pos) = peer.spawned_item((kind, 1, 0)).await?;
                // The hull can break before login and its drops drift.
                assert!((64..160).contains(&pos[2]));
            }
            tokio::time::sleep(Duration::from_millis(450)).await;
            peer.fence().await?;
            let mut surviving = peer
                .objects
                .iter()
                .filter(|o| o.kind == 1 && !peer.removed.contains(&o.id))
                .map(|o| (o.pos[2], peer.movement[&o.id][0]))
                .collect::<Vec<_>>();
            surviving.sort();
            assert!(
                matches!(surviving.as_slice(),[(240,x),(368,200)] if *x>215),
                "{surviving:?}"
            );
            for z in [3, 7, 11] {
                assert_eq!(peer.at(7, 4, z).id, 111);
            }
            assert!(!peer.saw_drop(111));
        }
        game.stop().await
    })
    .await?
}

async fn ride_off_bank(course: &str) -> Result<()> {
    let dir = tempfile::tempdir()?;
    boat_course(dir.path(), course)?;
    let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
    let mut a = Peer::join(game.addr, "Sailor").await?;
    let mut b = Peer::join(game.addr, "Mate").await?;
    let boat = b.object(1, 0).await?;
    a.use_entity(boat.id).await?;
    a.mounted(boat.id).await?;
    b.field(a.entity, 0, 4).await?;
    let mut cadence = tokio::time::interval(Duration::from_millis(50));
    cadence.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    for _ in 0..42 {
        cadence.tick().await;
        paddle(&mut a, 0.4, 0.).await?;
    }
    if course == "pad-ride" {
        for peer in [&mut a, &mut b] {
            peer.wait_destroyed(boat.id).await?;
            for kind in [5, 5, 5, 280, 280] {
                let (_, pos) = peer.spawned_item((kind, 1, 0)).await?;
                assert_eq!((pos[0], pos[2]), (424, 304));
            }
            assert_eq!(peer.at(14, 4, 9).id, 111);
            assert!(!peer.saw_drop(111));
        }
        a.fence().await?;
        b.field_matches(a.entity, 0, |f| f & 4 == 0).await?;
        assert!(!a.mounts.contains(&(a.entity, -1)));
    } else {
        for peer in [&mut a, &mut b] {
            peer.mob_position(boat.id, |p| p[0] > 12 * 32 && p[1] < 5 * 32)
                .await?;
            peer.fence().await?;
            assert!(!peer.removed.contains(&boat.id));
            assert!(!peer.saw_drop(5) && !peer.saw_drop(280));
        }
        assert!(!a.mounts.contains(&(a.entity, -1)));
        a.use_entity(boat.id).await?;
        a.mounted(-1).await?;
    }
    game.stop().await
}

#[tokio::test]
async fn sailor_stays_aboard_after_ten_block_drop_to_land_or_water() -> Result<()> {
    for course in ["launch", "pond-launch"] {
        timeout(Duration::from_secs(14), ride_off_bank(course)).await??;
    }
    Ok(())
}

#[tokio::test]
async fn lily_pad_side_impact_wrecks_a_ridden_hull_and_releases_the_sailor() -> Result<()> {
    timeout(Duration::from_secs(14), ride_off_bank("pad-ride")).await?
}

#[tokio::test]
async fn walking_into_a_mounted_hull_is_corrected_but_brushing_its_edge_pushes_both() -> Result<()>
{
    timeout(Duration::from_secs(22), async {
        for (dx, dz) in [(1.2499, 0.), (1.249, 0.98), (0.9876, 0.)] {
            let dir = tempfile::tempdir()?;
            paired_boats(dir.path(), 8, 12., &[(9.5, 3.6, 0., 0.)])?;
            let game = Running::start(dir.path()).await?;
            let mut a = Peer::join(game.addr, "Sailor").await?;
            let mut b = Peer::join(game.addr, "Mate").await?;
            while a.objects.iter().filter(|o| o.kind == 1).count() < 2 {
                a.packet(0x17).await?;
                a.read_object().await?;
            }
            let boat = a
                .objects
                .iter()
                .find(|o| o.kind == 1 && o.pos[0] == 384)
                .unwrap()
                .clone();
            a.use_entity(boat.id).await?;
            a.mounted(boat.id).await?;
            b.field(a.entity, 0, 4).await?;
            let corrections = b.corrections;
            b.travel([12. - 0.9874, 4., 9.5], false).await?;
            b.fence().await?;
            assert_eq!(b.corrections, corrections + 1);
            for pos in [[12. - 1.2501, 4., 9.5 + dz], [12. - dx, 4., 9.5 + 1.2501]] {
                b.travel(pos, false).await?;
                b.fence().await?;
                tokio::time::sleep(Duration::from_millis(260)).await;
                for peer in [&mut a, &mut b] {
                    peer.fence().await?;
                    let [x, _, z] = peer.movement[&boat.id];
                    assert_eq!([x, z], [384, 304], "push from {pos:?}");
                }
            }
            b.travel([12. - dx, 4., 9.5 + dz], false).await?;
            b.fence().await?;
            assert_eq!(b.corrections, corrections + 1);
            for peer in [&mut a, &mut b] {
                let pos = peer.mob_position(boat.id, |p| p[0] > 392).await?;
                assert_eq!(pos[2] < 304, dz != 0.);
            }
            b.mob_position(a.entity, |p| p[0] > 400).await?;
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}

fn hazard_harbor(dir: &Path) -> Result<()> {
    use fastnbt::Value;
    let mut w = World::open(dir)?;
    let mut cells = vec![];
    let mut fleet = vec![];
    for z in [2, 6, 10, 14] {
        for (x, start) in [(2, 15.956), (6, 15.965), (10, 16.625), (14, 17.25)] {
            if z == 2 || (z == 14 && x <= 6) {
                for cx in x - 1..=x + 1 {
                    for cz in z - 1..=z + 1 {
                        cells.push((p(cx, 3, cz), if z == 2 { 11 } else { 9 }, 0));
                    }
                }
            } else if z == 6 || z == 10 {
                cells.push((p(x, 3, z), if z == 6 { 87 } else { 12 }, 0));
                cells.push((p(x, 4, z), if z == 6 { 51 } else { 81 }, 0));
            }
            let y = match (z, x) {
                (14, 2) => 3.5,
                (14, _) => 5.75,
                _ => start,
            };
            let fire = if z == 14 && x != 14 { 240 } else { -1 };
            fleet.push(encounters::native_mob(
                "Boat",
                [f64::from(x) + 0.5, y, f64::from(z) + 0.5],
                &[
                    ("Motion", Value::List(vec![Value::Double(0.); 3])),
                    ("Rotation", Value::List(vec![Value::Float(0.); 2])),
                    ("Fire", Value::Short(fire)),
                ],
            ));
        }
    }
    w.fixture_blocks(&cells)?;
    for (name, x) in [("sailor", 4.5), ("mate", 6.5), ("chief", 8.5)] {
        supplies(&w, name, [x, 4., -11.5], &[])?;
    }
    drop(w);
    encounters::seed_entities(dir, fleet)?;
    if let Some(path) = std::env::var_os("KOUSAKA_QA_BOAT_HAZARDS") {
        export_region_fixture(dir, Path::new(&path))?;
    }
    Ok(())
}

async fn check_hazard_harbor(peer: &mut Peer) -> Result<Vec<i32>> {
    while peer.objects.len() < 16 {
        peer.packet(0x17).await?;
        peer.read_object().await?;
    }
    let mut markers = peer
        .objects
        .iter()
        .map(|o| (o.pos[2], o.pos[0], o.id))
        .collect::<Vec<_>>();
    markers.sort_unstable();
    for &(z, _, id) in &markers[..12] {
        peer.wait_destroyed(id).await?;
        if z == 336 {
            assert!(matches!(peer.fields[&id][&19], 10 | 19 | 28 | 37));
        }
    }
    assert!(
        markers[..12]
            .iter()
            .any(|&(_, _, id)| peer.fields.get(&id).and_then(|m| m.get(&0)) == Some(&1))
    );
    for (item, n) in [(5, 3), (280, 2)] {
        let drops = peer.expect_drops(item, n * 12).await?;
        for &(z, x, _) in &markers[..12] {
            let y = match (z, x) {
                (80, 80) => 124,
                (80, _) => 105,
                (208, _) => 137,
                (336, _) => 167,
                _ => unreachable!(),
            };
            assert_eq!(
                drops
                    .iter()
                    .filter(|(_, count, p)| *count == 1 && *p == [x, y, z])
                    .count(),
                n,
                "{item} at {x}/{y}/{z}: {drops:?}"
            );
        }
    }
    for &(_, _, id) in &markers[12..] {
        assert!(!peer.removed.contains(&id));
    }
    Ok(markers.into_iter().map(|(_, _, id)| id).collect())
}

async fn harbor_controls(peer: &mut Peer) -> Result<()> {
    while peer.objects.len() < 4 {
        peer.packet(0x17).await?;
        peer.read_object().await?;
    }
    peer.fence().await?;
    assert_eq!(peer.objects.len(), 4);
    let hot = peer.objects.iter().find(|o| o.pos[0] == 336).unwrap().id;
    peer.field_matches(hot, 19, |damage| damage > 0).await?;
    for o in &peer.objects {
        assert_eq!((o.kind, o.pos[2]), (1, 464));
        let flag = peer
            .fields
            .get(&o.id)
            .and_then(|m| m.get(&0))
            .copied()
            .unwrap_or(0);
        assert_eq!(flag, 0, "boat {:?}", o.pos);
        if o.id != hot {
            assert!(
                peer.fields
                    .get(&o.id)
                    .and_then(|m| m.get(&19))
                    .is_none_or(|&d| d == 0)
            );
        }
    }
    Ok(())
}

#[tokio::test]
async fn burning_boats_scatter_parts_and_water_extinguishes_the_survivors() -> Result<()> {
    timeout(Duration::from_secs(22), async {
        let dir = tempfile::tempdir()?;
        hazard_harbor(dir.path())?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Sailor").await?;
        let mut b = Peer::join(game.addr, "Mate").await?;
        let ids = check_hazard_harbor(&mut a).await?;
        assert_eq!(ids, check_hazard_harbor(&mut b).await?);
        let mut late = Peer::join(game.addr, "Chief").await?;
        harbor_controls(&mut late).await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        for name in ["Sailor", "Mate"] {
            let mut peer = Peer::join(game.addr, name).await?;
            harbor_controls(&mut peer).await?;
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn diagonal_launches_keep_independent_speed_limits_until_wall_impact() -> Result<()> {
    use fastnbt::Value;
    timeout(Duration::from_secs(16), async {
        let dir = tempfile::tempdir()?;
        still_pond(dir.path(), -2)?;
        let mut walls = vec![];
        for i in 0..=15 {
            for y in 3..=5 {
                for (x, z) in [(i, 0), (i, 15), (0, i), (15, i)] {
                    walls.push((p(x, y, z), 1, 0));
                }
            }
        }
        World::open(dir.path())?.fixture_blocks(&walls)?;
        let fleet = [
            (9.5, 9.5, 0.4, 0.4),
            (6.5, 9.5, -0.8, 0.2),
            (9.5, 6.5, 0.25, -0.85),
            (6.5, 6.5, -0.30, -0.30),
        ]
        .into_iter()
        .map(|(x, z, vx, vz)| {
            encounters::native_mob(
                "Boat",
                [x, 4.15, z],
                &[
                    (
                        "Motion",
                        Value::List([vx, 0., vz].map(Value::Double).to_vec()),
                    ),
                    ("Rotation", Value::List(vec![Value::Float(0.); 2])),
                ],
            )
        })
        .collect();
        encounters::seed_entities(dir.path(), fleet)?;
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_BOAT_COMPONENTS") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let game = Running::start(dir.path()).await?;
        let (mut a, mut b) = tokio::try_join!(
            Peer::join(game.addr, "Sailor"),
            Peer::join(game.addr, "Mate")
        )?;
        for peer in [&mut a, &mut b] {
            peer.expect_drops(5, 12).await?;
            peer.expect_drops(280, 8).await?;
            let mut sampled = 0;
            for hull in peer.objects.iter().filter(|v| v.kind == 1) {
                let lane = usize::from(hull.pos[0] < 256) + 2 * usize::from(hull.pos[2] < 256);
                let (vx, vz) = [(0.4, 0.4), (-0.4, 0.2), (0.25, -0.4), (-0.3, -0.3)][lane];
                assert!(peer.removed.contains(&hull.id));
                let valid = peer.velocities.iter().any(|&(id, [x, _, z])| {
                    id == hull.id
                        && (1..=11).any(|n| {
                            let scale = 8000. * 0.99_f64.powi(n);
                            x == (vx * scale) as i16 && z == (vz * scale) as i16
                        })
                });
                assert!(valid, "lane {lane} {:?}", peer.velocities);
                sampled |= 1 << lane;
            }
            assert_eq!(sampled, 15);
        }
        game.stop().await
    })
    .await?
}

async fn glance(thrust: f64, wreck: bool) -> Result<()> {
    let dir = tempfile::tempdir()?;
    harbor(dir.path())?;
    let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
    let mut a = Peer::join(game.addr, "Sailor").await?;
    let mut b = Peer::join(game.addr, "Mate").await?;
    b.mob_position(a.entity, |p| p == [400, 128, 304]).await?;
    paddle(&mut a, 0.1, 0.03).await?;
    a.fence().await?;
    b.fence().await?;
    assert_eq!(a.corrections, 0);
    assert_eq!(b.movement[&a.entity], [400, 128, 304]);
    aim_bucket(&mut a, 28., 333).await?;
    let boat = b.object(1, 0).await?;
    a.use_entity(boat.id).await?;
    a.mounted(boat.id).await?;
    b.field(a.entity, 0, 4).await?;
    a.fence().await?;
    let before = a.corrections;
    let mut cadence = tokio::time::interval(Duration::from_millis(50));
    cadence.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        for _ in 0..4 {
            cadence.tick().await;
            paddle(&mut a, thrust, thrust / 2.).await?;
        }
        b.fence().await?;
        if b.removed.contains(&boat.id) || b.movement[&boat.id][0] > 29 * 32 {
            break;
        }
    }
    assert_eq!(b.removed.contains(&boat.id), wreck);
    if !wreck {
        assert_eq!(b.movement[&boat.id][2], 488);
        assert!(!b.saw_drop(5));
        a.use_entity(boat.id).await?;
        a.mounted(-1).await?;
        b.field(a.entity, 0, 0).await?;
        return game.stop().await;
    }
    for peer in [&mut a, &mut b] {
        peer.wait_destroyed(boat.id).await?;
        for (kind, count) in [(5, 3), (280, 2)] {
            for (_, _, [x, _, z]) in peer.expect_drops(kind, count).await? {
                assert_eq!(z, 488);
                assert!((864..=877).contains(&x), "wreck at {x}");
            }
        }
    }
    a.fence().await?;
    b.field(a.entity, 0, 0).await?;
    assert_eq!(a.mounts, [(a.entity, boat.id)]);
    assert_eq!(a.corrections, before);
    let mut late = Peer::join(game.addr, "Dockhand").await?;
    let seat = late.mob_position(a.entity, |_| true).await?;
    assert!(
        (838..=867).contains(&seat[0])
            && (98..=115).contains(&seat[1])
            && (472..=487).contains(&seat[2]),
        "{seat:?}"
    );
    assert!(!late.objects.iter().any(|o| o.id == boat.id));

    // A stale use and paddle must not interfere with ordinary movement.
    a.use_entity(boat.id).await?;
    paddle(&mut a, 0.1, 0.).await?;
    a.step([27.5, 4., 13.5], false).await?;
    for peer in [&mut b, &mut late] {
        peer.mob_position(a.entity, |p| p == [880, 128, 432])
            .await?;
    }
    a.step([27.5, 4., 17.5], true).await?;
    a.fence().await?;
    assert_eq!(a.corrections, before);
    assert_eq!(a.mounts, [(a.entity, boat.id)]);
    game.stop().await?;
    let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
    let mut returned = Peer::join(game.addr, "Sailor").await?;
    returned.fence().await?;
    assert_eq!(returned.pos, [27.5, 4., 17.5]);
    assert!(returned.mounts.is_empty());
    assert!(returned.objects.iter().all(|o| o.kind != 1));
    game.stop().await
}

#[tokio::test]
async fn glancing_crash_releases_the_previous_seat_without_a_dismount_correction() -> Result<()> {
    timeout(Duration::from_secs(30), async {
        glance(0.04, true).await?;
        glance(0.01, false).await
    })
    .await?
}
