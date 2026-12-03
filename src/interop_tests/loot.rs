//! Reproduce uncommon equipment rolls while the hunter and collector play over TCP.
use super::{
    enchanted_tools::{equip, tool},
    *,
};
use crate::{config::Mode, world::World};
use fastnbt::Value;

async fn hunt(species: &str, seed: u64, looting: i16, item: i16, enchanted: bool) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let ground = [8.5, 4., 8.5];
    encounters::seed_entities(
        dir.path(),
        vec![encounters::native_mob(
            species,
            ground,
            &[
                ("Health", Value::Short(1)),
                ("Motion", Value::List(vec![Value::Double(0.); 3])),
                ("Rotation", Value::List(vec![Value::Float(0.); 2])),
                ("OnGround", Value::Byte(1)),
            ],
        )],
    )?;
    {
        let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
        let mut pen: Vec<_> = (6..=10)
            .flat_map(|x| (6..=10).map(move |z| (environment::p(x, 7, z), 1, 0)))
            .collect();
        for y in [4, 5] {
            pen.extend([(7, 8), (9, 8), (8, 9)].map(|(x, z)| (environment::p(x, y, z), 1, 0)));
        }
        w.fixture_blocks(&pen)?;
        let sword = if looting > 0 {
            tool(276, &[(21, looting)])?
        } else {
            tool(276, &[])?
        };
        equip(&w, "hunter", [8.5, 4., 5.], vec![sword])?;
        equip(&w, "porter", [11.5, 4., 8.5], vec![])?;
    }
    let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
    game.state.upgrade().unwrap().seed_equipment_loot(seed);
    let mut a = Peer::join(game.addr, "Hunter").await?;
    let mut b = Peer::join(game.addr, "Porter").await?;
    let mob = a.mob().await?;
    assert_eq!(b.mob().await?.id, mob.id);
    a.attack(mob.id).await?;
    let stack = (item, 1, 0);
    let dropped = b.spawned_item(stack).await?;
    assert_eq!(a.spawned_item(stack).await?, dropped, "seed {seed}");
    game.stop().await?;
    if enchanted && let Some(dest) = std::env::var_os("KOUSAKA_QA_RARE_BOW_EXPORT") {
        export_region_fixture(dir.path(), Path::new(&dest))?;
    }
    let game = Running::start(dir.path()).await?;
    let mut a = Peer::join(game.addr, "Hunter").await?;
    let mut b = Peer::join(game.addr, "Porter").await?;
    let (eid, pos) = b.spawned_item(stack).await?;
    assert_eq!(a.spawned_item(stack).await?.0, eid);
    b.step([11.5, 4., 6.5], true).await?;
    b.step([8.5, 4., 6.5], true).await?;
    b.step([f64::from(pos[0]) / 32., 4., f64::from(pos[2]) / 32.], true)
        .await?;
    let collector = b.entity;
    for p in [&mut a, &mut b] {
        p.collected(eid, collector).await?;
    }
    game.stop().await?;
    let game = Running::start(dir.path()).await?;
    let b = Peer::join(game.addr, "Porter").await?;
    let slot = b
        .initial_inventory
        .iter()
        .position(|&s| s == Some(stack))
        .expect("porter kept the equipment") as i16;
    if enchanted {
        assert_eq!(enchanting::decoded(&b, 0, slot)?, [(48, 1)]);
    } else {
        assert!(!b.slot_tags.contains_key(&(0, slot)));
    }
    game.stop().await?;
    Ok(())
}

#[tokio::test]
async fn archers_recover_plain_and_power_bows_and_keep_their_tags_after_restart() -> Result<()> {
    timeout(Duration::from_secs(28), async {
        hunt("Skeleton", 29, 0, 261, true).await?;
        hunt("Skeleton", 277, 0, 261, false).await?;
        hunt("Skeleton", 367, 3, 261, false).await
    })
    .await?
}

