//! Independent keepers tame, sit, hurt and heal a wolf over the actual protocol.
use super::*;
use crate::{config::Mode, world::World};
use anyhow::Context;
use environment::{held, p, supplies};
use fastnbt::Value;
use std::collections::HashMap;

fn fixture(dir: &Path, owner: &str, health: i16, angry: bool, item: i16) -> Result<()> {
    encounters::seed_entities(
        dir,
        vec![encounters::native_mob(
            "Wolf",
            [15.5, 4., 8.5],
            &[
                ("Owner", Value::String(owner.into())),
                ("Health", Value::Short(health)),
                ("Sitting", Value::Byte(i8::from(!owner.is_empty()))),
                ("Angry", Value::Byte(i8::from(angry))),
                ("Age", Value::Int(0)),
                ("InLove", Value::Int(0)),
                ("OnGround", Value::Byte(1)),
                ("Motion", Value::List(vec![Value::Double(0.); 3])),
                ("Rotation", Value::List(vec![Value::Float(0.); 2])),
            ],
        )],
    )?;
    let mut w = World::open(dir)?;
    w.fixture_blocks(
        &(9..=22)
            .flat_map(|x| (4..=14).map(move |z| (p(x, 3, z), 1, 0)))
            .collect::<Vec<_>>(),
    )?;
    supplies(
        &w,
        "keeper",
        [12.5, 4., 8.5],
        &[(item, 4, 0), (267, 1, 0), (319, 3, 0)],
    )?;
    supplies(&w, "neighbor", [15.5, 4., 11.5], &[(item, 4, 0)])?;
    supplies(&w, "visitor", [17.5, 4., 6.5], &[])?;
    Ok(())
}

fn native(dir: &Path) -> Result<HashMap<String, Value>> {
    let mut wolves = native_pets(dir, "Wolf")?;
    assert_eq!(wolves.len(), 1);
    Ok(wolves.pop().unwrap())
}

pub(super) fn native_pets(dir: &Path, species: &str) -> Result<Vec<HashMap<String, Value>>> {
    let mut pets = Vec::new();
    for file in std::fs::read_dir(dir.join("region"))? {
        let path = file?.path();
        if path.extension().is_none_or(|ext| ext != "mca") {
            continue;
        }
        let mut region = fastanvil::Region::from_stream(std::fs::File::open(path)?)?;
        for (cx, cz) in (0..32).flat_map(|x| (0..32).map(move |z| (x, z))) {
            let Some(bytes) = region.read_chunk(cx, cz)? else {
                continue;
            };
            let Value::Compound(root) = fastnbt::from_bytes::<Value>(&bytes)? else {
                unreachable!()
            };
            let Value::Compound(level) = &root["Level"] else {
                unreachable!()
            };
            if let Some(Value::List(entities)) = level.get("Entities") {
                for entity in entities {
                    if let Value::Compound(t) = entity
                        && t.get("id") == Some(&Value::String(species.into()))
                    {
                        pets.push(t.clone());
                    }
                }
            }
        }
    }
    Ok(pets)
}

#[tokio::test]
#[ignore = "requires an original tamed-wolf save in KOUSAKA_ORIGINAL_WOLF"]
async fn players_reopen_an_original_owned_wolf_and_preserve_its_owner() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let source = std::env::var_os("KOUSAKA_ORIGINAL_WOLF").expect("original wolf fixture");
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path().join("world");
        export_region_fixture(Path::new(&source), &dir)?;
        let wolf = native(&dir)?;
        assert_eq!(wolf["Owner"], Value::String("QA".into()));
        let Value::List(pos) = &wolf["Pos"] else {
            unreachable!()
        };
        let [x, y, z] = std::array::from_fn(|i| pos[i].as_f64().unwrap());
        {
            let w = World::open(&dir)?;
            supplies(&w, "qa", [x - 1.5, y, z], &[])?;
            supplies(&w, "watcher", [x, y, z + 1.5], &[])?;
        }
        let game = Running::configured(&dir, &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "QA").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        let wolf = a.mob().await?.id;
        assert_eq!(b.mob().await?.id, wolf);
        b.use_entity(wolf).await?;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            seen(peer, wolf, 5, 20, "QA").await?;
        }
        for flags in [4, 5] {
            a.use_entity(wolf).await?;
            inventory(&mut a).await?;
            for peer in [&mut a, &mut b] {
                seen(peer, wolf, flags, 20, "QA").await?;
            }
        }
        game.stop().await?;
        let saved = native(&dir)?;
        assert_eq!(saved["Owner"], Value::String("QA".into()));
        assert_eq!(saved["Sitting"].as_i64(), Some(1));
        let game = Running::configured(&dir, &[], Some(Mode::Survival)).await?;
        for name in ["QA", "Watcher"] {
            let mut peer = Peer::join(game.addr, name).await?;
            let wolf = peer.mob().await?.id;
            seen(&mut peer, wolf, 5, 20, "QA").await?;
        }
        game.stop().await
    })
    .await?
}

fn roll(game: &Running, success: bool) {
    let seed = (0..100)
        .find(|n| (crate::world::random::Draw(*n).next(3) == 0) == success)
        .unwrap();
    game.state.upgrade().unwrap().seed_pets(seed);
}

async fn inventory(peer: &mut Peer) -> Result<Vec<Stack>> {
    peer.packet(0x68).await?;
    peer.contents(0).await
}

async fn seen(peer: &mut Peer, wolf: i32, flags: i32, hp: i32, owner: &str) -> Result<()> {
    peer.field(wolf, 16, flags).await?;
    peer.field(wolf, 18, hp).await?;
    peer.field(wolf, 17, owner.len() as i32).await?;
    assert_eq!(peer.text_fields[&(wolf, 17)], owner);
    Ok(())
}

