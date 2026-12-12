//! Unmounted farm animals beside moving hulls, passenger cars and cargo.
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
