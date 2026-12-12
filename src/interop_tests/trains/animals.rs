//! Farm animals beside moving hulls, passenger cars and cargo.
use super::*;

fn animal(kind: &str, pos: [f64; 3]) -> Value {
    encounters::native_mob(
        kind,
        pos,
        &[
            ("Motion", Value::List(vec![Value::Double(0.); 3])),
            ("Rotation", Value::List(vec![Value::Float(0.); 2])),
            ("Health", Value::Short(10)),
            ("Air", Value::Short(300)),
        ],
    )
}

fn traffic(dir: &Path, boat: bool) -> Result<()> {
    let mut w = World::open(dir)?;
    let mut blocks = vec![(p(1, 4, 1), 1, 0)];
    let mut entries = vec![];
    for (i, v) in [0., 0., 0.10, 0.20, 0.21, 0.26, 0.4, 0.4]
        .into_iter()
        .enumerate()
    {
        let z = 2 * i as i32;
        // Keep the two empty controls clear of animals that wander after contact.
        let y = if matches!(i, 1 | 7) { 8 } else { 4 };
        if y == 8 {
            blocks.extend((1..=14).map(|x| (p(x, 7, z), 1, 0)));
        }
        if !boat {
            blocks.extend((1..=14).map(|x| (p(x, y, z), if x < 12 { 66 } else { 27 }, 1)));
        }
        let z = f64::from(z) + 0.5;
        entries.push(if boat {
            boat_at([7., f64::from(y) + 0.301, z], v)
        } else {
            cart_marker([7., f64::from(y) + 0.5, z], v, 1)
        });
        if !matches!(i, 1 | 7) {
            let species = match i {
                5 => "Sheep",
                6 => "Cow",
                _ => "Pig",
            };
            entries.push(animal(species, [if boat { 8.4 } else { 8.1 }, 4.001, z]));
        }
    }
    w.fixture_blocks(&blocks)?;
    for (name, x) in [("driver", 2.5), ("guard", 5.5), ("chief", 7.5)] {
        supplies(&w, name, [x, 4., -8.5], &[])?;
    }
    drop(w);
    encounters::seed_entities(dir, entries)?;
    if let Some(root) = std::env::var_os("KOUSAKA_QA_ANIMAL_CONTACT") {
        std::fs::create_dir_all(&root)?;
        export_region_fixture(
            dir,
            &Path::new(&root).join(if boat { "hulls" } else { "cargo" }),
        )?;
    }
    Ok(())
}

async fn verify(peer: &mut Peer, boat: bool) -> Result<Vec<i32>> {
    let mut species = vec![];
    for _ in 0..6 {
        let animal = peer.mob().await?;
        assert_eq!(animal.meta[&0] & 4, 0);
        species.push(animal.kind);
    }
    species.sort_unstable();
    assert_eq!(species, [90, 90, 90, 90, 91, 92]);
    let wanted = if boat { 5 } else { 8 };
    while peer.objects.len() < wanted {
        peer.packet(0x17).await?;
        peer.read_object().await?;
    }
    if boat {
        peer.expect_drops(5, 9).await?;
        peer.expect_drops(280, 6).await?;
    }
    peer.fence().await?;
    let mut ids = vec![];
    for o in &peer.objects {
        if peer.removed.contains(&o.id) {
            continue;
        }
        let [x, _, z] = peer.movement[&o.id];
        let row = z / 64;
        if boat {
            assert!(
                matches!(row, 0..=3 | 7),
                "unexpected surviving hull {row} at {x}"
            );
            if row == 7 {
                assert!(x >= 244);
            }
        } else {
            assert_eq!(o.kind, 11);
            match row {
                1 => assert_eq!(x, 224),
                7 => assert!(x >= 360),
                _ => assert!(x < 224, "cargo row {row}, x {x}"),
            }
        }
        ids.push(o.id);
    }
    assert_eq!(ids.len(), wanted);
    ids.sort_unstable();
    Ok(ids)
}