async fn tame(mode: Mode) -> Result<()> {
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    fixture(dir, "", 8, false, 352)?;
    let game = Running::configured(dir, &[], Some(mode)).await?;
    let mut a = Peer::join(game.addr, "Keeper").await?;
    let mut b = Peer::join(game.addr, "Neighbor").await?;
    let wolf = a.mob().await?.id;
    assert_eq!(b.mob().await?.id, wolf);
    for (success, status, cost) in [(false, 6, 1), (true, 7, 2)] {
        roll(&game, success);
        a.use_entity(wolf).await?;
        assert_eq!(
            inventory(&mut a).await?[36],
            Some((
                352,
                if matches!(mode, Mode::Creative) {
                    4
                } else {
                    4 - cost
                },
                0
            ))
        );
        for peer in [&mut a, &mut b] {
            peer.status(wolf, status).await?;
        }
    }
    for peer in [&mut a, &mut b] {
        seen(peer, wolf, 5, 20, "Keeper").await?;
    }
    b.use_entity(wolf).await?;
    for peer in [&mut a, &mut b] {
        peer.fence().await?;
        seen(peer, wolf, 5, 20, "Keeper").await?;
        assert!(
            !peer
                .statuses
                .iter()
                .any(|(id, s)| *id == wolf && matches!(s, 6 | 7))
        );
    }
    held(&mut a, 3, -1, 0).await?;
    for flags in [4, 5] {
        a.use_entity(wolf).await?;
        inventory(&mut a).await?;
        for peer in [&mut a, &mut b] {
            seen(peer, wolf, flags, 20, "Keeper").await?;
        }
    }
    let mut c = Peer::join(game.addr, "Visitor").await?;
    assert_eq!(c.mob().await?.id, wolf);
    seen(&mut c, wolf, 5, 20, "Keeper").await?;
    game.stop().await?;
    let saved = native(dir)?;
    assert_eq!(saved["Owner"], Value::String("Keeper".into()));
    assert_eq!(saved["Sitting"].as_i64(), Some(1));
    if matches!(mode, Mode::Survival)
        && let Some(dest) = std::env::var_os("KOUSAKA_PETS_EXPORT")
    {
        export_region_fixture(dir, Path::new(&dest))?;
    }
    let game = Running::configured(dir, &[], Some(mode)).await?;
    let mut a = Peer::join(game.addr, "Keeper").await?;
    let mut b = Peer::join(game.addr, "Neighbor").await?;
    assert_eq!(
        a.initial_inventory[36],
        Some((352, if matches!(mode, Mode::Creative) { 4 } else { 2 }, 0))
    );
    assert_eq!(b.initial_inventory[36], Some((352, 4, 0)));
    let wolf = a.mob().await?.id;
    assert_eq!(b.mob().await?.id, wolf);
    for peer in [&mut a, &mut b] {
        seen(peer, wolf, 5, 20, "Keeper").await?;
    }
    held(&mut a, 1, 267, 0).await?;
    a.attack(wolf).await?;
    for peer in [&mut a, &mut b] {
        peer.status(wolf, 2).await?;
        seen(peer, wolf, 4, 14, "Keeper").await?;
    }
    held(&mut a, 2, 319, 0).await?;
    for (remaining, hp) in [(2, 17), (1, 20), (0, 20)] {
        a.fence().await?;
        let pos = a.movement[&wolf].map(|n| f64::from(n) / 32.);
        a.travel([pos[0] - 1.5, 4., pos[2]], false).await?;
        a.use_entity(wolf).await?;
        let items = inventory(&mut a).await?;
        let count = if matches!(mode, Mode::Creative) {
            3
        } else {
            remaining
        };
        assert_eq!(items[38], (count > 0).then_some((319, count, 0)));
        for peer in [&mut a, &mut b] {
            seen(peer, wolf, 4, hp, "Keeper").await?;
        }
    }
    game.stop().await?;
    let saved = native(dir)?;
    assert_eq!(saved["Health"].as_i64(), Some(20));
    assert_eq!(saved["Sitting"].as_i64(), Some(0));
    assert!(saved["InLove"].as_i64().unwrap() > 0);
    Ok(())
}

#[tokio::test]
async fn survival_keepers_tame_sit_restart_and_heal_the_owned_wolf() -> Result<()> {
    timeout(Duration::from_secs(30), tame(Mode::Survival)).await?
}
#[tokio::test]
async fn creative_keepers_keep_bones_and_meat_when_tending_the_owned_wolf() -> Result<()> {
    timeout(Duration::from_secs(30), tame(Mode::Creative)).await?
}

