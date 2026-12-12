//! Place vehicles and loose entities in the same cells, then observe the survivors.
use super::*;
use crate::inventory::Item;

fn fixture(dir: &Path, course: &str) -> Result<()> {
    let mut world = World::open(dir)?;
    let mut blocks = vec![(p(2, 4, 0), 1, 0)];
    let mut fleet = Vec::new();
    let landing = course == "drop";
    let boat = course == "boat";
    if landing {
        blocks.extend([7, 9, 11, 13].map(|x| (p(x, 7, 6), 1, 0)));
    }
    let gaps = if landing {
        [0., 0.25, 0.49, 0., 0.60, 0.62, 0.95, 1.3]
    } else {
        [0.59, 0.62, 0.8, 0.95, 1.1, 1.3, 1.6, 4.]
    };
    for (row, gap) in gaps.into_iter().enumerate() {
        let gap = if course == "moving" && row == 0 {
            0.25
        } else {
            gap
        };
        let z = 2 * row as i32;
        if course == "rail" {
            blocks.extend((1..=14).map(|x| (p(x, 4, z), if x < 12 { 66 } else { 27 }, 1)));
        }
        let z = f64::from(z) + 0.5;
        let y = match course {
            "rail" => 4.5,
            "drop" => 8.351,
            _ => 4.351,
        };
        fleet.push(if boat {
            boat_marker(7., z, 0.4)
        } else {
            cart_marker([7., y, z], if landing { 0. } else { 0.4 }, 0)
        });
        let orb = matches!(course, "flat" | "rail" | "boat") && row % 2 == 1;
        let speed = if course == "moving" { 0.09 } else { 0. };
        let payload = if orb {
            ("Value", Value::Short(1))
        } else {
            (
                "Item",
                Value::Compound(Item::new(264, 1, 0).native_stack()?),
            )
        };
        fleet.push(encounters::native_mob(
            if orb { "XPOrb" } else { "Item" },
            [
                7. + gap + if boat { 0.26 } else { 0. },
                if orb { 4.251 } else { 4.126 },
                z,
            ],
            &[
                payload,
                ("Rotation", Value::List(vec![Value::Float(0.); 2])),
                (
                    "Motion",
                    Value::List([speed, 0., 0.].map(Value::Double).to_vec()),
                ),
                ("Health", Value::Short(5)),
                ("Age", Value::Short(30)),
            ],
        ));
    }
    world.fixture_blocks(&blocks)?;
    for (name, x) in [("driver", 9.5), ("guard", 11.5), ("chief", 13.5)] {
        supplies(
            &world,
            name,
            if landing { [x, 8., 6.5] } else { [x, 4., -8.5] },
            &[],
        )?;
    }
    drop(world);
    encounters::seed_entities(dir, fleet)?;
    if let Some(root) = std::env::var_os("KOUSAKA_QA_LOOSE_CONTACT") {
        std::fs::create_dir_all(&root)?;
        export_region_fixture(dir, &Path::new(&root).join(course))?;
    }
    Ok(())
}

async fn check(peer: &mut Peer, course: &str, fresh: bool) -> Result<Vec<i32>> {
    let orb_count = if matches!(course, "flat" | "rail" | "boat") {
        4
    } else {
        0
    };
    let missing = usize::from(fresh && course == "drop");
    peer.expect_drops(264, 8 - orb_count - missing).await?;
    while peer.orbs.len() < orb_count {
        peer.packet(0x1a).await?;
        peer.read_orb().await?;
    }
    let expected = match course {
        "rail" => [389, 224, 229, 234, 239, 245, 255, 332],
        "boat" => [249, 0, 0, 0, 0, 245, 249, 249],
        "moving" => [249, 224, 229, 234, 242, 249, 249, 249],
        "drop" => [224; 8],
        _ => [249, 224, 229, 234, 239, 245, 249, 249],
    };
    if course == "boat" {
        peer.expect_drops(5, 12).await?;
        peer.expect_drops(280, 8).await?;
    }
    let wanted = expected.iter().filter(|&&v| v != 0).count();
    while peer.objects.len() < wanted {
        peer.packet(0x17).await?;
        peer.read_object().await?;
    }
    peer.fence().await?;
    let mut ids = vec![0; 8];
    for o in &peer.objects {
        if peer.removed.contains(&o.id) {
            continue;
        }
        let [x, y, z] = peer.movement[&o.id];
        let row = ((z - 16) / 64) as usize;
        assert_eq!(z, 16 + 64 * row as i32);
        let target = expected[row];
        assert_ne!(target, 0, "{course}, row {row}");
        // Loose items can move before the vehicle gets a viewer. Bound
        // contacts by their initial face and maximum grass slide (7/32).
        let bounds = match (course, row) {
            ("moving", 1..=5) => {
                let initial = [0, 224, 229, 234, 239, 245][row];
                initial..=(initial + 7).min(249)
            }
            ("rail", 0) => target - 2..=target + 2,
            _ => target..=target,
        };
        assert!(bounds.contains(&x), "{course}, row {row}: {x} vs {target}");
        let height = match course {
            "drop" if matches!(row, 0 | 1 | 2 | 4) => 147,
            "rail" => 144,
            "boat" => 137,
            _ => 139,
        };
        assert_eq!(y, height, "{course}, row {row}");
        assert_eq!(ids[row], 0);
        ids[row] = o.id;
    }
    assert_eq!(ids.iter().filter(|&&id| id != 0).count(), wanted);
    Ok(ids)
}

#[tokio::test]
async fn vehicles_meet_diamonds_and_orbs_on_rails_grass_and_in_a_fall() -> Result<()> {
    timeout(Duration::from_secs(45), async {
        for course in ["flat", "rail", "boat", "moving", "drop"] {
            let dir = tempfile::tempdir()?;
            fixture(dir.path(), course)?;
            let game = Running::start(dir.path()).await?;
            let mut a = Peer::join(game.addr, "Driver").await?;
            let mut b = Peer::join(game.addr, "Guard").await?;
            let actor = a.entity;
            if course == "drop" {
                let vehicle = a.object_at(10, [224, 267, 208]).await?;
                let items = a.expect_drops(264, 8).await?;
                b.expect_drops(264, 8).await?;
                let stack = items.into_iter().find(|(_, _, p)| p[2] == 208).unwrap().0;
                a.use_entity(vehicle.id).await?;
                a.mounted(vehicle.id).await?;
                b.field(actor, 0, 4).await?;
                a.dig(7, 7, 6).await?;
                for peer in [&mut a, &mut b] {
                    peer.collected(stack, actor).await?;
                }
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
            let mut c = Peer::join(game.addr, "Chief").await?;
            let ids = check(&mut a, course, false).await?;
            assert_eq!(ids, check(&mut b, course, false).await?);
            assert_eq!(ids, check(&mut c, course, true).await?);
            if course == "drop" {
                c.field(actor, 0, 4).await?;
                a.use_entity(ids[3]).await?;
                a.mounted(-1).await?;
            }
            game.stop().await?;
            let game = Running::start(dir.path()).await?;
            let mut returning = Peer::join(game.addr, "Driver").await?;
            check(&mut returning, course, true).await?;
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}
