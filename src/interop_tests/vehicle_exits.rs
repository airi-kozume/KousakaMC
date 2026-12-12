//! A rider removes the support, then checks centering and camera order.
use super::*;
use crate::world::World;
use environment::{p, supplies};
use fastnbt::Value;

fn perch(dir: &Path, boat: bool, hazard: u8) -> Result<()> {
    let mut w = World::open(dir)?;
    let mut terrain = vec![];
    for x in [2, 4, 6] {
        terrain.push((p(x, 7, 2), 1, 0));
    }
    if hazard == 11 {
        for x in 1..=3 {
            for z in 1..=3 {
                terrain.push((p(x, 3, z), 11, 0));
            }
        }
    } else if matches!(hazard, 51 | 81) {
        terrain.push((p(2, 3, 2), if hazard == 81 { 12 } else { 87 }, 0));
        terrain.push((p(2, 4, 2), hazard, 0));
    }
    w.fixture_blocks(&terrain)?;
    supplies(&w, "driver", [4.5, 8., 2.5], &[])?;
    supplies(&w, "watcher", [6.5, 8., 2.5], &[])?;
    drop(w);
    let name = if boat { "Boat" } else { "Minecart" };
    encounters::seed_entities(
        dir,
        vec![encounters::native_mob(
            name,
            [2.5, if boat { 8.301 } else { 8.351 }, 2.5],
            &[
                ("Type", Value::Int(0)),
                ("Motion", Value::List(vec![Value::Double(0.); 3])),
                ("Rotation", Value::List(vec![Value::Float(0.); 2])),
            ],
        )],
    )?;
    if let Some(dest) = std::env::var_os("KOUSAKA_QA_VEHICLE_EXITS") {
        export_region_fixture(dir, &Path::new(&dest).join(format!("{name}-{hazard}")))?;
    }
    Ok(())
}

async fn change_seat(
    a: &mut Peer,
    b: &mut Peer,
    id: i32,
    target: i32,
    expected: [f64; 3],
) -> Result<()> {
    a.packet(0x27).await?;
    assert_eq!(a.socket.read_i32().await?, a.entity);
    assert_eq!(a.socket.read_i32().await?, target);
    a.packet(0x0d).await?;
    let x = a.socket.read_f64().await?;
    let eye = a.socket.read_f64().await?;
    let y = a.socket.read_f64().await?;
    let z = a.socket.read_f64().await?;
    a.socket.read_exact(&mut [0u8; 9]).await?;
    assert_eq!(eye, y + f64::from(1.62_f32));
    assert!(
        !a.removed.contains(&id),
        "vehicle disappeared before rider correction"
    );
    let pos = [x, y, z];
    assert!(
        pos.iter().zip(expected).all(|(v, f)| (v - f).abs() < 1e-5),
        "wanted {expected:?}, got {pos:?}"
    );
    b.field_matches(a.entity, 0, |flags| (flags & 4 != 0) == (target == id))
        .await?;
    assert!(b.mounts.is_empty());
    Ok(())
}

async fn course(boat: bool, hazard: u8) -> Result<()> {
    let dir = tempfile::tempdir()?;
    perch(dir.path(), boat, hazard)?;
    let game = Running::start(dir.path()).await?;
    let mut a = Peer::join(game.addr, "Driver").await?;
    let mut b = Peer::join(game.addr, "Watcher").await?;
    let kind = if boat { 1 } else { 10 };
    let id = a.object(kind, 0).await?.id;
    assert_eq!(id, b.object(kind, 0).await?.id);
    a.use_entity(id).await?;
    change_seat(&mut a, &mut b, id, id, [4.5, 8., 2.5]).await?;
    a.use_entity(id).await?;
    let exit = [2.5, if boat { 8.6 } else { 8.7 }, 2.5];
    change_seat(&mut a, &mut b, id, -1, exit).await?;
    a.step(exit, false).await?;
    a.use_entity(id).await?;
    change_seat(&mut a, &mut b, id, id, exit).await?;
    if hazard == 2 {
        for _ in 0..8 {
            b.attack(id).await?;
        }
    } else {
        a.dig(2, 7, 2).await?;
        b.expect_change([2, 7, 2], 0, 0).await?;
    }
    let y = match (boat, hazard) {
        (_, 2) => exit[1],
        (true, 11) => 4.0773231455377115,
        (false, 11) => 3.7,
        (true, 51) => 4.6,
        (false, 51) => 4.7,
        (true, 81) => 5.5375,
        (false, 81) => 5.6375,
        _ => unreachable!(),
    };
    change_seat(&mut a, &mut b, id, -1, [2.5, y, 2.5]).await?;
    for peer in [&mut a, &mut b] {
        peer.wait_destroyed(id).await?;
        peer.fence().await?;
        assert_eq!(peer.removed.iter().filter(|&&n| n == id).count(), 1);
        assert!(peer.mounts.is_empty());
    }
    game.stop().await
}