#[tokio::test]
async fn two_keepers_race_to_tame_one_wolf_and_keep_one_owner_after_restart() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let tmp = tempfile::tempdir()?;
        fixture(tmp.path(), "", 8, false, 352)?;
        let game = Running::configured(tmp.path(), &[], Some(Mode::Survival)).await?;
        roll(&game, true);
        let mut a = Peer::join(game.addr, "Keeper").await?;
        let mut b = Peer::join(game.addr, "Neighbor").await?;
        let wolf = a.mob().await?.id;
        b.mob().await?;
        let (one, two) = tokio::join!(a.use_entity(wolf), b.use_entity(wolf));
        one?;
        two?;
        for peer in [&mut a, &mut b] {
            peer.status(wolf, 7).await?;
            peer.fence().await?;
            peer.field_matches(wolf, 17, |length| length > 0).await?;
        }
        let owner = a.text_fields[&(wolf, 17)].clone();
        assert!(owner == "Keeper" || owner == "Neighbor");
        for peer in [&mut a, &mut b] {
            seen(peer, wolf, 5, 20, &owner).await?;
            assert!(
                !peer
                    .statuses
                    .iter()
                    .any(|(id, s)| *id == wolf && matches!(s, 6 | 7))
            );
        }
        game.stop().await?;
        assert_eq!(native(tmp.path())?["Owner"], Value::String(owner.clone()));
        let game = Running::configured(tmp.path(), &[], Some(Mode::Survival)).await?;
        for name in ["Keeper", "Neighbor"] {
            let mut peer = Peer::join(game.addr, name).await?;
            let wolf = peer.mob().await?.id;
            seen(&mut peer, wolf, 5, 20, &owner).await?;
            assert_eq!(
                peer.initial_inventory[36],
                Some((352, if name == owner { 3 } else { 4 }, 0))
            );
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn an_angry_wolf_rejects_bones_without_items_or_taming_statuses() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let tmp = tempfile::tempdir()?;
        fixture(tmp.path(), "", 8, true, 352)?;
        let game = Running::configured(tmp.path(), &[], Some(Mode::Survival)).await?;
        roll(&game, true);
        let mut a = Peer::join(game.addr, "Keeper").await?;
        let mut b = Peer::join(game.addr, "Neighbor").await?;
        let wolf = a.mob().await?.id;
        b.mob().await?;
        for _ in 0..3 {
            a.use_entity(wolf).await?;
        }
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            seen(peer, wolf, 2, 8, "").await?;
            assert!(
                !peer
                    .statuses
                    .iter()
                    .any(|(id, s)| *id == wolf && matches!(s, 6 | 7))
            );
        }
        game.stop().await?;
        let game = Running::configured(tmp.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Keeper").await?;
        assert_eq!(a.initial_inventory[36], Some((352, 4, 0)));
        let wolf = a.mob().await?.id;
        seen(&mut a, wolf, 2, 8, "").await?;
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn keepers_test_the_seven_meats_and_three_non_meat_controls_then_restart() -> Result<()> {
    timeout(Duration::from_secs(40), async {
        for (item, gain) in [
            (319, 3),
            (320, 8),
            (363, 3),
            (364, 8),
            (365, 2),
            (366, 6),
            (367, 4),
            (297, 0),
            (349, 0),
            (350, 0),
        ] {
            let tmp = tempfile::tempdir()?;
            fixture(tmp.path(), "Keeper", 8, false, item)?;
            let game = Running::configured(tmp.path(), &[], Some(Mode::Survival)).await?;
            let mut a = Peer::join(game.addr, "Keeper").await?;
            let mut b = Peer::join(game.addr, "Neighbor").await?;
            let wolf = a.mob().await?.id;
            b.mob().await?;
            a.use_entity(wolf).await?;
            assert_eq!(
                inventory(&mut a).await?[36],
                Some((item, if gain > 0 { 3 } else { 4 }, 0))
            );
            for peer in [&mut a, &mut b] {
                seen(peer, wolf, if gain > 0 { 5 } else { 4 }, 8 + gain, "Keeper").await?;
            }
            game.stop().await?;
            assert_eq!(
                native(tmp.path())?["Health"].as_i64(),
                Some(i64::from(8 + gain))
            );
            let game = Running::configured(tmp.path(), &[], Some(Mode::Survival)).await?;
            let mut a = Peer::join(game.addr, "Keeper").await?;
            let mut b = Peer::join(game.addr, "Visitor").await?;
            let wolf = a.mob().await?.id;
            b.mob().await?;
            for peer in [&mut a, &mut b] {
                seen(peer, wolf, if gain > 0 { 5 } else { 4 }, 8 + gain, "Keeper").await?;
            }
            assert_eq!(
                a.initial_inventory[36],
                Some((item, if gain > 0 { 3 } else { 4 }, 0))
            );
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn a_neighbor_can_heal_but_cannot_command_or_take_the_owned_wolf() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let tmp = tempfile::tempdir()?;
        fixture(tmp.path(), "Keeper", 8, false, 319)?;
        let game = Running::configured(tmp.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Keeper").await?;
        let mut b = Peer::join(game.addr, "Neighbor").await?;
        let wolf = a.mob().await?.id;
        b.mob().await?;
        b.use_entity(wolf).await?;
        assert_eq!(inventory(&mut b).await?[36], Some((319, 3, 0)));
        for peer in [&mut a, &mut b] {
            seen(peer, wolf, 5, 11, "Keeper").await?;
        }
        held(&mut b, 1, -1, 0).await?;
        b.use_entity(wolf).await?;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            seen(peer, wolf, 5, 11, "Keeper").await?;
        }
        held(&mut a, 3, -1, 0).await?;
        a.use_entity(wolf).await?;
        assert_eq!(inventory(&mut a).await?[36], Some((319, 4, 0)));
        for peer in [&mut a, &mut b] {
            seen(peer, wolf, 4, 11, "Keeper").await?;
        }
        game.stop().await?;
        let game = Running::configured(tmp.path(), &[], Some(Mode::Survival)).await?;
        for (name, count) in [("Keeper", 4), ("Neighbor", 3)] {
            let mut peer = Peer::join(game.addr, name).await?;
            let wolf = peer.mob().await?.id;
            seen(&mut peer, wolf, 4, 11, "Keeper").await?;
            assert_eq!(peer.initial_inventory[36], Some((319, count, 0)));
        }
        game.stop().await
    })
    .await?
}

async fn tame_ocelot(mode: Mode) -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    encounters::seed_entities(
        dir,
        vec![encounters::native_mob(
            "Ozelot",
            [15.5, 4., 8.5],
            &[
                ("Health", Value::Short(10)),
                ("Age", Value::Int(0)),
                ("CatType", Value::Int(0)),
                ("Owner", Value::String(String::new())),
                ("Sitting", Value::Byte(0)),
            ],
        )],
    )?;
    {
        let mut w = World::open(dir)?;
        w.fixture_blocks(
            &(5..=20)
                .flat_map(|x| (4..=12).map(move |z| (p(x, 3, z), 1, 0)))
                .collect::<Vec<_>>(),
        )?;
        supplies(&w, "keeper", [10.5, 4., 8.5], &[(349, 4, 0)])?;
        supplies(&w, "neighbor", [9.5, 4., 9.5], &[])?;
        supplies(&w, "visitor", [10.5, 4., 7.5], &[])?;
    }
    let game = Running::configured(dir, &[], Some(mode)).await?;
    let mut a = Peer::join(game.addr, "Keeper").await?;
    let mut b = Peer::join(game.addr, "Neighbor").await?;
    let cat = a.mob().await?.id;
    assert_eq!(b.mob().await?.id, cat);
    a.use_entity(cat).await?;
    a.fence().await?;
    assert!(
        !a.statuses
            .iter()
            .any(|(id, s)| *id == cat && matches!(s, 6 | 7))
    );
    for peer in [&mut a, &mut b] {
        peer.mob_position(cat, |pos| pos[0] < 13 * 32).await?;
    }
    for (success, status, count) in [(false, 6, 3), (true, 7, 2)] {
        roll(&game, success);
        a.use_entity(cat).await?;
        assert_eq!(inventory(&mut a).await?[36], Some((349, count, 0)));
        for peer in [&mut a, &mut b] {
            peer.status(cat, status).await?;
        }
    }
    a.field_matches(cat, 18, |v| (1..=3).contains(&v)).await?;
    let coat = a.fields[&cat][&18];
    for peer in [&mut a, &mut b] {
        seen(peer, cat, 5, coat, "Keeper").await?;
    }
    b.use_entity(cat).await?;
    b.fence().await?;
    let mut visitor = Peer::join(game.addr, "Visitor").await?;
    assert_eq!(visitor.mob().await?.id, cat);
    seen(&mut visitor, cat, 5, coat, "Keeper").await?;
    held(&mut a, 1, -1, 0).await?;
    for flags in [4, 5] {
        a.use_entity(cat).await?;
        inventory(&mut a).await?;
        for peer in [&mut a, &mut b, &mut visitor] {
            seen(peer, cat, flags, coat, "Keeper").await?;
        }
    }
    held(&mut a, 0, 349, 0).await?;
    a.use_entity(cat).await?;
    let remaining = if matches!(mode, Mode::Creative) { 2 } else { 1 };
    assert_eq!(inventory(&mut a).await?[36], Some((349, remaining, 0)));
    game.stop().await?;
    let saved = breeding::records(dir)?;
    assert!(saved[0]["InLove"].as_i64().unwrap() > 0);
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0]["CatType"].as_i64(), Some(i64::from(coat)));
    assert_eq!(saved[0]["Owner"], Value::String("Keeper".into()));
    assert_eq!(saved[0]["Sitting"].as_i64(), Some(1));
    let game = Running::configured(dir, &[], Some(mode)).await?;
    for who in ["Keeper", "Neighbor"] {
        let mut peer = Peer::join(game.addr, who).await?;
        if who == "Keeper" {
            assert_eq!(peer.initial_inventory[36], Some((349, remaining, 0)));
        }
        let cat = peer.mob().await?.id;
        seen(&mut peer, cat, 5, coat, "Keeper").await?;
    }
    game.stop().await
}

