//! Independent ranchers breed native livestock across a chunk boundary and restart twice.
use super::*;
use crate::{config::Mode, world::World};
use environment::{held, p, supplies};
use fastnbt::Value;
use std::collections::HashMap;

pub(super) fn records(dir: &Path) -> Result<Vec<HashMap<String, Value>>> {
    let file = std::fs::File::open(dir.join("region/r.0.0.mca"))?;
    let mut region = fastanvil::Region::from_stream(file)?;
    let mut animals = Vec::new();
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
        if let Some(Value::List(entities)) = level.get("Entities") {
            animals.extend(entities.iter().filter_map(|entity| match entity {
                Value::Compound(t) if t.contains_key("Age") => Some(t.clone()),
                _ => None,
            }));
        }
    }
    Ok(animals)
}

fn ranch(dir: &Path, name: &str) -> Result<()> {
    {
        let mut world = World::open(dir)?;
        let floor = (11..=21)
            .flat_map(|x| (3..=13).map(move |z| (p(x, 3, z), 1, 0)))
            .collect::<Vec<_>>();
        world.fixture_blocks(&floor)?;
        for (who, x) in [("rancher", 14.5), ("neighbor", 17.5), ("visitor", 16.)] {
            supplies(&world, who, [x, 4., 6.5], &[(296, 5, 0)])?;
        }
    }
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(dir.join("region/r.0.0.mca"))?;
    let mut region = fastanvil::Region::from_stream(file)?;
    for (cx, x, color) in [(0, 14.5, 11), (1, 17.5, 14)] {
        let mut root: Value = fastnbt::from_bytes(&region.read_chunk(cx, 0)?.unwrap())?;
        let Value::Compound(root_tag) = &mut root else {
            unreachable!()
        };
        let Some(Value::Compound(level)) = root_tag.get_mut("Level") else {
            unreachable!()
        };
        let animal = encounters::native_mob(
            name,
            [x, 4., 8.5],
            &[
                ("Age", Value::Int(0)),
                (
                    "Health",
                    Value::Short(match name {
                        "Sheep" => 8,
                        "Chicken" => 4,
                        _ => 10,
                    }),
                ),
                ("InLove", Value::Int(0)),
                ("Color", Value::Byte(color)),
                ("Motion", Value::List(vec![Value::Double(0.); 3])),
                ("Rotation", Value::List(vec![Value::Float(0.); 2])),
            ],
        );
        level.insert("Entities".into(), Value::List(vec![animal]));
        region.write_chunk(cx, 0, &fastnbt::to_bytes(&root)?)?;
    }
    Ok(())
}

pub(super) async fn herd(peer: &mut Peer, count: usize) -> Result<Vec<PeerMob>> {
    let mut animals = Vec::new();
    for _ in 0..count {
        animals.push(peer.mob().await?);
    }
    animals.sort_by_key(|m| m.pos[0]);
    Ok(animals)
}

