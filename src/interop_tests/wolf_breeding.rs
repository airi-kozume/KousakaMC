//! Two keepers feed and command parents, observe offspring and reopen the family.
use super::*;
use crate::{config::Mode, world::World};
use breeding::{herd, records};
use environment::{held, p, supplies};
use fastnbt::Value;

#[tokio::test]
#[ignore = "requires an original wolf family in KOUSAKA_ORIGINAL_WOLF_FAMILY"]
async fn keepers_reopen_an_original_wolf_family_and_command_the_pup() -> Result<()> {
    reopen_family("KOUSAKA_ORIGINAL_WOLF_FAMILY", "Wolf").await
}

#[tokio::test]
#[ignore = "requires an original cat family in KOUSAKA_ORIGINAL_CAT_FAMILY"]
async fn keepers_reopen_an_original_cat_family_and_command_the_kitten() -> Result<()> {
    reopen_family("KOUSAKA_ORIGINAL_CAT_FAMILY", "Ozelot").await
}

async fn reopen_family(variable: &str, species: &str) -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let source = std::env::var_os(variable).expect("original family fixture");
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path().join("world");
        export_region_fixture(Path::new(&source), &dir)?;
        let family = pets::native_pets(&dir, species)?;
        assert_eq!(family.len(), 3);
        let young = family
            .iter()
            .find(|t| t["Age"].as_i64().unwrap() < 0)
            .unwrap();
        let expected = if species == "Wolf" {
            8
        } else {
            assert_eq!(young["Health"].as_i64(), Some(10));
            young["CatType"].as_i64().unwrap() as i32
        };
        let Value::List(pos) = &young["Pos"] else {
            unreachable!()
        };
        let [x, y, z] = std::array::from_fn(|i| pos[i].as_f64().unwrap());
        assert_eq!(young["Owner"], Value::String("QA".into()));
        {
            let world = World::open(&dir)?;
            supplies(&world, "qa", [x - 1.5, y, z], &[])?;
            supplies(&world, "watcher", [x, y, z + 1.5], &[])?;
        }
        let game = Running::configured(&dir, &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "QA").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        let family = herd(&mut a, 3).await?;
        herd(&mut b, 3).await?;
        let young = family.iter().find(|m| m.meta[&12] < 0).unwrap();
        assert_eq!(young.meta[&18], expected);
        b.use_entity(young.id).await?;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            peer.field(young.id, 16, 4).await?;
        }
        a.use_entity(young.id).await?;
        for peer in [&mut a, &mut b] {
            peer.field(young.id, 16, 5).await?;
        }
        game.stop().await?;
        let family = pets::native_pets(&dir, species)?;
        assert_eq!(family.len(), 3);
        let young = family
            .iter()
            .find(|t| t["Age"].as_i64().unwrap() < 0)
            .unwrap();
        assert_eq!(young["Owner"], Value::String("QA".into()));
        assert_eq!(young["Sitting"].as_i64(), Some(1));
        let game = Running::configured(&dir, &[], Some(Mode::Survival)).await?;
        for name in ["QA", "Watcher"] {
            let mut peer = Peer::join(game.addr, name).await?;
            let family = herd(&mut peer, 3).await?;
            let young = family.iter().find(|m| m.meta[&12] < 0).unwrap();
            assert_eq!(young.meta[&16], 5);
            assert_eq!(young.meta[&18], expected);
            assert_eq!(peer.text_fields[&(young.id, 17)], "QA");
        }
        game.stop().await
    })
    .await?
}