#[tokio::test]
async fn survival_ocelot_approaches_before_taming_and_keeps_its_coat() -> Result<()> {
    timeout(Duration::from_secs(15), tame_ocelot(Mode::Survival)).await?
}

#[tokio::test]
async fn creative_ocelot_taming_also_spends_raw_fish() -> Result<()> {
    timeout(Duration::from_secs(15), tame_ocelot(Mode::Creative)).await?
}

fn lure_world(dir: &Path, close: bool) -> Result<()> {
    encounters::seed_entities(
        dir,
        vec![encounters::native_mob(
            "Ozelot",
            [12.5, 4., 8.5],
            &[
                ("Health", Value::Short(10)),
                ("Age", Value::Int(0)),
                ("Owner", Value::String(String::new())),
            ],
        )],
    )?;
    {
        let mut world = World::open(dir)?;
        world.fixture_blocks(
            &(3..=24)
                .flat_map(|x| (5..=12).map(move |z| (p(x, 3, z), 1, 0)))
                .collect::<Vec<_>>(),
        )?;
        if !close {
            world.fixture_blocks(&[(p(14, 4, 8), 1, 0), (p(14, 5, 8), 1, 0)])?;
        }
        supplies(
            &world,
            "watcher",
            [if close { 10.5 } else { 5.5 }, 4., 8.5],
            &[],
        )?;
        supplies(&world, "keeper", [8.5, 4., 8.5], &[(349, 4, 0)])?;
    }
    Ok(())
}

#[tokio::test]
async fn a_closer_empty_handed_observer_scares_the_ocelot_away_from_raw_fish() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        lure_world(dir, true)?;
        let game = Running::configured(dir, &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Keeper").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        let cat = a.mob().await?.id;
        assert_eq!(b.mob().await?.id, cat);
        for peer in [&mut a, &mut b] {
            timeout(Duration::from_secs(5), peer.east_of(cat, 14 * 32))
                .await
                .context("ocelot did not flee the closer empty-handed observer")??;
        }
        b.travel([5.5, 4., 8.5], false).await?;
        for peer in [&mut a, &mut b] {
            timeout(
                Duration::from_secs(6),
                peer.mob_position(cat, |pos| pos[0] < 11 * 32),
            )
            .await
            .context("ocelot did not return when the fish holder became nearer")??;
        }
        game.stop().await
    })
    .await?
}

async fn startled_ocelot(turn: bool) -> Result<()> {
    let tmp = tempfile::tempdir()?;
    lure_world(tmp.path(), false)?;
    let game = Running::configured(tmp.path(), &[], Some(Mode::Survival)).await?;
    let mut a = Peer::join(game.addr, "Keeper").await?;
    let mut b = Peer::join(game.addr, "Watcher").await?;
    let cat = a.mob().await?.id;
    assert_eq!(b.mob().await?.id, cat);
    for peer in [&mut a, &mut b] {
        peer.mob_position(cat, |pos| pos[0] < 11 * 32).await?;
    }
    if turn {
        redstone::face(&mut a, 5.).await?;
    } else {
        a.step([8.401, 4., 8.5], true).await?;
    }
    tokio::time::sleep(Duration::from_millis(450)).await;
    roll(&game, false);
    a.use_entity(cat).await?;
    assert_eq!(inventory(&mut a).await?[36], Some((349, 3, 0)));
    for peer in [&mut a, &mut b] {
        peer.status(cat, 6).await?;
    }
    if turn {
        redstone::face(&mut a, 11.).await?;
    } else {
        a.step([8.3, 4., 8.5], true).await?;
    }
    let start = std::time::Instant::now();
    tokio::time::sleep(Duration::from_millis(150)).await;
    a.use_entity(cat).await?;
    for peer in [&mut a, &mut b] {
        peer.east_of(cat, 12 * 32).await?;
        peer.fence().await?;
        assert!(
            !peer
                .statuses
                .iter()
                .any(|(id, s)| *id == cat && matches!(s, 6 | 7))
        );
    }
    if turn {
        tokio::time::sleep(Duration::from_secs(5)).await;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            assert!(peer.movement[&cat][0] >= 12 * 32);
        }
        redstone::face(&mut a, 5.).await?;
    }
    for peer in [&mut a, &mut b] {
        peer.mob_position(cat, |pos| pos[0] < 11 * 32).await?;
    }
    assert!(start.elapsed() >= Duration::from_millis(if turn { 9600 } else { 4600 }));
    roll(&game, true);
    a.use_entity(cat).await?;
    assert_eq!(inventory(&mut a).await?[36], Some((349, 2, 0)));
    for peer in [&mut a, &mut b] {
        peer.status(cat, 7).await?;
    }
    game.stop().await
}