#[tokio::test]
async fn livestock_deflect_storage_carts_and_break_fast_hulls() -> Result<()> {
    timeout(Duration::from_secs(27), async {
        for boat in [true, false] {
            let dir = tempfile::tempdir()?;
            traffic(dir.path(), boat)?;
            let game = Running::start(dir.path()).await?;
            let mut driver = Peer::join(game.addr, "Driver").await?;
            let mut witness = Peer::join(game.addr, "Guard").await?;
            tokio::time::sleep(Duration::from_secs(2)).await;
            let mut chief = Peer::join(game.addr, "Chief").await?;
            let ids = verify(&mut driver, boat).await?;
            assert_eq!(ids, verify(&mut witness, boat).await?);
            assert_eq!(ids, verify(&mut chief, boat).await?);
            game.stop().await?;
            let game = Running::start(dir.path()).await?;
            let mut returning = Peer::join(game.addr, "Driver").await?;
            verify(&mut returning, boat).await?;
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}

fn seating(dir: &Path, export: bool) -> Result<()> {
    let mut w = World::open(dir)?;
    let mut entities = vec![];
    let mut rails = vec![];
    for (row, speed) in [0.16, 0.16, 0.16, 0.104, 0.105, 0.16, 0.16, 0.16]
        .into_iter()
        .enumerate()
    {
        let z = 2 * row as i32;
        // The just-fast-enough cart collects a pig in column zero and
        // coasts across the border to the next column's brake.
        let offset = if row == 4 { 8 } else { 0 };
        rails.extend((1..=14).map(|x| {
            (
                p(x + offset, 4, z),
                if (4..8).contains(&x) { 66 } else { 27 },
                1,
            )
        }));
        let z = f64::from(z) + 0.5;
        let start = if row == 4 { 14.75 } else { 7. };
        entities.push(cart_marker([start, 4.5, z], speed, 0));
        let species = match row {
            5 => "Sheep",
            6 => "Cow",
            7 => "Chicken",
            _ => "Pig",
        };
        entities.push(animal(
            species,
            [if row == 7 { 7.82 } else { start + 1.12 }, 4.001, z],
        ));
    }
    w.fixture_blocks(&rails)?;
    for (name, x) in [("driver", 5.5), ("guard", 3.5), ("chief", 1.5)] {
        supplies(&w, name, [x, 4., 2.5], &[])?;
    }
    drop(w);
    encounters::seed_entities(dir, entities)?;
    if export && let Some(root) = std::env::var_os("KOUSAKA_QA_ANIMAL_CONTACT") {
        std::fs::create_dir_all(&root)?;
        export_region_fixture(dir, &Path::new(&root).join("seats"))?;
    }
    Ok(())
}

async fn passengers(peer: &mut Peer) -> Result<([i32; 8], [i32; 8])> {
    let mut riders = [0; 8];
    for _ in 0..8 {
        let passenger = peer.mob().await?;
        let row = (passenger.pos[2] / 64) as usize;
        riders[row] = passenger.id;
    }
    while peer.objects.len() < 8 {
        peer.packet(0x17).await?;
        peer.read_object().await?;
    }
    let mut carts = [0; 8];
    for o in &peer.objects {
        carts[(o.pos[2] / 64) as usize] = o.id;
    }
    for (row, &id) in riders.iter().enumerate() {
        if row == 3 {
            continue;
        }
        peer.field(id, 0, 4).await?;
        if row == 4 {
            for target in [id, carts[row]] {
                peer.mob_position(target, |[x, _, _]| x >= 512).await?;
            }
        } else {
            peer.mob_position(id, |[x, y, _]| x == 229 && y == 134)
                .await?;
        }
    }
    peer.fence().await?;
    assert_eq!(peer.fields[&riders[3]][&0] & 4, 0);
    assert!(peer.mounts.is_empty());
    Ok((riders, carts))
}

#[tokio::test]
async fn moving_passenger_carts_collect_animals_then_release_them_on_takeover_death_and_breakage()
-> Result<()> {
    timeout(Duration::from_secs(32), async {
        let dir = tempfile::tempdir()?;
        seating(dir.path(), true)?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Driver").await?;
        let mut b = Peer::join(game.addr, "Guard").await?;
        let (riders, carts) = passengers(&mut a).await?;
        assert_eq!((riders, carts), passengers(&mut b).await?);
        let mut c = Peer::join(game.addr, "Chief").await?;
        assert_eq!((riders, carts), passengers(&mut c).await?);
        a.use_entity(carts[0]).await?;
        a.mounted(carts[0]).await?;
        b.field(a.entity, 0, 4).await?;
        for peer in [&mut b, &mut c] {
            peer.field(riders[0], 0, 0).await?;
        }
        a.use_entity(carts[0]).await?;
        a.mounted(-1).await?;
        a.travel([5.5, 4., 2.5], false).await?;
        a.select(276, 0).await?;
        a.attack(riders[1]).await?;
        b.status(riders[1], 2).await?;
        tokio::time::sleep(Duration::from_millis(700)).await;
        b.fence().await?;
        assert_eq!(b.fields[&riders[1]][&0] & 4, 4);
        a.attack(riders[1]).await?;
        b.status(riders[1], 3).await?;
        b.wait_destroyed(riders[1]).await?;
        a.use_entity(carts[1]).await?;
        a.mounted(carts[1]).await?;
        b.field(a.entity, 0, 4).await?;
        for _ in 0..6 {
            a.attack(carts[2]).await?;
        }
        for peer in [&mut b, &mut c] {
            peer.wait_destroyed(carts[2]).await?;
            peer.field(riders[2], 0, 0).await?;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut returning = Peer::join(game.addr, "Driver").await?;
        for _ in 0..7 {
            let m = returning.mob().await?;
            assert_eq!(m.meta[&0] & 4, 0);
        }
        while returning.objects.len() < 7 {
            returning.packet(0x17).await?;
            returning.read_object().await?;
        }
        returning.fence().await?;
        assert_eq!(returning.objects.len(), 7);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn unloading_seated_animals_keeps_two_separate_entities_in_the_native_file() -> Result<()> {
    let dir = tempfile::tempdir()?;
    seating(dir.path(), false)?;
    {
        let mut w = World::open(dir.path())?;
        let (view, _) = w.view(1, (0, 0), 0, &Default::default())?.unwrap();
        w.step_vehicles(3, &[])?;
        let before = w.mobs(&view, HashMap::new());
        assert_eq!(before.iter().filter(|m| m.state().0 & 4 != 0).count(), 7);
        w.leave_view(1);
        for x in 1..=270 {
            w.load((x, 0))?;
        }
        assert!(!w.has_mobs(&view));
    }
    let game = Running::start(dir.path()).await?;
    let mut a = Peer::join(game.addr, "Driver").await?;
    let mut b = Peer::join(game.addr, "Guard").await?;
    for peer in [&mut a, &mut b] {
        for _ in 0..8 {
            let m = peer.mob().await?;
            assert_eq!(m.meta[&0] & 4, 0);
        }
        while peer.objects.len() < 8 {
            peer.packet(0x17).await?;
            peer.read_object().await?;
        }
    }
    game.stop().await
}
