//! Damage, particles, knockback and loot as seen by independent combatants.
use super::{
    enchanted_tools::{equip, tool},
    *,
};
use crate::{config::Mode, inventory::PlayerState, play::Pose, world::World};
use fastnbt::Value;
use std::collections::HashMap;

fn arena(dir: &Path, weapons: Vec<crate::inventory::Item>) -> Result<()> {
    let w = World::open_mode(dir, Some(Mode::Survival))?;
    equip(&w, "fencer", [8.5, 4., 6.5], weapons)?;
    let mut state = PlayerState::empty();
    state.life.food = 16;
    w.save_player(
        "partner",
        &Pose {
            pos: [8.5, 4., 8.5],
            look: [0.; 2],
        },
        &state,
    )?;
    equip(&w, "judge", [11.5, 4., 8.5], vec![])
}

#[tokio::test]
async fn two_duelists_compare_weapon_materials_sharpness_and_knockback_with_a_referee() -> Result<()>
{
    timeout(Duration::from_secs(24), async {
        let dir = tempfile::tempdir()?;
        arena(
            dir.path(),
            vec![
                tool(268, &[(16, 1), (19, 2)])?,
                tool(268, &[(17, 5)])?,
                tool(279, &[])?,
                tool(269, &[])?,
            ],
        )?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Fencer").await?;
        let mut b = Peer::join(game.addr, "Partner").await?;
        let mut c = Peer::join(game.addr, "Judge").await?;
        tokio::time::sleep(Duration::from_millis(3170)).await;
        let target = b.entity;
        let mut health = 20;
        for (slot, (min, max)) in [(5, 7), (4, 4), (6, 6), (1, 1)].into_iter().enumerate() {
            a.socket.write_all(&[16, 0, slot as u8]).await?;
            a.attack(target).await?;
            let next = b.health().await?.0;
            assert!(
                (min..=max).contains(&(health - next)),
                "slot {slot} dealt {}",
                health - next
            );
            health = next;
            let impulse = b.velocity(target).await?;
            assert_eq!(c.velocity(target).await?, impulse);
            c.status(target, 2).await?;
            if slot == 0 {
                assert!((3330..=3345).contains(&impulse[2]), "{impulse:?}");
                assert!((2290..=2305).contains(&impulse[1]));
                for p in [&mut a, &mut b, &mut c] {
                    p.animation(target, 7).await?;
                }
            } else {
                assert!((950..=958).contains(&impulse[2]));
            }
            tokio::time::sleep(Duration::from_millis(570)).await;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Fencer").await?;
        let b = Peer::join(game.addr, "Partner").await?;
        assert_eq!(b.vitals.unwrap().0, health);
        let (_, bag, _) = a.click(0, 9, 1, None, false).await?;
        assert_eq!(
            &bag[36..40],
            &[
                Some((268, 1, 1)),
                Some((268, 1, 1)),
                Some((279, 1, 2)),
                Some((269, 1, 2))
            ]
        );
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn fire_aspect_persists_on_a_duelist_and_two_peers_see_the_fire_go_out() -> Result<()> {
    timeout(Duration::from_secs(26), async {
        let dir = tempfile::tempdir()?;
        arena(dir.path(), vec![tool(268, &[(20, 2)])?])?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Fencer").await?;
        let mut b = Peer::join(game.addr, "Partner").await?;
        tokio::time::sleep(Duration::from_millis(3150)).await;
        a.attack(b.entity).await?;
        assert_eq!(b.health().await?.0, 16);
        a.field(b.entity, 0, 1).await?;
        assert_eq!(b.health().await?.0, 15);
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Judge").await?;
        let mut b = Peer::join(game.addr, "Partner").await?;
        a.field(b.entity, 0, 1).await?;
        a.field(b.entity, 0, 0).await?;
        b.fence().await?;
        assert!((7..15).contains(&b.vitals.unwrap().0));
        game.stop().await
    })
    .await?
}

fn saved_health(dir: &Path) -> Result<HashMap<String, i16>> {
    let mut r = fastanvil::Region::from_stream(std::fs::File::open(dir.join("region/r.0.0.mca"))?)?;
    let root: Value = fastnbt::from_bytes(&r.read_chunk(0, 0)?.unwrap())?;
    let Value::Compound(root) = root else {
        unreachable!()
    };
    let Value::Compound(level) = &root["Level"] else {
        unreachable!()
    };
    let Value::List(rows) = &level["Entities"] else {
        unreachable!()
    };
    Ok(rows
        .iter()
        .filter_map(|v| {
            let Value::Compound(e) = v else { return None };
            let (Some(Value::String(id)), Some(Value::Short(hp))) = (e.get("id"), e.get("Health"))
            else {
                return None;
            };
            Some((id.clone(), *hp))
        })
        .collect())
}

#[tokio::test]
async fn hunters_test_smite_and_bane_on_seven_species_then_revisit_the_encounters() -> Result<()> {
    timeout(Duration::from_secs(23), async {
        let dir = tempfile::tempdir()?;
        let samples = [
            ("Skeleton", 51, 0, 5, 24),
            ("Zombie", 54, 0, 4, 22),
            ("PigZombie", 57, 0, 4, 22),
            ("Spider", 52, 1, 5, 24),
            ("CaveSpider", 59, 1, 5, 24),
            ("Silverfish", 60, 1, 5, 24),
            ("Cow", 92, 0, 4, 4),
        ];
        encounters::seed_entities(
            dir.path(),
            samples
                .iter()
                .enumerate()
                .map(|(i, (name, _, _, _, _))| {
                    encounters::native_mob(
                        name,
                        [4.5 + i as f64, 4., 8.5],
                        &[("Health", Value::Short(40))],
                    )
                })
                .collect(),
        )?;
        {
            let mut w = World::open(dir.path())?;
            let roof = (1..16)
                .flat_map(|x| (1..16).map(move |z| (environment::p(x, 7, z), 4, 0)))
                .collect::<Vec<_>>();
            w.fixture_blocks(&roof)?;
            equip(
                &w,
                "fencer",
                [8.5, 4., 6.5],
                vec![tool(268, &[(17, 5)])?, tool(268, &[(18, 5)])?],
            )?;
            equip(&w, "judge", [9.5, 4., 9.5], vec![])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Fencer").await?;
        let mut b = Peer::join(game.addr, "Judge").await?;
        for _ in &samples {
            let m = a.mob().await?;
            let (_, _, slot, _, _) = samples.iter().find(|s| s.1 == m.kind).unwrap();
            a.fence().await?;
            let pos = a
                .movement
                .get(&m.id)
                .copied()
                .unwrap_or(m.pos)
                .map(|v| f64::from(v) / 32.);
            a.travel([pos[0], pos[1], pos[2] - 2.], false).await?;
            a.socket.write_all(&[16, 0, *slot]).await?;
            a.attack(m.id).await?;
            for p in [&mut a, &mut b] {
                p.status(m.id, 2).await?;
                if m.kind != 92 {
                    p.animation(m.id, 7).await?;
                }
            }
        }
        game.stop().await?;
        let hp = saved_health(dir.path())?;
        let game = Running::start(dir.path()).await?;
        let mut b = Peer::join(game.addr, "Judge").await?;
        let mut visible = std::collections::HashSet::new();
        for _ in &samples {
            visible.insert(b.mob().await?.kind);
        }
        for (name, kind, _, low, high) in samples {
            assert!(visible.contains(&kind));
            let dealt = 40 - hp[name];
            assert!((low..=high).contains(&dealt), "{name} lost {dealt}");
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn ranchers_hunt_with_looting_and_fire_aspect_then_rejoin_to_collect_the_cooked_meat()
-> Result<()> {
    timeout(Duration::from_secs(26), async {
        let dir = tempfile::tempdir()?;
        let stock = [
            ("Cow", 8.5),
            ("Chicken", 5.5),
            ("Sheep", 11.5),
            ("Pig", 13.5),
        ];
        encounters::seed_entities(
            dir.path(),
            stock
                .iter()
                .map(|(name, x)| {
                    encounters::native_mob(
                        name,
                        [*x, 4., 9.5],
                        &[("Health", Value::Short(4)), ("Color", Value::Byte(12))],
                    )
                })
                .collect(),
        )?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            equip(
                &w,
                "rancher",
                [8.5, 4., 6.5],
                vec![tool(276, &[(16, 3), (20, 2), (21, 3)])?],
            )?;
            equip(&w, "partner", [8.5, 4., 13.5], vec![])?;
        }
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_MELEE_RANGE") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Rancher").await?;
        let mut b = Peer::join(game.addr, "Partner").await?;
        for _ in &stock {
            let m = a.mob().await?;
            a.fence().await?;
            let pos = a
                .movement
                .get(&m.id)
                .copied()
                .unwrap_or(m.pos)
                .map(|v| f64::from(v) / 32.);
            a.travel([pos[0], pos[1], pos[2] - 2.8], false).await?;
            a.attack(m.id).await?;
            for p in [&mut a, &mut b] {
                p.status(m.id, 3).await?;
                p.animation(m.id, 7).await?;
            }
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
        for (item, low, high) in [
            (364, 1, 6),
            (334, 0, 5),
            (366, 1, 1),
            (288, 0, 5),
            (35, 1, 1),
            (320, 0, 5),
            (363, 0, 0),
            (365, 0, 0),
            (319, 0, 0),
        ] {
            let first = a.observed_drops(item).await?;
            let second = b.observed_drops(item).await?;
            let ids =
                |rows: &[(i32, i8, [i32; 3])]| rows.iter().map(|r| (r.0, r.1)).collect::<Vec<_>>();
            assert_eq!(ids(&first), ids(&second));
            assert!(
                (low..=high).contains(&first.len()),
                "item {item}: {first:?}"
            );
            assert!(first.iter().all(|r| r.1 == 1));
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Rancher").await?;
        let mut b = Peer::join(game.addr, "Partner").await?;
        let (eid, pos) = b.spawned_item((366, 1, 0)).await?;
        assert_eq!(a.spawned_item((366, 1, 0)).await?.0, eid);
        b.travel(
            [f64::from(pos[0]) / 32., 4., f64::from(pos[2]) / 32.],
            false,
        )
        .await?;
        a.collected(eid, b.entity).await?;
        game.stop().await?;
        let w = World::open(dir.path())?;
        let bag = w.player("partner")?.unwrap().1;
        assert!(bag.slots.iter().flatten().any(|i| i.id == 366));
        assert_eq!(
            w.player("rancher")?.unwrap().1.slots[36]
                .as_ref()
                .unwrap()
                .damage,
            4
        );
        Ok(())
    })
    .await?
}