#[tokio::test]
async fn ocelot_step_scares_then_allows_fish_again() -> Result<()> {
    timeout(Duration::from_secs(17), startled_ocelot(false)).await?
}

#[tokio::test]
async fn ocelot_turn_scares_then_allows_fish_again() -> Result<()> {
    timeout(Duration::from_secs(17), startled_ocelot(true)).await?
}

#[tokio::test]
async fn close_ocelots_notice_pitch_and_accumulated_short_steps() -> Result<()> {
    timeout(Duration::from_secs(16), async {
        for pitch in [false, true] {
            let tmp = tempfile::tempdir()?;
            lure_world(tmp.path(), false)?;
            let game = Running::configured(tmp.path(), &[], Some(Mode::Survival)).await?;
            let mut keeper = Peer::join(game.addr, "Keeper").await?;
            let mut watcher = Peer::join(game.addr, "Watcher").await?;
            let cat = keeper.mob().await?.id;
            assert_eq!(watcher.mob().await?.id, cat);
            for peer in [&mut keeper, &mut watcher] {
                peer.mob_position(cat, |pos| pos[0] < 11 * 32).await?;
            }
            for i in 1..=2 {
                if pitch {
                    let mut packet = vec![12];
                    packet.extend(0_f32.to_be_bytes());
                    packet.extend((if i == 1 { 5_f32 } else { 11_f32 }).to_be_bytes());
                    packet.push(1);
                    keeper.socket.write_all(&packet).await?;
                } else {
                    keeper
                        .step([8.5 - 0.051 * f64::from(i), 4., 8.5], true)
                        .await?;
                }
                if i == 1 {
                    tokio::time::sleep(Duration::from_millis(500)).await;
                    for peer in [&mut keeper, &mut watcher] {
                        peer.fence().await?;
                        assert!(peer.movement[&cat][0] < 11 * 32);
                    }
                }
            }
            for peer in [&mut keeper, &mut watcher] {
                peer.east_of(cat, 12 * 32).await?;
            }
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn a_step_during_a_distant_approach_only_scares_the_ocelot_when_repeated_up_close()
-> Result<()> {
    timeout(Duration::from_secs(14), async {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        lure_world(dir, false)?;
        {
            let world = World::open(dir)?;
            supplies(&world, "keeper", [4.5, 4., 8.5], &[(349, 4, 0)])?;
            supplies(&world, "watcher", [3.5, 4., 8.5], &[])?;
        }
        let game = Running::configured(dir, &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Keeper").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        let cat = a.mob().await?.id;
        assert_eq!(b.mob().await?.id, cat);
        for peer in [&mut a, &mut b] {
            let pos = peer.mob_position(cat, |p| p[0] < 12 * 32).await?;
            assert!(pos[0] > 11 * 32);
        }
        a.step([4.35, 4., 8.5], true).await?;
        for peer in [&mut a, &mut b] {
            peer.mob_position(cat, |p| p[0] < 10 * 32).await?;
        }
        a.step([4.2, 4., 8.5], true).await?;
        for peer in [&mut a, &mut b] {
            peer.east_of(cat, 13 * 32).await?;
        }
        game.stop().await
    })
    .await?
}

async fn wolf_defense(seated: bool, assist: bool) -> Result<()> {
    let tmp = tempfile::tempdir()?;
    fixture(tmp.path(), "Keeper", 20, false, 352)?;
    {
        let world = World::open(tmp.path())?;
        supplies(&world, "keeper", [14., 4., 8.5], &[])?;
        supplies(&world, "neighbor", [15.5, 4., 10.], &[])?;
    }
    let game = Running::configured(tmp.path(), &[], Some(Mode::Survival)).await?;
    let mut keeper = Peer::join(game.addr, "Keeper").await?;
    let mut other = Peer::join(game.addr, "Neighbor").await?;
    let wolf = keeper.mob().await?.id;
    assert_eq!(other.mob().await?.id, wolf);
    keeper.fence().await?;
    other.fence().await?;
    if !seated {
        keeper.use_entity(wolf).await?;
    }
    for peer in [&mut keeper, &mut other] {
        seen(peer, wolf, if seated { 5 } else { 4 }, 20, "Keeper").await?;
    }
    tokio::time::sleep(Duration::from_millis(3150)).await;
    if assist {
        keeper.attack(other.entity).await?;
        assert_eq!(other.health().await?.0, 19);
    } else {
        other.attack(keeper.entity).await?;
        assert_eq!(keeper.health().await?.0, 19);
    }
    let stays = seated && assist;
    for peer in [&mut keeper, &mut other] {
        seen(peer, wolf, if stays { 7 } else { 6 }, 20, "Keeper").await?;
    }
    if stays {
        tokio::time::sleep(Duration::from_millis(1600)).await;
        other.fence().await?;
        assert_eq!(other.vitals.unwrap().0, 19);
    } else {
        keeper.status(other.entity, 2).await?;
        let mut hp = other.vitals.unwrap().0;
        while hp > 16 {
            hp = other.health().await?.0;
        }
        assert_eq!(hp, 16);
        assert_eq!(other.health().await?.0, 12);
    }
    drop(other);
    seen(&mut keeper, wolf, if seated { 5 } else { 4 }, 20, "Keeper").await?;
    game.stop().await?;
    let tag = native(tmp.path())?;
    assert_eq!(tag["Sitting"], Value::Byte(i8::from(seated)));
    assert_ne!(tag.get("Angry"), Some(&Value::Byte(1)));
    Ok(())
}

#[tokio::test]
async fn wolves_defend_their_owner_then_resume_their_previous_posture() -> Result<()> {
    for seated in [true, false] {
        timeout(Duration::from_secs(13), wolf_defense(seated, false)).await??;
    }
    Ok(())
}

#[tokio::test]
async fn only_a_standing_wolf_joins_a_fight_started_by_its_owner() -> Result<()> {
    for seated in [true, false] {
        timeout(Duration::from_secs(13), wolf_defense(seated, true)).await??;
    }
    Ok(())
}

async fn defend_against_mob(species: &str, kind: u8, seated: bool) -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    encounters::seed_entities(
        dir,
        vec![
            encounters::native_mob(
                "Wolf",
                [12.5, 4., 8.5],
                &[
                    ("Health", Value::Short(20)),
                    ("Owner", Value::String("Keeper".into())),
                    ("Sitting", Value::Byte(i8::from(seated))),
                ],
            ),
            encounters::native_mob("Pig", [12.5, 4., 10.5], &[("Health", Value::Short(10))]),
            encounters::native_mob(species, [5.5, 4., 8.5], &[("Health", Value::Short(8))]),
        ],
    )?;
    {
        let mut world = World::open(dir)?;
        world.fixture_blocks(
            &(3..=15)
                .flat_map(|x| (4..=14).map(move |z| (p(x, 3, z), 1, 0)))
                .collect::<Vec<_>>(),
        )?;
        supplies(&world, "keeper", [10.5, 4., 8.5], &[])?;
        supplies(&world, "watcher", [14.5, 4., 12.5], &[])?;
        world.save_time(15500)?;
    }
    let game = Running::configured(dir, &[], Some(Mode::Survival)).await?;
    let mut a = Peer::join(game.addr, "Keeper").await?;
    let mut b = Peer::join(game.addr, "Watcher").await?;
    let mut ids = HashMap::new();
    for peer in [&mut a, &mut b] {
        for _ in 0..3 {
            let mob = peer.mob().await?;
            assert_eq!(*ids.entry(mob.kind).or_insert(mob.id), mob.id);
        }
        seen(peer, ids[&95], if seated { 5 } else { 4 }, 20, "Keeper").await?;
    }
    let enemy = ids[&kind];
    assert!(a.health().await?.0 < 20);
    b.status(a.entity, 2).await?;
    for peer in [&mut a, &mut b] {
        seen(peer, ids[&95], 4, 20, "Keeper").await?;
        peer.status(enemy, 2).await?;
        peer.status(enemy, 3).await?;
        assert!(!peer.statuses.iter().any(|(id, _)| *id == ids[&90]));
        seen(peer, ids[&95], if seated { 5 } else { 4 }, 20, "Keeper").await?;
    }
    game.stop().await
}

#[tokio::test]
async fn sitting_and_standing_wolves_defend_against_a_zombie() -> Result<()> {
    for seated in [true, false] {
        timeout(
            Duration::from_secs(16),
            defend_against_mob("Zombie", 54, seated),
        )
        .await??;
    }
    Ok(())
}

#[tokio::test]
async fn a_sitting_wolf_defends_against_a_skeleton_after_its_arrow_hurts_the_owner() -> Result<()> {
    timeout(
        Duration::from_secs(18),
        defend_against_mob("Skeleton", 51, true),
    )
    .await?
}

#[tokio::test]
async fn a_sitting_wolf_defends_against_a_leaping_spider() -> Result<()> {
    timeout(
        Duration::from_secs(18),
        defend_against_mob("Spider", 52, true),
    )
    .await?
}

async fn pig_hunt(ranged: bool) -> Result<()> {
    timeout(Duration::from_secs(24), async {
        for seated in [true, false] {
            let tmp = tempfile::tempdir()?;
            let dir = tmp.path();
            encounters::seed_entities(
                dir,
                vec![
                    encounters::native_mob(
                        "Wolf",
                        [10.5, 4., 8.5],
                        &[
                            ("Health", Value::Short(20)),
                            ("Owner", Value::String("Keeper".into())),
                            ("Sitting", Value::Byte(i8::from(seated))),
                        ],
                    ),
                    encounters::native_mob("Pig", [11.5, 4., 8.5], &[("Health", Value::Short(10))]),
                ],
            )?;
            {
                let mut world = World::open(dir)?;
                let mut pen = Vec::new();
                for x in 7..=13 {
                    for z in 6..=10 {
                        pen.push((p(x, 3, z), 1, 0));
                        if x == 7 || x == 13 || z == 6 || z == 10 {
                            for y in 4..=5 {
                                pen.push((p(x, y, z), 1, 0));
                            }
                        }
                    }
                }
                world.fixture_blocks(&pen)?;
                if ranged {
                    supplies(
                        &world,
                        "keeper",
                        [11.5, 4., 7.5],
                        &[(261, 1, 0), (262, 2, 0)],
                    )?;
                } else {
                    supplies(&world, "keeper", [9., 4., 8.5], &[])?;
                }
                supplies(&world, "watcher", [10.5, 4., 9.5], &[])?;
            }
            let game = Running::configured(dir, &[], Some(Mode::Survival)).await?;
            let mut a = Peer::join(game.addr, "Keeper").await?;
            let mut b = Peer::join(game.addr, "Watcher").await?;
            let mut ids = HashMap::new();
            for peer in [&mut a, &mut b] {
                for _ in 0..2 {
                    let mob = peer.mob().await?;
                    assert_eq!(*ids.entry(mob.kind).or_insert(mob.id), mob.id);
                }
                seen(peer, ids[&95], if seated { 5 } else { 4 }, 20, "Keeper").await?;
            }
            let pig = ids[&90];
            if ranged {
                archery::draw(&mut a, 43., 350).await?;
                assert_eq!(a.object(60, a.entity).await?, b.object(60, a.entity).await?);
            } else {
                a.attack(pig).await?;
            }
            for peer in [&mut a, &mut b] {
                peer.status(pig, 2).await?;
            }
            if seated || ranged {
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
            for peer in [&mut a, &mut b] {
                if seated || ranged {
                    peer.fence().await?;
                    assert!(!peer.statuses.iter().any(|(id, _)| *id == pig));
                } else {
                    peer.status(pig, 2).await?;
                    peer.status(pig, 3).await?;
                }
                seen(peer, ids[&95], if seated { 5 } else { 4 }, 20, "Keeper").await?;
            }
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn only_standing_wolves_help_a_keeper_hunt_the_struck_pig() -> Result<()> {
    pig_hunt(false).await
}

#[tokio::test]
async fn wolves_leave_a_pig_alone_when_the_owner_shoots_it() -> Result<()> {
    pig_hunt(true).await
}

async fn wolf_archers(seated: bool, owner_shoots: bool) -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    fixture(dir, "Keeper", 20, false, 352)?;
    let (shooter, target) = if owner_shoots {
        ("Keeper", "Neighbor")
    } else {
        ("Neighbor", "Keeper")
    };
    {
        let world = World::open(dir)?;
        supplies(
            &world,
            &shooter.to_ascii_lowercase(),
            [13.5, 4., 6.5],
            &[(261, 1, 0), (262, 2, 0)],
        )?;
        supplies(&world, &target.to_ascii_lowercase(), [13.5, 4., 10.5], &[])?;
    }
    let game = Running::configured(dir, &[], Some(Mode::Survival)).await?;
    let mut a = Peer::join(game.addr, shooter).await?;
    let mut b = Peer::join(game.addr, target).await?;
    let wolf = a.mob().await?.id;
    assert_eq!(b.mob().await?.id, wolf);
    if !seated {
        let keeper = if owner_shoots { &mut a } else { &mut b };
        keeper.use_entity(wolf).await?;
    }
    let initial = if seated { 5 } else { 4 };
    for peer in [&mut a, &mut b] {
        seen(peer, wolf, initial, 20, "Keeper").await?;
    }
    tokio::time::sleep(Duration::from_millis(3150)).await;
    archery::draw(&mut a, 0., 450).await?;
    assert_eq!(a.object(60, a.entity).await?, b.object(60, a.entity).await?);
    let after_arrow = b.health().await?.0;
    assert!(after_arrow < 20);
    a.status(b.entity, 2).await?;
    if owner_shoots {
        tokio::time::sleep(Duration::from_secs(3)).await;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            assert_eq!(peer.fields[&wolf][&16], initial);
        }
        assert_eq!(b.vitals.unwrap().0, after_arrow);
    } else {
        assert_eq!(a.health().await?.0, 16);
        b.status(a.entity, 2).await?;
        for peer in [&mut a, &mut b] {
            seen(peer, wolf, 6, 20, "Keeper").await?;
        }
        drop(a);
        seen(&mut b, wolf, initial, 20, "Keeper").await?;
    }
    game.stop().await
}

#[tokio::test]
async fn wolves_defend_against_a_player_arrow_in_either_posture() -> Result<()> {
    for seated in [true, false] {
        timeout(Duration::from_secs(12), wolf_archers(seated, false)).await??;
    }
    Ok(())
}

#[tokio::test]
async fn firing_an_arrow_at_a_player_does_not_send_the_archers_wolf() -> Result<()> {
    for seated in [true, false] {
        timeout(Duration::from_secs(12), wolf_archers(seated, true)).await??;
    }
    Ok(())
}

async fn pet_escape(cat: bool, obstructed: bool) -> Result<()> {
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    encounters::seed_entities(
        dir,
        vec![encounters::native_mob(
            if cat { "Ozelot" } else { "Wolf" },
            [12.5, 4., 8.5],
            &[
                ("Owner", Value::String("Keeper".into())),
                ("Health", Value::Short(10)),
                ("CatType", Value::Byte(2)),
                ("Sitting", Value::Byte(1)),
            ],
        )],
    )?;
    {
        let mut world = World::open(dir)?;
        let mut blocks: Vec<_> = (-5..=15)
            .flat_map(|x| (4..=12).map(move |z| (p(x, 3, z), 1, 0)))
            .collect();
        for (x, z) in [(11, 8), (13, 8), (12, 7), (12, 9)] {
            for y in 4..=5 {
                blocks.push((p(x, y, z), 1, 0));
            }
        }
        if obstructed {
            blocks.push((p(-2, 4, 6), 1, 0));
        }
        world.fixture_blocks(&blocks)?;
        supplies(&world, "keeper", [10.5, 4., 8.5], &[])?;
        supplies(&world, "watcher", [10.5, 4., 11.5], &[])?;
    }
    let start = [400, 128, 272];
    let landing = [-48, 128, if obstructed { 240 } else { 208 }];
    let game = Running::configured(dir, &[], Some(Mode::Survival)).await?;
    let mut a = Peer::join(game.addr, "Keeper").await?;
    let mut b = Peer::join(game.addr, "Watcher").await?;
    let id = a.mob().await?.id;
    assert_eq!(b.mob().await?.id, id);
    for (seated, x) in [(true, -1.5), (false, 0.55)] {
        if !seated {
            a.travel([10.5, 4., 8.5], false).await?;
            a.use_entity(id).await?;
            for peer in [&mut a, &mut b] {
                peer.field(id, 16, 4).await?;
            }
        }
        a.travel([x, 4., 8.5], false).await?;
        tokio::time::sleep(Duration::from_millis(550)).await;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            assert_eq!(peer.movement[&id], start);
        }
    }
    a.step([0.5, 4., 8.5], true).await?;
    for peer in [&mut a, &mut b] {
        loop {
            let (packet, entity, pos) = peer.next_movement().await?;
            if entity == id && pos != start {
                assert_eq!((packet, pos), (0x22, landing));
                break;
            }
        }
    }
    game.stop().await?;
    let game = Running::configured(dir, &[], Some(Mode::Survival)).await?;
    let mut late = Peer::join(game.addr, "Watcher").await?;
    let pet = late.mob().await?;
    assert_eq!(pet.pos, landing);
    assert_eq!(pet.meta[&16], 4);
    assert_eq!(late.text_fields[&(pet.id, 17)], "Keeper");
    game.stop().await
}

#[tokio::test]
async fn an_enclosed_wolf_teleports_across_a_chunk_at_twelve_blocks_then_reopens() -> Result<()> {
    timeout(Duration::from_secs(13), pet_escape(false, false)).await?
}

#[tokio::test]
async fn an_enclosed_cat_skips_the_obstructed_landing_cell_and_reopens() -> Result<()> {
    timeout(Duration::from_secs(13), pet_escape(true, true)).await?
}

#[tokio::test]
async fn a_wolf_walks_at_sixteen_blocks_and_waits_for_a_safe_distant_landing() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        encounters::seed_entities(
            dir,
            vec![encounters::native_mob(
                "Wolf",
                [12.5, 4., 8.5],
                &[
                    ("Owner", Value::String("Keeper".into())),
                    ("Health", Value::Short(20)),
                ],
            )],
        )?;
        {
            let mut world = World::open(dir)?;
            let mut blocks: Vec<_> = (-17..=15)
                .flat_map(|x| (4..=12).map(move |z| (p(x, 3, z), 1, 0)))
                .collect();
            for dx in -2i32..=2 {
                for dz in -2i32..=2 {
                    if dx.abs().max(dz.abs()) == 2 {
                        blocks.push((p(-9 + dx, 4, 8 + dz), 1, 0));
                    }
                }
            }
            world.fixture_blocks(&blocks)?;
            supplies(&world, "keeper", [10.5, 4., 8.5], &[])?;
            supplies(&world, "watcher", [10.5, 4., 11.5], &[])?;
        }
        let game = Running::configured(dir, &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Keeper").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        let id = a.mob().await?.id;
        assert_eq!(b.mob().await?.id, id);
        a.travel([-3.5, 4., 8.5], false).await?;
        for peer in [&mut a, &mut b] {
            let pos = peer.mob_position(id, |pos| pos[0] < 390).await?;
            assert!(pos[0] > 300);
        }
        a.travel([-8.5, 4., 8.5], false).await?;
        tokio::time::sleep(Duration::from_millis(550)).await;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            assert!(peer.movement[&id][0] > 250);
        }
        a.travel([-13.5, 4., 8.5], false).await?;
        for peer in [&mut a, &mut b] {
            assert_eq!(
                peer.mob_position(id, |pos| pos[0] < 0).await?,
                [-496, 128, 208]
            );
        }
        game.stop().await
    })
    .await?
}

async fn pet_detour(cat: bool) -> Result<()> {
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    encounters::seed_entities(
        dir,
        vec![encounters::native_mob(
            if cat { "Ozelot" } else { "Wolf" },
            [12.5, 4., 8.5],
            &[
                ("Owner", Value::String("Keeper".into())),
                ("Health", Value::Short(10)),
                ("CatType", Value::Byte(2)),
            ],
        )],
    )?;
    {
        let mut world = World::open(dir)?;
        let mut blocks: Vec<_> = (-5..=15)
            .flat_map(|x| (3..=13).map(move |z| (p(x, 3, z), 1, 0)))
            .collect();
        for z in 7..=9 {
            for y in 4..=5 {
                blocks.push((p(9, y, z), 1, 0));
            }
        }
        world.fixture_blocks(&blocks)?;
        supplies(&world, "keeper", [10.5, 4., 8.5], &[])?;
        supplies(&world, "watcher", [11.5, 4., 12.5], &[])?;
    }
    let game = Running::configured(dir, &[], Some(Mode::Survival)).await?;
    let mut a = Peer::join(game.addr, "Keeper").await?;
    let mut b = Peer::join(game.addr, "Watcher").await?;
    let id = a.mob().await?.id;
    assert_eq!(b.mob().await?.id, id);
    for xz in [
        [10.5, 11.5],
        [7.5, 11.5],
        [7.5, 8.5],
        [3.5, 8.5],
        [-1.5, 8.5],
    ] {
        a.travel([xz[0], 4., xz[1]], false).await?;
    }
    for peer in [&mut a, &mut b] {
        let mut skirted = false;
        loop {
            let (packet, entity, [x, y, z]) = peer.next_movement().await?;
            if entity != id {
                continue;
            }
            assert_ne!(packet, 0x22);
            assert_eq!(y, 128);
            if (9 * 32 - 8..=10 * 32 + 8).contains(&x) {
                assert!(
                    !(7 * 32 - 8..=10 * 32 + 8).contains(&z),
                    "wall collision at {x} {z}"
                );
                skirted = true;
            }
            if x <= 48 {
                assert!(skirted);
                break;
            }
        }
    }
    game.stop().await
}

#[tokio::test]
async fn wolf_walks_around_a_wall_in_view_of_two_players() -> Result<()> {
    timeout(Duration::from_secs(15), pet_detour(false)).await?
}

#[tokio::test]
async fn cat_walks_around_a_wall_in_view_of_two_players() -> Result<()> {
    timeout(Duration::from_secs(15), pet_detour(true)).await?
}

#[tokio::test]
async fn wild_wolf_health_follows_the_initial_egg_packet_hit_and_restart() -> Result<()> {
    timeout(Duration::from_secs(23), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            supplies(&w, "keeper", [8.5, 4., 8.5], &[(383, 1, 95)])?;
            supplies(&w, "neighbor", [8.5, 4., 11.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Keeper").await?;
        let mut b = Peer::join(game.addr, "Neighbor").await?;
        a.use_face(10, 3, 8, 1).await?;
        let wolf = a.mob().await?;
        let observed = b.mob().await?;
        assert_eq!((observed.id, observed.kind), (wolf.id, 95));
        assert_eq!((wolf.meta[&18], observed.meta[&18]), (0, 0));
        for peer in [&mut a, &mut b] {
            seen(peer, wolf.id, 0, 8, "").await?;
        }
        a.attack(wolf.id).await?;
        for peer in [&mut a, &mut b] {
            seen(peer, wolf.id, 2, 7, "").await?;
        }
        game.stop().await?;
        assert_eq!(native(dir.path())?["Health"], Value::Short(7));
        let game = Running::start(dir.path()).await?;
        let mut c = Peer::join(game.addr, "Visitor").await?;
        let saved = c.mob().await?;
        assert_eq!((saved.kind, saved.meta[&18]), (95, 7));
        game.stop().await
    })
    .await?
}