async fn breed(kind: u8, name: &str, mode: Mode) -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    ranch(dir, name)?;
    let game = Running::configured(dir, &[], Some(mode)).await?;
    let mut a = Peer::join(game.addr, "Rancher").await?;
    let mut b = Peer::join(game.addr, "Neighbor").await?;
    let first = herd(&mut a, 2).await?;
    assert!(first.iter().all(|m| m.kind == kind && m.meta[&12] == 0));
    assert_eq!(herd(&mut b, 2).await?[0].id, first[0].id);
    a.use_entity(first[0].id).await?;
    a.fence().await?;
    game.stop().await?;
    let saved = records(dir)?;
    assert_eq!(saved.len(), 2);
    assert_eq!(
        saved
            .iter()
            .filter(|t| t["InLove"].as_i64().unwrap() > 0)
            .count(),
        1
    );
    let fed = if matches!(mode, Mode::Creative) { 5 } else { 4 };
    let export = std::env::var_os("KOUSAKA_BREEDING_EXPORT")
        .filter(|_| kind == 91 && matches!(mode, Mode::Survival))
        .map(std::path::PathBuf::from);
    if let Some(path) = &export {
        std::fs::create_dir_all(path)?;
        export_region_fixture(dir, &path.join("fed"))?;
    }
    let game = Running::configured(dir, &[], Some(mode)).await?;
    let mut a = Peer::join(game.addr, "Rancher").await?;
    let mut b = Peer::join(game.addr, "Neighbor").await?;
    assert_eq!(a.initial_inventory[36], Some((296, fed, 0)));
    assert_eq!(b.initial_inventory[36], Some((296, 5, 0)));
    let parents = herd(&mut a, 2).await?;
    herd(&mut b, 2).await?;
    b.use_entity(parents[1].id).await?;
    for peer in [&mut a, &mut b] {
        held(peer, 1, -1, 0).await?;
    }
    let child = a.mob().await?;
    let other = b.mob().await?;
    assert_eq!((child.id, child.kind), (other.id, kind));
    assert!((-24000..-23800).contains(&child.meta[&12]));
    let color = if kind == 91 {
        assert!([11, 14].contains(&child.meta[&16]));
        assert_eq!(child.meta[&16], other.meta[&16]);
        Some(child.meta[&16])
    } else {
        None
    };
    for peer in [&mut a, &mut b] {
        for adult in &parents {
            peer.field_matches(adult.id, 12, |age| age > 5900).await?;
        }
    }
    held(&mut a, 0, 296, 0).await?;
    a.use_entity(child.id).await?;
    for adult in &parents {
        a.use_entity(adult.id).await?;
    }
    a.fence().await?;
    let mut visitor = Peer::join(game.addr, "Visitor").await?;
    let arrived = herd(&mut visitor, 3).await?;
    assert_eq!(arrived.iter().filter(|m| m.meta[&12] < 0).count(), 1);
    assert_eq!(
        arrived.iter().find(|m| m.meta[&12] < 0).unwrap().id,
        child.id
    );
    game.stop().await?;
    let saved = records(dir)?;
    assert_eq!(saved.len(), 3);
    if let Some(path) = &export {
        export_region_fixture(dir, &path.join("family"))?;
    }
    assert!(saved.iter().all(|t| t["InLove"].as_i64() == Some(0)));
    assert_eq!(
        saved
            .iter()
            .filter(|t| t["Age"].as_i64().unwrap() > 0)
            .count(),
        2
    );
    let game = Running::configured(dir, &[], Some(mode)).await?;
    for who in ["Rancher", "Neighbor"] {
        let mut peer = Peer::join(game.addr, who).await?;
        assert_eq!(peer.initial_inventory[36], Some((296, fed, 0)));
        let family = herd(&mut peer, 3).await?;
        let young: Vec<_> = family.iter().filter(|m| m.meta[&12] < 0).collect();
        assert_eq!(young.len(), 1);
        assert_eq!(young[0].kind, kind);
        if let Some(color) = color {
            assert_eq!(young[0].meta[&16], color);
        }
    }
    game.stop().await
}

macro_rules! ranch_trial {
    ($test:ident, $kind:expr, $name:expr, $mode:expr) => {
        #[tokio::test]
        async fn $test() -> Result<()> {
            timeout(Duration::from_secs(22), breed($kind, $name, $mode)).await?
        }
    };
}
ranch_trial!(
    shepherds_feed_rejoin_and_share_one_inherited_fleece_lamb,
    91,
    "Sheep",
    Mode::Survival
);
ranch_trial!(
    creative_shepherds_breed_without_spending_wheat,
    91,
    "Sheep",
    Mode::Creative
);
ranch_trial!(
    pig_farmers_resume_feeding_and_save_their_piglet,
    90,
    "Pig",
    Mode::Survival
);
ranch_trial!(
    dairy_farmers_resume_feeding_and_save_their_calf,
    92,
    "Cow",
    Mode::Survival
);
ranch_trial!(
    poultry_farmers_resume_feeding_and_save_their_chick,
    93,
    "Chicken",
    Mode::Survival
);
ranch_trial!(
    mushroom_farmers_resume_feeding_and_save_their_calf,
    96,
    "MushroomCow",
    Mode::Survival
);