#[tokio::test]
async fn dismount_and_removal_on_fire_lava_and_cactus_center_each_rider() -> Result<()> {
    timeout(Duration::from_secs(32), async {
        for boat in [true, false] {
            for hazard in [51, 11, 81, 2] {
                course(boat, hazard).await?;
            }
        }
        Ok(())
    })
    .await?
}

fn gateway(dir: &Path, boat: bool, end: bool) -> Result<()> {
    let mut w = World::open(dir)?;
    let mut frame = vec![];
    if end {
        for x in [1, 2] {
            frame.push((p(x, 4, 2), 119, 0));
        }
    } else {
        for x in 0..=3 {
            for y in 3..=7 {
                let edge = matches!(x, 0 | 3) || matches!(y, 3 | 7);
                frame.push((p(x, y, 2), if edge { 49 } else { 90 }, 0));
            }
        }
    }
    w.fixture_blocks(&frame)?;
    supplies(&w, "driver", [2.5, 4., 4.5], &[])?;
    supplies(&w, "watcher", [4.5, 4., 4.5], &[])?;
    drop(w);
    let name = if boat { "Boat" } else { "Minecart" };
    encounters::seed_entities(
        dir,
        vec![encounters::native_mob(
            name,
            [2., if boat { 4.301 } else { 4.351 }, 2.5],
            &[
                ("Type", Value::Int(0)),
                ("Motion", Value::List(vec![Value::Double(0.); 3])),
                ("Rotation", Value::List(vec![Value::Float(0.); 2])),
            ],
        )],
    )?;
    if let Some(dest) = std::env::var_os("KOUSAKA_QA_VEHICLE_PORTALS") {
        let portal = if end { "End" } else { "Nether" };
        export_region_fixture(dir, &Path::new(&dest).join(format!("{name}-{portal}")))?;
    }
    Ok(())
}

async fn portal_ride(boat: bool, end: bool) -> Result<()> {
    let dir = tempfile::tempdir()?;
    gateway(dir.path(), boat, end)?;
    let game = Running::start(dir.path()).await?;
    let mut a = Peer::join(game.addr, "Driver").await?;
    let mut b = Peer::join(game.addr, "Watcher").await?;
    let kind = if boat { 1 } else { 10 };
    let id = a.object(kind, 0).await?.id;
    assert_eq!(id, b.object(kind, 0).await?.id);
    assert_eq!(b.at(2, 4, 2).id, if end { 119 } else { 90 });
    a.use_entity(id).await?;
    change_seat(&mut a, &mut b, id, id, [2.5, 4., 4.5]).await?;
    // Confirm a full position echo inside the portal does not bypass the seat.
    a.step([2., 4.7, 2.5], false).await?;
    let mut cadence = tokio::time::interval(Duration::from_millis(50));
    for _ in 0..if end { 26 } else { 105 } {
        cadence.tick().await;
        boats::paddle(&mut a, 0., 0.).await?;
    }
    for peer in [&mut a, &mut b] {
        peer.fence().await?;
        assert!(!peer.removed.contains(&id));
        assert!(peer.mounts.is_empty());
    }
    assert_ne!(b.fields[&a.entity][&0] & 4, 0);
    a.use_entity(id).await?;
    let exit = [2., if boat { 4.6 } else { 4.7 }, 2.5];
    change_seat(&mut a, &mut b, id, -1, exit).await?;
    let start = std::time::Instant::now();
    a.step(exit, false).await?;
    if end {
        a.arrive(1, "default").await?;
    } else {
        a.arrive(-1, "flat").await?;
        assert!(start.elapsed() >= Duration::from_millis(3500));
    }
    b.fence().await?;
    assert!(!b.removed.contains(&id));
    assert_eq!(b.at(2, 4, 2).id, if end { 119 } else { 90 });
    game.stop().await?;
    let game = Running::start(dir.path()).await?;
    let mut returned = Peer::join(game.addr, "Watcher").await?;
    let cart = returned.object(kind, 0).await?;
    assert_eq!((cart.pos[0], cart.pos[2]), (64, 80));
    game.stop().await
}

#[tokio::test]
async fn occupied_mounts_wait_for_dismount_before_nether_entry() -> Result<()> {
    timeout(Duration::from_secs(65), async {
        portal_ride(true, false).await?;
        portal_ride(false, false).await
    })
    .await?
}

#[tokio::test]
async fn occupied_mounts_wait_for_dismount_before_end_entry() -> Result<()> {
    timeout(Duration::from_secs(42), async {
        portal_ride(true, true).await?;
        portal_ride(false, true).await
    })
    .await?
}