fn kennel(dir: &Path, separate_owners: bool, cats: bool) -> Result<()> {
    let entities: Vec<_> = [
        (14.5, "Keeper"),
        (
            17.5,
            if separate_owners {
                "Neighbor"
            } else {
                "Keeper"
            },
        ),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (x, owner))| {
        encounters::native_mob(
            if cats { "Ozelot" } else { "Wolf" },
            [x, 4., 8.5],
            &[
                ("Owner", Value::String(owner.into())),
                ("Sitting", Value::Byte(1)),
                ("Health", Value::Short(if cats { 10 } else { 20 })),
                ("CatType", Value::Int(1 + index as i32 * 2)),
                ("Age", Value::Int(0)),
                ("InLove", Value::Int(0)),
                ("OnGround", Value::Byte(1)),
                ("Motion", Value::List(vec![Value::Double(0.); 3])),
                ("Rotation", Value::List(vec![Value::Float(0.); 2])),
            ],
        )
    })
    .collect();
    let mut world = World::open(dir)?;
    world.fixture_blocks(
        &(9..=23)
            .flat_map(|x| (3..=14).map(move |z| (p(x, 3, z), 1, 0)))
            .collect::<Vec<_>>(),
    )?;
    for (name, x) in [("keeper", 14.5), ("neighbor", 17.5), ("visitor", 16.)] {
        supplies(
            &world,
            name,
            [x, 4., 6.5],
            &[(if cats { 349 } else { 320 }, 5, 0)],
        )?;
    }
    drop(world);
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(dir.join("region/r.0.0.mca"))?;
    let mut region = fastanvil::Region::from_stream(file)?;
    for (cx, entity) in entities.into_iter().enumerate() {
        let mut root: Value = fastnbt::from_bytes(&region.read_chunk(cx, 0)?.unwrap())?;
        let Value::Compound(root_tag) = &mut root else {
            unreachable!()
        };
        let Some(Value::Compound(level)) = root_tag.get_mut("Level") else {
            unreachable!()
        };
        level.insert("Entities".into(), Value::List(vec![entity]));
        region.write_chunk(cx, 0, &fastnbt::to_bytes(&root)?)?;
    }
    Ok(())
}