#[tokio::test]
async fn a_hunter_and_porter_recover_the_four_observed_zombie_drops() -> Result<()> {
    timeout(Duration::from_secs(32), async {
        for (seed, item) in [(52, 256), (1101, 265), (1224, 267), (386, 306)] {
            hunt("Zombie", seed, 0, item, false).await?;
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn pigman_gold_ingot_and_sword_are_shared_world_drops() -> Result<()> {
    timeout(Duration::from_secs(22), async {
        hunt("PigZombie", 74, 0, 266, false).await?;
        hunt("PigZombie", 737, 0, 283, false).await
    })
    .await?
}

#[tokio::test]
async fn an_archer_recovers_a_native_skeleton_bow_and_fires_it_after_restart() -> Result<()> {
    timeout(Duration::from_secs(24), async {
        let temp = tempfile::tempdir()?;
        let dir = temp.path().join("range");
        let (x, z) = if let Some(source) = std::env::var_os("KOUSAKA_QA_ORIGINAL_RARE_BOW") {
            export_region_fixture(Path::new(&source), &dir)?;
            (1032., 1034.)
        } else {
            let bow = tool(261, &[(48, 1)])?;
            encounters::seed_entities(
                &dir,
                vec![encounters::native_mob(
                    "Item",
                    [8.5, 4.125, 8.5],
                    &[
                        ("Item", Value::Compound(bow.native_stack()?)),
                        ("Health", Value::Short(5)),
                        ("Motion", Value::List(vec![Value::Double(0.); 3])),
                        ("Rotation", Value::List(vec![Value::Float(0.); 2])),
                        ("Age", Value::Short(30)),
                        ("OnGround", Value::Byte(1)),
                    ],
                )],
            )?;
            (8., 8.)
        };
        {
            let mut w = World::open_mode(&dir, Some(Mode::Survival))?;
            w.save_time(6000)?;
            environment::supplies(&w, "archer", [x + 0.5, 4., z - 6.5], &[(262, 2, 0)])?;
            equip(&w, "ranger", [x + 0.5, 4., z - 3.5], vec![])?;
        }
        let game = Running::configured(&dir, &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Archer").await?;
        let mut b = Peer::join(game.addr, "Ranger").await?;
        let (eid, pos) = a.spawned_item((261, 1, 0)).await?;
        assert_eq!(b.spawned_item((261, 1, 0)).await?.0, eid);
        let [px, _, pz] = pos.map(|c| f64::from(c) / 32.);
        a.step([px, 4., pz], true).await?;
        let archer = a.entity;
        for p in [&mut a, &mut b] {
            p.collected(eid, archer).await?;
        }
        a.step([x + 0.5, 4., z - 6.5], true).await?;
        a.fence().await?;
        game.stop().await?;
        let game = Running::start(&dir).await?;
        let mut a = Peer::join(game.addr, "Archer").await?;
        let mut b = Peer::join(game.addr, "Ranger").await?;
        let slot = a
            .initial_inventory
            .iter()
            .position(|&s| s == Some((261, 1, 0)))
            .unwrap();
        assert_eq!(enchanting::decoded(&a, 0, slot as i16)?, [(48, 1)]);
        a.socket.write_all(&[0x10, 0, (slot - 36) as u8]).await?;
        tokio::time::sleep(Duration::from_millis(3150)).await;
        archery::draw(&mut a, 0., 1060).await?;
        assert_eq!(a.object(60, a.entity).await?, b.object(60, a.entity).await?);
        let hp = b.health().await?.0;
        assert!((4..=11).contains(&hp), "Power I full draw left {hp} health");
        a.status(b.entity, 2).await?;
        game.stop().await?;
        let w = World::open(&dir)?;
        let quiver = w.player("archer")?.unwrap().1;
        let bow = quiver.slots[slot].as_ref().unwrap();
        assert_eq!((bow.id, bow.damage, bow.enchantment(48)), (261, 1, 1));
        Ok(())
    })
    .await?
}
