//! Fuel, resume and dismantle furnace carts through independent network players.
use super::*;
use crate::{config::Mode, world::World};
use environment::{held, p, supplies};

#[tokio::test]
async fn two_observers_see_the_last_fuel_tick_then_relighter_turns_the_engine_west() -> Result<()> {
    use fastnbt::Value;
    timeout(Duration::from_secs(18), async {
        let temp = tempfile::tempdir()?;
        {
            let mut w = World::open(temp.path())?;
            let mut line: Vec<_> = (5..=15).map(|x| (p(x, 4, 9), 66, 1)).collect();
            line.push((p(16, 4, 9), 1, 0));
            w.fixture_blocks(&line)?;
            for (name, x) in [("driver", 17.0), ("watcher", 13.5)] {
                supplies(&w, name, [x, 4., 11.5], &[(263, 1, 0)])?;
            }
        }
        encounters::seed_entities(
            temp.path(),
            vec![encounters::native_mob(
                "Minecart",
                [15.51, 4.5, 9.5],
                &[
                    ("Type", Value::Int(2)),
                    ("Fuel", Value::Short(30)),
                    (
                        "Motion",
                        Value::List([0., 0., 0.].map(Value::Double).to_vec()),
                    ),
                    ("PushX", Value::Double(0.)),
                    ("PushZ", Value::Double(0.)),
                ],
            )],
        )?;
        let game = Running::start(temp.path()).await?;
        let mut a = Peer::join(game.addr, "Driver").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        let car = b.object(12, 0).await?;
        for peer in [&mut a, &mut b] {
            peer.field(car.id, 16, 1).await?;
        }
        for peer in [&mut a, &mut b] {
            peer.field(car.id, 16, 0).await?;
        }
        a.use_entity(car.id).await?;
        for peer in [&mut a, &mut b] {
            peer.field(car.id, 16, 1).await?;
            peer.mob_position(car.id, |pos| pos[0] < 14 * 32).await?;
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_wrapped_native_fuel_short_recovers_after_the_seventh_piece_of_coal() -> Result<()> {
    use fastnbt::Value;
    timeout(Duration::from_secs(18), async {
        let temp = tempfile::tempdir()?;
        let dir = temp.path().join("cold-engine");
        let (x, z) = if let Some(source) = std::env::var_os("KOUSAKA_QA_ORIGINAL_OVERFLOW") {
            export_region_fixture(Path::new(&source), &dir)?;
            (1036, 1032)
        } else {
            let mut w = World::open(&dir)?;
            w.fixture_blocks(&(5..=23).map(|x| (p(x, 4, 9), 66, 1)).collect::<Vec<_>>())?;
            drop(w);
            encounters::seed_entities(
                &dir,
                vec![encounters::native_mob(
                    "Minecart",
                    [14.55, 4.5, 9.5],
                    &[
                        ("Type", Value::Int(2)),
                        ("Fuel", Value::Short(-22355)),
                        (
                            "Motion",
                            Value::List([0., 0., 0.].map(Value::Double).to_vec()),
                        ),
                        ("PushX", Value::Double(0.)),
                        ("PushZ", Value::Double(0.)),
                    ],
                )],
            )?;
            (14, 9)
        };
        {
            let w = World::open(&dir)?;
            for (name, dz) in [("driver", 2.), ("watcher", -2.)] {
                supplies(
                    &w,
                    name,
                    [f64::from(x) - 1., 4., f64::from(z) + dz],
                    &[(263, 7, 0)],
                )?;
            }
        }
        let game = Running::configured(&dir, &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Driver").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        let car = b.object(12, 0).await?;
        for _ in 0..6 {
            a.use_entity(car.id).await?;
        }
        a.fence().await?;
        tokio::time::sleep(Duration::from_millis(220)).await;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            assert_ne!(peer.fields.get(&car.id).and_then(|f| f.get(&16)), Some(&1));
        }
        a.use_entity(car.id).await?;
        for peer in [&mut a, &mut b] {
            peer.field(car.id, 16, 1).await?;
        }
        game.stop().await?;
        let game = Running::configured(&dir, &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Driver").await?;
        let car = a.object(12, 0).await?;
        assert_eq!(a.initial_inventory[36], None);
        a.field(car.id, 16, 1).await?;
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_survival_engine_crosses_a_chunk_and_resumes_with_its_fuel_after_restart() -> Result<()> {
    timeout(Duration::from_secs(25), async {
        let temp = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(temp.path(), Some(Mode::Survival))?;
            let mut line: Vec<_> = (12..24).map(|x| (p(x, 4, 9), 66, 1)).collect();
            line.push((p(24, 4, 9), 1, 0));
            w.fixture_blocks(&line)?;
            supplies(&w, "stoker", [12.5, 4., 7.5], &[(343, 1, 0), (263, 2, 1)])?;
            supplies(&w, "porter", [21.5, 4., 7.5], &[])?;
        }
        let game = Running::configured(temp.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Stoker").await?;
        let mut b = Peer::join(game.addr, "Porter").await?;
        a.use_face(14, 4, 9, 1).await?;
        let car = b.object(12, 0).await?;
        assert_eq!(a.object(12, 0).await?.id, car.id);
        held(&mut a, 1, 263, 1).await?;
        a.use_entity(car.id).await?;
        for peer in [&mut a, &mut b] {
            peer.field(car.id, 16, 1).await?;
            peer.mob_position(car.id, |pos| pos[0] > 16 * 32).await?;
            assert!(peer.mounts.is_empty());
        }
        game.stop().await?;
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_ENGINE_EXPORT") {
            export_region_fixture(temp.path(), Path::new(&dest))?;
        }
        let game = Running::configured(temp.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Stoker").await?;
        let mut b = Peer::join(game.addr, "Porter").await?;
        assert_eq!(a.initial_inventory[36], None);
        assert_eq!(a.initial_inventory[37], Some((263, 1, 1)));
        let car = a.object(12, 0).await?;
        assert_eq!(b.object(12, 0).await?.id, car.id);
        for peer in [&mut a, &mut b] {
            peer.field(car.id, 16, 1).await?;
            peer.mob_position(car.id, |pos| pos[0] == 752 && pos[1] == 144)
                .await?;
        }
        b.travel([23.5, 4., 7.0], false).await?;
        for _ in 0..6 {
            b.attack(car.id).await?;
        }
        for kind in [328, 61] {
            let item = b.spawned_item((kind, 1, 0)).await?;
            assert_eq!(a.spawned_item((kind, 1, 0)).await?, item);
            assert_eq!(item.1, [752, 144, 304]);
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn an_imported_engine_arrives_under_its_own_power_and_two_creative_players_refuel_it()
-> Result<()> {
    use fastnbt::Value;
    timeout(Duration::from_secs(23), async {
        let temp = tempfile::tempdir()?;
        let dir = temp.path().join("station");
        let (x, z) = if let Some(source) = std::env::var_os("KOUSAKA_QA_ORIGINAL_ENGINE") {
            export_region_fixture(Path::new(&source), &dir)?;
            (1032, 1032)
        } else {
            let mut w = World::open(&dir)?;
            let mut tracks: Vec<_> = (6..27).map(|x| (p(x, 4, 9), 66, 1)).collect();
            tracks.push((p(27, 4, 9), 1, 0));
            w.fixture_blocks(&tracks)?;
            drop(w);
            encounters::seed_entities(
                &dir,
                vec![encounters::native_mob(
                    "Minecart",
                    [14.5, 4.5, 9.5],
                    &[
                        ("Type", Value::Int(2)),
                        ("Fuel", Value::Short(1000)),
                        (
                            "Motion",
                            Value::List([0.16, 0., 0.].map(Value::Double).to_vec()),
                        ),
                        ("PushX", Value::Double(0.16)),
                        ("PushZ", Value::Double(0.)),
                    ],
                )],
            )?;
            (12, 9)
        };
        let end = x + 15;
        {
            let w = World::open(&dir)?;
            for name in ["driver", "fireman"] {
                supplies(
                    &w,
                    name,
                    [f64::from(end) - 2.5, 4., f64::from(z) + 2.5],
                    &[(263, 2, 0)],
                )?;
            }
        }
        let game = Running::configured(&dir, &[], Some(Mode::Creative)).await?;
        let mut a = Peer::join(game.addr, "Driver").await?;
        let mut b = Peer::join(game.addr, "Fireman").await?;
        let cart = a.object(12, 0).await?;
        assert_eq!(b.object(12, 0).await?.id, cart.id);
        for peer in [&mut a, &mut b] {
            peer.field(cart.id, 16, 1).await?;
            peer.mob_position(cart.id, |pos| pos[0] == end * 32 - 16)
                .await?;
        }
        a.use_entity(cart.id).await?;
        b.use_entity(cart.id).await?;
        a.fence().await?;
        b.fence().await?;
        game.stop().await?;
        let game = Running::configured(&dir, &[], Some(Mode::Creative)).await?;
        for name in ["Driver", "Fireman"] {
            let peer = Peer::join(game.addr, name).await?;
            assert_eq!(peer.initial_inventory[36], Some((263, 1, 0)));
        }
        game.stop().await
    })
    .await?
}