async fn family(mode: Mode, separate_owners: bool) -> Result<()> {
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    kennel(dir, separate_owners, false)?;
    let game = Running::configured(dir, &[], Some(mode)).await?;
    let mut a = Peer::join(game.addr, "Keeper").await?;
    let mut b = Peer::join(game.addr, "Neighbor").await?;
    let parents = herd(&mut a, 2).await?;
    herd(&mut b, 2).await?;
    a.use_entity(parents[0].id).await?;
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
    let expected = if matches!(mode, Mode::Creative) { 5 } else { 4 };

    let game = Running::configured(dir, &[], Some(mode)).await?;
    let mut a = Peer::join(game.addr, "Keeper").await?;
    let mut b = Peer::join(game.addr, "Neighbor").await?;
    assert_eq!(a.initial_inventory[36], Some((320, expected, 0)));
    let parents = herd(&mut a, 2).await?;
    herd(&mut b, 2).await?;
    b.use_entity(parents[1].id).await?;
    b.fence().await?;
    // Both fed but sitting: a full courtship interval must not produce a pup.
    tokio::time::sleep(Duration::from_millis(3300)).await;
    game.stop().await?;
    let saved = records(dir)?;
    assert_eq!(saved.len(), 2);
    assert!(
        saved
            .iter()
            .all(|t| t["Age"].as_i64() == Some(0) && t["InLove"].as_i64().unwrap() > 0)
    );
    let export = std::env::var_os("KOUSAKA_WOLF_FAMILY_EXPORT")
        .filter(|_| !separate_owners && matches!(mode, Mode::Survival))
        .map(std::path::PathBuf::from);
    if let Some(path) = &export {
        std::fs::create_dir_all(path)?;
        export_region_fixture(dir, &path.join("fed"))?;
    }

    let game = Running::configured(dir, &[], Some(mode)).await?;
    let mut a = Peer::join(game.addr, "Keeper").await?;
    let mut b = Peer::join(game.addr, "Neighbor").await?;
    assert_eq!(b.initial_inventory[36], Some((320, expected, 0)));
    let parents = herd(&mut a, 2).await?;
    herd(&mut b, 2).await?;
    held(&mut a, 1, -1, 0).await?;
    held(&mut b, 1, -1, 0).await?;
    a.use_entity(parents[0].id).await?;
    for peer in [&mut a, &mut b] {
        peer.field(parents[0].id, 16, 4).await?;
    }
    tokio::time::sleep(Duration::from_millis(3300)).await;
    game.stop().await?;
    let saved = records(dir)?;
    assert_eq!(saved.len(), 2);
    assert!(saved.iter().all(|t| t["Age"].as_i64() == Some(0)));

    let game = Running::configured(dir, &[], Some(mode)).await?;
    let mut a = Peer::join(game.addr, "Keeper").await?;
    let mut b = Peer::join(game.addr, "Neighbor").await?;
    let parents = herd(&mut a, 2).await?;
    herd(&mut b, 2).await?;
    held(&mut a, 1, -1, 0).await?;
    held(&mut b, 1, -1, 0).await?;
    if separate_owners {
        b.use_entity(parents[1].id).await?;
    } else {
        a.use_entity(parents[1].id).await?;
    }
    let pup = a.mob().await?;
    let observed = b.mob().await?;
    assert_eq!((pup.id, pup.kind), (observed.id, 95));
    assert_eq!((pup.meta[&16], pup.meta[&18]), (4, 8));
    assert_eq!((observed.meta[&16], observed.meta[&18]), (4, 8));
    assert!((-24000..-23700).contains(&pup.meta[&12]));
    assert!((-24000..-23700).contains(&observed.meta[&12]));
    let owner = a.text_fields[&(pup.id, 17)].clone();
    assert!(owner == "Keeper" || separate_owners && owner == "Neighbor");
    assert_eq!(b.text_fields[&(pup.id, 17)], owner);
    for peer in [&mut a, &mut b] {
        for parent in &parents {
            peer.field_matches(parent.id, 12, |age| age > 5800).await?;
        }
    }
    let mut visitor = Peer::join(game.addr, "Visitor").await?;
    let arrived = herd(&mut visitor, 3).await?;
    assert_eq!(arrived.iter().find(|m| m.meta[&12] < 0).unwrap().id, pup.id);
    assert_eq!(visitor.text_fields[&(pup.id, 17)], owner);
    // Full-health parents on cooldown must reject meat without spending it.
    held(&mut a, 0, 320, 0).await?;
    for parent in &parents {
        a.use_entity(parent.id).await?;
    }
    a.fence().await?;
    game.stop().await?;
    let saved = records(dir)?;
    assert_eq!(saved.len(), 3);
    assert!(saved.iter().all(|t| t["InLove"].as_i64() == Some(0)));
    let young = saved
        .iter()
        .find(|t| t["Age"].as_i64().unwrap() < 0)
        .unwrap();
    assert_eq!(young["Owner"], Value::String(owner.clone()));
    assert_eq!(young["Health"].as_i64(), Some(8));
    if let Some(path) = &export {
        export_region_fixture(dir, &path.join("family"))?;
    }
    let game = Running::configured(dir, &[], Some(mode)).await?;
    for name in ["Keeper", "Neighbor"] {
        let mut peer = Peer::join(game.addr, name).await?;
        assert_eq!(peer.initial_inventory[36], Some((320, expected, 0)));
        let family = herd(&mut peer, 3).await?;
        let pup = family.iter().find(|m| m.meta[&12] < 0).unwrap();
        assert_eq!(pup.meta[&18], 8);
        assert_eq!(peer.text_fields[&(pup.id, 17)], owner);
    }
    game.stop().await
}

#[tokio::test]
async fn wolf_keepers_feed_stand_and_reopen_their_pup() -> Result<()> {
    timeout(Duration::from_secs(30), family(Mode::Survival, false)).await?
}

#[tokio::test]
async fn different_wolf_owners_share_a_pup_and_keep_its_inherited_owner() -> Result<()> {
    timeout(Duration::from_secs(30), family(Mode::Survival, true)).await?
}

#[tokio::test]
async fn creative_wolf_keepers_keep_the_meat_and_save_the_family() -> Result<()> {
    timeout(Duration::from_secs(30), family(Mode::Creative, false)).await?
}