#[tokio::test]
async fn a_hit_cancels_a_fed_sheeps_readiness_for_both_ranchers() -> Result<()> {
    timeout(Duration::from_secs(12), async {
        let dir = tempfile::tempdir()?;
        ranch(dir.path(), "Sheep")?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Rancher").await?;
        let mut b = Peer::join(game.addr, "Neighbor").await?;
        let pair = herd(&mut a, 2).await?;
        herd(&mut b, 2).await?;
        a.use_entity(pair[0].id).await?;
        a.attack(pair[0].id).await?;
        for peer in [&mut a, &mut b] {
            peer.status(pair[0].id, 2).await?;
        }
        game.stop().await?;
        let saved = records(dir.path())?;
        assert_eq!(saved.len(), 2);
        assert!(saved.iter().all(|t| t["InLove"].as_i64() == Some(0)));
        assert!(saved.iter().any(|t| t["Health"].as_i64() == Some(7)));
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Rancher").await?;
        assert_eq!(a.initial_inventory[36], Some((296, 4, 0)));
        assert!(herd(&mut a, 2).await?.iter().all(|m| m.meta[&12] == 0));
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn shepherds_must_feed_an_expired_partner_again_before_a_lamb_can_be_born() -> Result<()> {
    timeout(Duration::from_secs(50), async {
        let dir = tempfile::tempdir()?;
        ranch(dir.path(), "Sheep")?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Rancher").await?;
        let mut b = Peer::join(game.addr, "Neighbor").await?;
        let pair = herd(&mut a, 2).await?;
        herd(&mut b, 2).await?;
        for _ in 0..2 {
            a.use_entity(pair[0].id).await?;
        }
        a.fence().await?;
        for _ in 0..31 {
            tokio::time::sleep(Duration::from_secs(1)).await;
            a.fence().await?;
            b.fence().await?;
        }
        b.use_entity(pair[1].id).await?;
        for peer in [&mut a, &mut b] {
            held(peer, 1, -1, 0).await?;
        }
        tokio::time::sleep(Duration::from_secs(4)).await;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
        }
        game.stop().await?;
        let saved = records(dir.path())?;
        assert_eq!(
            saved.len(),
            2,
            "an expired partner must not produce a child"
        );
        assert!(saved.iter().all(|t| t["Age"].as_i64() == Some(0)));
        assert_eq!(
            saved
                .iter()
                .filter(|t| t["InLove"].as_i64().unwrap() > 0)
                .count(),
            1
        );
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Rancher").await?;
        let mut b = Peer::join(game.addr, "Neighbor").await?;
        assert_eq!(a.initial_inventory[36], Some((296, 3, 0)));
        assert_eq!(b.initial_inventory[36], Some((296, 4, 0)));
        let pair = herd(&mut a, 2).await?;
        herd(&mut b, 2).await?;
        let first = pair.iter().find(|m| m.meta[&16] == 11).unwrap();
        let [x, y, z] = first.pos.map(|v| f64::from(v) / 32.);
        a.step([x, y, z - 1.5], true).await?;
        held(&mut a, 0, 296, 0).await?;
        a.use_entity(first.id).await?;
        held(&mut a, 1, -1, 0).await?;
        let child = a.mob().await?;
        assert!(child.meta[&12] < 0);
        assert_eq!(b.mob().await?.id, child.id);
        game.stop().await
    })
    .await?
}

#[tokio::test]
#[ignore = "requires a locally exported original-server family in KOUSAKA_ORIGINAL_FAMILY"]
async fn ranchers_reopen_an_original_server_family_and_cannot_breed_it_twice() -> Result<()> {
    timeout(Duration::from_secs(12), async {
        let source = std::env::var_os("KOUSAKA_ORIGINAL_FAMILY").expect("original family fixture");
        let temp = tempfile::tempdir()?;
        let dir = temp.path().join("world");
        export_region_fixture(Path::new(&source), &dir)?;
        // Fresh original-server exports can spawn far from the seam fixture.
        let sheep = pets::native_pets(&dir, "Sheep")?;
        assert_eq!(sheep.len(), 3);
        let lamb = sheep
            .iter()
            .find(|t| t["Age"].as_i64().unwrap() < 0)
            .unwrap();
        let Value::List(pos) = &lamb["Pos"] else {
            unreachable!()
        };
        let [x, y, z] = std::array::from_fn(|i| pos[i].as_f64().unwrap());
        {
            let w = World::open(&dir)?;
            for name in ["rancher", "neighbor"] {
                supplies(&w, name, [x, y, z - 1.5], &[(296, 5, 0)])?;
            }
        }
        let game = Running::configured(&dir, &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Rancher").await?;
        let mut b = Peer::join(game.addr, "Neighbor").await?;
        let family = herd(&mut a, 3).await?;
        let other = herd(&mut b, 3).await?;
        assert_eq!(
            family.iter().map(|m| m.id).collect::<Vec<_>>(),
            other.iter().map(|m| m.id).collect::<Vec<_>>()
        );
        assert!(family.iter().all(|m| m.kind == 91));
        assert_eq!(family.iter().filter(|m| m.meta[&12] > 0).count(), 2);
        let child = family.iter().find(|m| m.meta[&12] < 0).unwrap();
        assert!([11, 14].contains(&child.meta[&16]));
        for animal in family {
            a.use_entity(animal.id).await?;
        }
        a.fence().await?;
        game.stop().await?;
        assert_eq!(pets::native_pets(&dir, "Sheep")?.len(), 3);
        let game = Running::configured(&dir, &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Rancher").await?;
        assert_eq!(a.initial_inventory[36], Some((296, 5, 0)));
        assert_eq!(
            herd(&mut a, 3)
                .await?
                .iter()
                .filter(|m| m.meta[&12] < 0)
                .count(),
            1
        );
        game.stop().await
    })
    .await?
}
