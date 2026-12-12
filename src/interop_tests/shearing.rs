//! Two keepers shear the same mooshroom, preserve its calf and collect its mushrooms after restart.
use super::*;
use crate::{config::Mode, world::World};
use environment::{held, p, supplies};
use fastnbt::Value;
use std::collections::{BTreeSet, HashMap};

fn native(dir: &Path) -> Result<Vec<HashMap<String, Value>>> {
    let file = std::fs::File::open(dir.join("region/r.0.0.mca"))?;
    let mut region = fastanvil::Region::from_stream(file)?;
    let mut entities = Vec::new();
    for cx in 0..2 {
        let Some(bytes) = region.read_chunk(cx, 0)? else {
            continue;
        };
        let Value::Compound(root) = fastnbt::from_bytes::<Value>(&bytes)? else {
            unreachable!()
        };
        let Value::Compound(level) = &root["Level"] else {
            unreachable!()
        };
        if let Some(Value::List(list)) = level.get("Entities") {
            entities.extend(list.iter().filter_map(|v| match v {
                Value::Compound(t) => Some(t.clone()),
                _ => None,
            }));
        }
    }
    Ok(entities)
}

fn animal(pos: [f64; 3], age: i32, health: i16) -> Value {
    encounters::native_mob(
        "MushroomCow",
        pos,
        &[
            ("Age", Value::Int(age)),
            ("Health", Value::Short(health)),
            ("Motion", Value::List(vec![Value::Double(0.); 3])),
            (
                "Rotation",
                Value::List(vec![Value::Float(75.), Value::Float(0.)]),
            ),
            ("InLove", Value::Int(0)),
        ],
    )
}

async fn pair(peer: &mut Peer) -> Result<Vec<PeerMob>> {
    Ok(vec![peer.mob().await?, peer.mob().await?])
}