async fn kitten(standing: &[usize], mode: Mode, mixed: bool) -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    kennel(dir, mixed, true)?;
    let game = Running::configured(dir, &[], Some(mode)).await?;
    let mut a = Peer::join(game.addr, "Keeper").await?;
    let mut b = Peer::join(game.addr, "Neighbor").await?;
    let parents = herd(&mut a, 2).await?;
    herd(&mut b, 2).await?;
    for parent in &parents {
        a.use_entity(parent.id).await?;
    }
    a.fence().await?;
    tokio::time::sleep(Duration::from_millis(3350)).await;
    game.stop().await?;
    let pair = records(dir)?;
    assert_eq!(pair.len(), 2);
    assert!(
        pair.iter()
            .all(|t| t["InLove"].as_i64().unwrap() > 0 && t["Sitting"].as_i64() == Some(1))
    );
    let game = Running::configured(dir, &[], Some(mode)).await?;
    let mut a = Peer::join(game.addr, "Keeper").await?;
    let mut b = Peer::join(game.addr, "Neighbor").await?;
    let fish = if matches!(mode, Mode::Creative) { 5 } else { 3 };
    assert_eq!(a.initial_inventory[36], Some((349, fish, 0)));
    let parents = herd(&mut a, 2).await?;
    herd(&mut b, 2).await?;
    held(&mut a, 1, -1, 0).await?;
    held(&mut b, 1, -1, 0).await?;
    for &i in standing {
        let owner = if mixed && i == 1 { &mut b } else { &mut a };
        owner.use_entity(parents[i].id).await?;
        for peer in [&mut a, &mut b] {
            peer.field(parents[i].id, 16, 4).await?;
        }
    }
    let baby = a.mob().await?;
    let other = b.mob().await?;
    assert_eq!(baby.id, other.id);
    let coat = baby.meta[&18];
    let owner = if mixed && coat == 3 {
        "Neighbor"
    } else {
        "Keeper"
    };
    assert!(standing.iter().any(|i| parents[*i].meta[&18] == coat));
    for m in [&baby, &other] {
        assert_eq!((m.kind, m.meta[&16], m.meta[&18]), (98, 4, coat));
        assert!((-24000..-23700).contains(&m.meta[&12]));
    }
    for peer in [&mut a, &mut b] {
        assert_eq!(peer.text_fields[&(baby.id, 17)], owner);
        for (i, parent) in parents.iter().enumerate() {
            peer.field_matches(parent.id, 12, |age| age > 5800).await?;
            peer.field(parent.id, 16, if standing.contains(&i) { 4 } else { 5 })
                .await?;
        }
    }
    let mut visitor = Peer::join(game.addr, "Visitor").await?;
    let family = herd(&mut visitor, 3).await?;
    assert_eq!(family.iter().find(|m| m.meta[&12] < 0).unwrap().id, baby.id);
    assert_eq!(visitor.text_fields[&(baby.id, 17)], owner);
    game.stop().await?;
    let family = records(dir)?;
    assert_eq!(family.len(), 3);
    assert!(family.iter().all(|t| t["InLove"].as_i64() == Some(0)));
    let young = family
        .iter()
        .find(|t| t["Age"].as_i64().unwrap() < 0)
        .unwrap();
    assert_eq!(young["CatType"].as_i64(), Some(coat.into()));
    assert_eq!(young["Health"].as_i64(), Some(10));
    assert_eq!(young["Owner"], Value::String(owner.into()));
    if !mixed
        && matches!(mode, Mode::Survival)
        && let Some(path) = std::env::var_os("KOUSAKA_CAT_FAMILY_EXPORT")
    {
        export_region_fixture(dir, Path::new(&path))?;
    }
    let game = Running::configured(dir, &[], Some(mode)).await?;
    for name in ["Keeper", "Neighbor"] {
        let mut peer = Peer::join(game.addr, name).await?;
        let family = herd(&mut peer, 3).await?;
        let young = family.iter().find(|m| m.meta[&12] < 0).unwrap();
        assert_eq!(young.meta[&18], coat);
        assert_eq!(peer.text_fields[&(young.id, 17)], owner);
    }
    game.stop().await
}

#[tokio::test]
async fn standing_cat_can_approach_a_sitting_cat_and_pass_on_its_coat() -> Result<()> {
    timeout(Duration::from_secs(22), kitten(&[1], Mode::Survival, false)).await?
}

#[tokio::test]
async fn two_standing_cats_have_one_kitten_in_creative() -> Result<()> {
    timeout(
        Duration::from_secs(22),
        kitten(&[0, 1], Mode::Creative, false),
    )
    .await?
}

#[tokio::test]
async fn kitten_inherits_the_standing_neighbors_coat_and_owner_even_when_keeper_feeds_both()
-> Result<()> {
    timeout(Duration::from_secs(22), kitten(&[1], Mode::Survival, true)).await?
}
