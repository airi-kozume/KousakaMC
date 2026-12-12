//! Two keepers feed and command parents, observe a pup and reopen the family.
use super::*;
use crate::{config::Mode, world::World};
use breeding::{herd, records};
use environment::{held, p, supplies};
use fastnbt::Value;

#[tokio::test]
#[ignore = "requires an original wolf family in KOUSAKA_ORIGINAL_WOLF_FAMILY"]
async fn keepers_reopen_an_original_wolf_family_and_command_the_pup() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let source =
            std::env::var_os("KOUSAKA_ORIGINAL_WOLF_FAMILY").expect("original wolf family");
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path().join("world");
        export_region_fixture(Path::new(&source), &dir)?;
        let wolves = pets::wolves(&dir)?;
        assert_eq!(wolves.len(), 3);
        let pup = wolves
            .iter()
            .find(|t| t["Age"].as_i64().unwrap() < 0)
            .unwrap();
        let Value::List(pos) = &pup["Pos"] else {
            unreachable!()
        };
        let [x, y, z] = std::array::from_fn(|i| pos[i].as_f64().unwrap());
        assert_eq!(pup["Owner"], Value::String("QA".into()));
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
        let pup = family.iter().find(|m| m.meta[&12] < 0).unwrap();
        assert_eq!(pup.meta[&18], 8);
        b.use_entity(pup.id).await?;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            peer.field(pup.id, 16, 4).await?;
        }
        a.use_entity(pup.id).await?;
        for peer in [&mut a, &mut b] {
            peer.field(pup.id, 16, 5).await?;
        }
        game.stop().await?;
        let wolves = pets::wolves(&dir)?;
        assert_eq!(wolves.len(), 3);
        let pup = wolves
            .iter()
            .find(|t| t["Age"].as_i64().unwrap() < 0)
            .unwrap();
        assert_eq!(pup["Owner"], Value::String("QA".into()));
        assert_eq!(pup["Sitting"].as_i64(), Some(1));
        let game = Running::configured(&dir, &[], Some(Mode::Survival)).await?;
        for name in ["QA", "Watcher"] {
            let mut peer = Peer::join(game.addr, name).await?;
            let family = herd(&mut peer, 3).await?;
            let pup = family.iter().find(|m| m.meta[&12] < 0).unwrap();
            assert_eq!(pup.meta[&16], 5);
            assert_eq!(pup.meta[&18], 8);
            assert_eq!(peer.text_fields[&(pup.id, 17)], "QA");
        }
        game.stop().await
    })
    .await?
}

fn kennel(dir: &Path, separate_owners: bool) -> Result<()> {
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
    .map(|(x, owner)| {
        encounters::native_mob(
            "Wolf",
            [x, 4., 8.5],
            &[
                ("Owner", Value::String(owner.into())),
                ("Sitting", Value::Byte(1)),
                ("Health", Value::Short(20)),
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
        supplies(&world, name, [x, 4., 6.5], &[(320, 5, 0)])?;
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
    kennel(dir, separate_owners)?;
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