async fn shear(mode: Mode) -> Result<()> {
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    encounters::seed_entities(
        dir,
        vec![
            animal([15.5, 4., 8.5], 6000, 9),
            animal([12.5, 4., 9.5], -24000, 10),
        ],
    )?;
    {
        let mut w = World::open(dir)?;
        let floor = (9..=18)
            .flat_map(|x| (5..=13).map(move |z| (p(x, 3, z), 1, 0)))
            .collect::<Vec<_>>();
        w.fixture_blocks(&floor)?;
        for (name, z) in [("keeper", 7.5), ("neighbor", 11.5), ("visitor", 6.5)] {
            supplies(
                &w,
                name,
                [11.5, 4., z],
                &[(359, 1, 7), (325, 1, 0), (281, 2, 0), (325, 1, 0)],
            )?;
        }
    }
    let game = Running::configured(dir, &[], Some(mode)).await?;
    let mut a = Peer::join(game.addr, "Keeper").await?;
    let mut b = Peer::join(game.addr, "Neighbor").await?;
    let herd = pair(&mut a).await?;
    pair(&mut b).await?;
    let adult = herd.iter().find(|m| m.meta[&12] > 0).unwrap();
    let calf = herd.iter().find(|m| m.meta[&12] < 0).unwrap();
    a.use_entity(calf.id).await?;
    for peer in [&mut a, &mut b] {
        assert!(peer.observed_drops(40).await?.is_empty());
    }
    held(&mut a, 1, 325, 0).await?;
    a.use_entity(calf.id).await?;
    held(&mut b, 2, 281, 0).await?;
    b.use_entity(calf.id).await?;
    for peer in [&mut a, &mut b] {
        held(peer, 0, 359, 7).await?;
    }
    let (one, two) = tokio::join!(a.use_entity(adult.id), b.use_entity(adult.id));
    one?;
    two?;
    let cow = a.mob().await?;
    assert_eq!(cow.kind, 92);
    assert_eq!(cow.meta[&12], 0);
    assert_ne!(cow.id, adult.id);
    assert_eq!(b.mob().await?.id, cow.id);
    for peer in [&mut a, &mut b] {
        peer.wait_destroyed(adult.id).await?;
    }
    let mut a_drops = BTreeSet::new();
    let mut b_drops = BTreeSet::new();
    for _ in 0..5 {
        let (id, pos) = a.spawned_item((40, 1, 0)).await?;
        assert!((40..=42).contains(&(pos[1] - cow.pos[1])));
        a_drops.insert(id);
        b_drops.insert(b.spawned_item((40, 1, 0)).await?.0);
    }
    assert_eq!(a_drops.len(), 5);
    assert_eq!(a_drops, b_drops);
    a.use_entity(adult.id).await?;
    a.use_entity(cow.id).await?;
    a.use_entity(calf.id).await?;
    for peer in [&mut a, &mut b] {
        // The five expected spawn packets were consumed above; retries must add none.
        assert!(peer.observed_drops(40).await?.is_empty());
    }
    let mut late = Peer::join(game.addr, "Visitor").await?;
    let seen = pair(&mut late).await?;
    assert!(seen.iter().any(|m| m.id == cow.id));
    assert!(seen.iter().any(|m| m.id == calf.id));
    game.stop().await?;
    let saved = native(dir)?;
    let cows: Vec<_> = saved
        .iter()
        .filter(|t| t["id"] == Value::String("Cow".into()))
        .collect();
    assert_eq!(cows.len(), 1);
    assert_eq!(cows[0]["Health"].as_i64(), Some(9));
    assert_eq!(cows[0]["Age"].as_i64(), Some(0));
    assert_eq!(cows[0]["InLove"].as_i64(), Some(0));
    let calves: Vec<_> = saved
        .iter()
        .filter(|t| t["id"] == Value::String("MushroomCow".into()))
        .collect();
    assert_eq!(calves.len(), 1);
    assert!(calves[0]["Age"].as_i64().unwrap() < 0);
    assert_eq!(
        saved
            .iter()
            .filter(|t| t["id"] == Value::String("Item".into()))
            .count(),
        5
    );
    if matches!(mode, Mode::Survival)
        && let Some(path) = std::env::var_os("KOUSAKA_SHEARING_EXPORT")
    {
        export_region_fixture(dir, Path::new(&path))?;
    }
    let game = Running::configured(dir, &[], Some(mode)).await?;
    let mut a = Peer::join(game.addr, "Keeper").await?;
    let mut b = Peer::join(game.addr, "Neighbor").await?;
    assert_eq!(a.initial_inventory[36], Some((359, 1, 7)));
    assert_eq!(b.initial_inventory[36], Some((359, 1, 7)));
    assert_eq!(a.initial_inventory[37], Some((335, 1, 0)));
    assert_eq!(b.initial_inventory[38], Some((281, 2, 0)));
    assert!(!b.initial_inventory.iter().flatten().any(|s| s.0 == 282));
    let herd = pair(&mut a).await?;
    pair(&mut b).await?;
    let cow = herd.iter().find(|m| m.kind == 92).unwrap();
    assert_eq!(cow.meta[&12], 0);
    // A late arrival can first see drops in a different order as the
    // neighboring chunks stream. Compare the complete set of live IDs.
    let mut mushrooms = Vec::new();
    let mut observers = BTreeSet::new();
    for _ in 0..5 {
        mushrooms.push(a.spawned_item((40, 1, 0)).await?);
        assert!(observers.insert(b.spawned_item((40, 1, 0)).await?.0));
    }
    assert_eq!(
        mushrooms.iter().map(|m| m.0).collect::<BTreeSet<_>>(),
        observers
    );
    held(&mut a, 3, 325, 0).await?;
    a.use_entity(cow.id).await?;
    held(&mut b, 2, 281, 0).await?;
    b.use_entity(cow.id).await?;
    b.fence().await?;
    for (id, pos) in mushrooms {
        let [x, _, z] = pos.map(|n| f64::from(n) / 32.);
        b.travel([x, 4., z], false).await?;
        b.collected(id, b.entity).await?;
        a.collected(id, b.entity).await?;
    }
    game.stop().await?;
    let w = World::open(dir)?;
    let one = w.player("keeper")?.unwrap().1;
    let two = w.player("neighbor")?.unwrap().1;
    assert_eq!(one.slots[36].as_ref().unwrap().damage, 7);
    assert_eq!(two.slots[36].as_ref().unwrap().damage, 7);
    assert_eq!(one.slots[37].as_ref().unwrap().id, 335);
    assert_eq!(one.slots[39].as_ref().unwrap().id, 335);
    assert_eq!(two.slots[38].as_ref().unwrap().id, 281);
    assert_eq!(two.slots[38].as_ref().unwrap().count, 2);
    assert_eq!(
        two.slots
            .iter()
            .flatten()
            .filter(|s| s.id == 40)
            .map(|s| i32::from(s.count))
            .sum::<i32>(),
        5
    );
    Ok(())
}

#[tokio::test]
async fn two_survival_keepers_shear_one_mooshroom_and_recover_five_mushrooms_after_restart()
-> Result<()> {
    timeout(Duration::from_secs(20), shear(Mode::Survival)).await?
}

#[tokio::test]
async fn creative_keepers_also_keep_their_unworn_shears_and_share_one_cow() -> Result<()> {
    timeout(Duration::from_secs(20), shear(Mode::Creative)).await?
}
