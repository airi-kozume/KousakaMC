//! Encounters played over two independent TCP connections in disposable worlds.
use super::*;
use crate::inventory::{Item, PlayerState};

#[tokio::test]
async fn chicken_and_sheep_leave_collectible_persistent_loot() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Rancher").await?;
        let mut b = Peer::join(game.addr, "Counter").await?;
        b.travel([4.5, 4., 8.5], false).await?;
        for (species, item) in [(93, 365), (91, 35)] {
            let z = if species == 91 { 18 } else { 8 };
            a.travel([9.5, 4., f64::from(z) + 0.5], false).await?;
            a.select(383, species).await?;
            a.use_face(12, 3, z, 1).await?;
            let mob = a.mob().await?;
            assert_eq!(b.mob().await?.id, mob.id);
            a.select(276, 0).await?;
            a.attack(mob.id).await?;
            if species == 91 {
                b.status(mob.id, 2).await?;
                tokio::time::sleep(Duration::from_millis(700)).await;
                a.fence().await?;
                let pos = a.movement[&mob.id].map(|x| f64::from(x) / 32.);
                a.travel([pos[0] - 2.5, pos[1], pos[2]], false).await?;
                a.attack(mob.id).await?;
            }
            let stack = (
                item,
                1,
                if species == 91 {
                    mob.meta[&16] as i16 & 15
                } else {
                    0
                },
            );
            a.status(mob.id, 3).await?;
            b.status(mob.id, 3).await?;
            let (id, [x, y, z]) = a.spawned_item(stack).await?;
            let (other, [ox, oy, oz]) = b.spawned_item(stack).await?;
            assert_eq!((id, x, z), (other, ox, oz));
            assert!(y.abs_diff(oy) <= 10);
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut b = Peer::join(game.addr, "Counter").await?;
        let mut c = Peer::join(game.addr, "Visitor").await?;
        for item in [365, 35] {
            let drop = c.spawned_item((item, 1, 0)).await?;
            assert_eq!(b.spawned_item((item, 1, 0)).await?.0, drop.0);
            c.travel(drop.1.map(|x| f64::from(x) / 32.), false).await?;
            let collector = c.entity;
            for p in [&mut b, &mut c] {
                p.collected(drop.0, collector).await?;
            }
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn skeleton_shoots_a_survival_player_and_burns_in_daylight() -> Result<()> {
    timeout(Duration::from_secs(36), async {
        let dir = tempfile::tempdir()?;
        let mut kit = PlayerState::empty();
        kit.slots[36] = Some(Item::new(383, 1, 51));
        kit.life.food = 17;
        survival::fixture(dir.path(), vec![("walker", kit)])?;
        let game = Running::with_operators(dir.path(), &["Walker"]).await?;
        let mut a = Peer::join(game.addr, "Walker").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        b.travel([-6.5, 4., 8.5], false).await?;
        a.chat("/time set 15500").await?;
        a.fence().await?;
        tokio::time::sleep(Duration::from_millis(3100)).await;
        a.travel([16.5, 4., 8.5], false).await?;
        a.use_face(11, 3, 8, 1).await?;
        let m = a.mob().await?;
        assert_eq!((m.kind, b.mob().await?.id), (51, m.id));
        let o = a.object(60, m.id).await?;
        assert_eq!(b.object(60, m.id).await?, o);
        assert!(o.motion.unwrap()[0] > 10000);
        assert_eq!(a.health().await?.0, 17);
        b.status(a.entity, 2).await?;
        a.chat("/time set 6000").await?;
        a.travel([34.5, 4., 8.5], false).await?;
        b.travel([-15.5, 4., 8.5], false).await?;
        for p in [&mut a, &mut b] {
            p.field(m.id, 0, 1).await?;
            p.status(m.id, 2).await?;
        }
        let mut c = Peer::join(game.addr, "Visitor").await?;
        let seen = c.mob().await?;
        assert_eq!((seen.id, seen.meta[&0]), (m.id, 1));
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        let seen = b.mob().await?;
        assert_eq!((seen.kind, seen.meta[&0]), (51, 1));
        b.status(seen.id, 2).await?;
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn creeper_defuses_then_explodes_and_both_peers_return_to_the_crater() -> Result<()> {
    timeout(Duration::from_secs(22), async {
        let dir = tempfile::tempdir()?;
        let mut kit = PlayerState::empty();
        kit.slots[36] = Some(Item::new(383, 1, 50));
        survival::fixture(dir.path(), vec![("walker", kit)])?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Walker").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        b.travel([-5.5, 4., 8.5], false).await?;
        b.fence().await?;
        tokio::time::sleep(Duration::from_millis(3150)).await;
        a.use_face(10, 3, 8, 1).await?;
        let m = a.mob().await?;
        assert_eq!((m.kind, b.mob().await?.id), (50, m.id));
        a.field(m.id, 16, 1).await?;
        b.field(m.id, 16, 1).await?;
        a.travel([23.5, 4., 8.5], false).await?;
        b.field(m.id, 16, -1).await?;
        a.field(m.id, 16, -1).await?;
        tokio::time::sleep(Duration::from_millis(750)).await;
        a.fence().await?;
        let creeper = a.movement[&m.id].map(|n| f64::from(n) / 32.);
        a.travel(creeper, false).await?;
        b.field(m.id, 16, 1).await?;
        let blast = b.blast().await?;
        assert_eq!(a.blast().await?, blast);
        assert_eq!(blast.radius, 3.);
        assert!(blast.cells.len() > 30);
        let x = blast.center[0].floor() as i32;
        let z = blast.center[2].floor() as i32;
        for p in [&mut a, &mut b] {
            p.expect_change([x, 3, z], 0, 0).await?;
            p.fence().await?;
        }
        // Terrain broadcast and a chat fence can precede the victim's queued damage.
        // Wait for the health update itself, then check the independent death observer.
        while a.vitals.is_none_or(|v| v.0 != 0) {
            a.health().await?;
        }
        assert_eq!(a.vitals.unwrap().0, 0);
        b.status(a.entity, 3).await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        for name in ["Watcher", "Visitor"] {
            let p = Peer::join(game.addr, name).await?;
            assert_eq!((p.at(x, 3, z).id, p.at(x, 0, z).id), (0, 7));
        }
        game.stop().await
    })
    .await?
}

pub(super) async fn prepare_encounter(
    dir: &Path,
    kind: u8,
    difficulty: u8,
    fireproof: bool,
) -> Result<(Running, Peer, Peer)> {
    prepare_equipped_encounter(dir, kind, difficulty, fireproof, PlayerState::empty()).await
}

pub(super) async fn prepare_equipped_encounter(
    dir: &Path,
    kind: u8,
    difficulty: u8,
    fireproof: bool,
    mut kit: PlayerState,
) -> Result<(Running, Peer, Peer)> {
    kit.slots[36] = Some(Item::new(383, 1, i16::from(kind)));
    kit.life.food = 17;
    if fireproof {
        kit.slots[37] = Some(Item::new(373, 1, 8195));
    }
    survival::fixture(dir, vec![("walker", kit)])?;
    let mut cfg: Config = toml::from_str(include_str!("../../server.example.toml"))?;
    cfg.world = dir.to_owned();
    cfg.operators = vec!["Walker".into()];
    cfg.view_distance = 2;
    cfg.spawn_protection = 0;
    cfg.spawn_animals = false;
    cfg.spawn_monsters = false;
    cfg.difficulty = difficulty;
    let game = Running::listen(cfg).await?;
    let mut a = Peer::join(game.addr, "Walker").await?;
    let mut b = Peer::join(game.addr, "Watcher").await?;
    b.travel([-6.5, 4., 8.5], false).await?;
    b.fence().await?;
    a.chat("/time set 15500").await?;
    a.fence().await?;
    if fireproof {
        environment::held(&mut a, 1, 373, 8195).await?;
        a.use_face(-1, 255, -1, 255).await?;
        a.active_potion(12).await?;
        b.field(a.entity, 8, 14981690).await?;
        environment::held(&mut a, 0, 383, i16::from(kind)).await?;
    }
    tokio::time::sleep(Duration::from_millis(3100)).await;
    Ok((game, a, b))
}

async fn hostile_encounter(
    kind: u8,
    retaliates: bool,
    projectile: Option<u8>,
    difficulty: u8,
    fireproof: bool,
) -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let dir = tempfile::tempdir()?;
        let (game, mut a, mut b) =
            prepare_encounter(dir.path(), kind, difficulty, fireproof).await?;
        a.use_face(11, 3, 8, 1).await?;
        let m = a.mob().await?;
        assert_eq!((m.kind, b.mob().await?.id), (kind, m.id));
        if kind == 56 {
            // A ghast launches four blocks ahead. Retreat beyond its muzzle.
            a.travel([-0.5, 4., 8.5], false).await?;
            for p in [&mut a, &mut b] {
                p.world_effect(1007, 0, Some([11, 4, 8])).await?;
                p.field(m.id, 16, 1).await?;
                p.world_effect(1008, 0, Some([11, 4, 8])).await?;
                p.field(m.id, 16, 0).await?;
            }
        }
        if retaliates {
            tokio::time::sleep(Duration::from_millis(1050)).await;
            a.fence().await?;
            assert_eq!(a.vitals.unwrap().0, 20, "neutral species {kind}");
            a.attack(m.id).await?;
            b.status(m.id, 2).await?;
        }
        if let Some(object) = projectile {
            let o = a.object(object, m.id).await?;
            assert_eq!(b.object(object, m.id).await?, o);
            assert_ne!(o.motion, Some([0; 3]));
            if kind == 56 {
                assert_eq!(o.pos, [240, 208, 272]);
            }
            if fireproof {
                for p in [&mut a, &mut b] {
                    p.wait_destroyed(o.id).await?;
                }
                tokio::time::sleep(Duration::from_millis(650)).await;
                a.fence().await?;
                b.fence().await?;
                assert_eq!(a.vitals.unwrap().0, 20);
                assert!(!b.statuses.contains(&(a.entity, 2)));
                assert_eq!(b.fields[&a.entity][&0] & 1, 0);
                return game.stop().await;
            }
        }
        let hp = a.health().await?.0;
        assert!(hp < 20, "species {kind}");
        if kind == 61 {
            assert_eq!(hp, [20, 17, 15, 13][difficulty as usize]);
            b.field_matches(a.entity, 0, |v| v & 1 != 0).await?;
        }
        b.status(a.entity, if hp == 0 { 3 } else { 2 }).await?;
        eprintln!("species {kind}, victim health {hp}, observer confirmed");
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn hostile_spiders_and_silverfish_hunt_a_player() -> Result<()> {
    for kind in [52, 59, 60] {
        hostile_encounter(kind, false, None, 1, false).await?;
    }
    Ok(())
}
#[tokio::test]
async fn wolves_and_pigmen_retaliate_after_a_hit() -> Result<()> {
    for kind in [95, 57] {
        hostile_encounter(kind, true, None, 1, false).await?;
    }
    Ok(())
}
#[tokio::test]
async fn nether_mobs_shoot_distinct_fireballs() -> Result<()> {
    for (kind, obj) in [(61, 64), (56, 63)] {
        hostile_encounter(kind, false, Some(obj), 1, false).await?;
    }
    Ok(())
}

#[tokio::test]
async fn blaze_volley_follows_difficulty_unless_the_player_drinks_fire_resistance() -> Result<()> {
    for (difficulty, fireproof) in [(2, false), (3, false), (2, true)] {
        hostile_encounter(61, false, Some(64), difficulty, fireproof).await?;
    }
    Ok(())
}

#[tokio::test]
async fn blaze_melee_hits_at_three_difficulties_without_fire() -> Result<()> {
    for (difficulty, damage) in [(1, 4), (2, 6), (3, 9)] {
        timeout(Duration::from_secs(15), async {
            let dir = tempfile::tempdir()?;
            let (game, mut a, mut b) = prepare_encounter(dir.path(), 61, difficulty, false).await?;
            a.travel([10.25, 4., 8.5], false).await?;
            a.use_face(11, 3, 8, 1).await?;
            let m = a.mob().await?;
            assert_eq!((m.kind, m.id), (61, b.mob().await?.id));
            assert_eq!(m.meta[&16], 0);
            for n in 1..=2 {
                // A melee hit can arrive before the first mob snapshot.
                if a.vitals.unwrap().0 == 20 - (n - 1) * damage {
                    a.health().await?;
                }
                assert_eq!(a.vitals.unwrap().0, 20 - n * damage);
                b.status(a.entity, 2).await?;
            }
            b.fence().await?;
            assert!(b.objects.is_empty());
            assert!(
                b.fields
                    .get(&a.entity)
                    .and_then(|f| f.get(&0))
                    .is_none_or(|flags| flags & 1 == 0)
            );
            game.stop().await
        })
        .await??;
    }
    Ok(())
}

#[tokio::test]
async fn blaze_charge_waits_for_melee_then_resumes_its_volley_and_cools_down() -> Result<()> {
    timeout(Duration::from_secs(28), async {
        let dir = tempfile::tempdir()?;
        let (game, mut a, mut b) = prepare_encounter(dir.path(), 61, 2, true).await?;
        a.use_face(11, 3, 8, 1).await?;
        let m = a.mob().await?;
        assert_eq!((m.kind, m.id), (61, b.mob().await?.id));
        a.field(m.id, 16, 1).await?;
        b.field(m.id, 16, 1).await?;
        a.travel([10.25, 4., 8.5], false).await?;
        a.fence().await?;
        // Stepping close during the charge does not grant an immediate attack.
        tokio::time::sleep(Duration::from_millis(1250)).await;
        a.fence().await?;
        assert_eq!(a.vitals.unwrap().0, 20);
        assert_eq!(a.health().await?.0, 14);
        b.status(a.entity, 2).await?;
        assert!(b.objects.is_empty());
        a.travel([7.5, 4., 8.5], false).await?;
        a.fence().await?;
        for p in [&mut a, &mut b] {
            p.field(m.id, 16, 0).await?;
            assert_eq!(p.objects.len(), 3);
            assert!(p.objects.iter().all(|o| o.kind == 64 && o.owner == m.id));
        }
        assert_eq!(a.objects, b.objects);
        assert_eq!(a.vitals.unwrap().0, 14);
        a.travel([10.25, 4., 8.5], false).await?;
        tokio::time::sleep(Duration::from_secs(2)).await;
        a.fence().await?;
        assert_eq!(a.vitals.unwrap().0, 14);
        assert_eq!(a.health().await?.0, 8);
        b.status(a.entity, 2).await?;
        assert_eq!(b.objects.len(), 3);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn restart_mid_charge_shows_the_charged_blaze_and_one_complete_volley() -> Result<()> {
    timeout(Duration::from_secs(23), async {
        let dir = tempfile::tempdir()?;
        let (game, mut a, mut b) = prepare_encounter(dir.path(), 61, 1, true).await?;
        a.use_face(11, 3, 8, 1).await?;
        let id = a.mob().await?.id;
        assert_eq!(b.mob().await?.id, id);
        a.field(id, 16, 1).await?;
        b.field(id, 16, 1).await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Walker").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        let m = a.mob().await?;
        let seen = b.mob().await?;
        assert_eq!(
            (m.kind, m.id, m.meta[&16], seen.meta[&16]),
            (61, seen.id, 1, 1)
        );
        for p in [&mut a, &mut b] {
            p.field(m.id, 16, 0).await?;
            assert_eq!(p.objects.len(), 3);
            assert!(p.objects.iter().all(|o| o.kind == 64 && o.owner == m.id));
        }
        assert_eq!(a.objects, b.objects);
        assert_eq!(a.vitals.unwrap().0, 20);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn previous_blaze_saves_resume_only_the_remaining_fireballs() -> Result<()> {
    use fastnbt::Value;
    for fired in 0..=2 {
        timeout(Duration::from_secs(14), async {
            let dir = tempfile::tempdir()?;
            let blaze = native_mob(
                "Blaze",
                [11.5, 4., 8.5],
                &[
                    ("AttackTime", Value::Short(20)),
                    ("KousakaBurst", Value::Byte(fired)),
                ],
            );
            seed_entities(dir.path(), vec![blaze])?;
            let game =
                Running::configured(dir.path(), &[], Some(crate::config::Mode::Survival)).await?;
            let mut a = Peer::join(game.addr, "Walker").await?;
            let mut b = Peer::join(game.addr, "Watcher").await?;
            let m = a.mob().await?;
            assert_eq!(b.mob().await?.id, m.id);
            assert_eq!(m.meta[&16], i32::from(fired != 0));
            for p in [&mut a, &mut b] {
                p.field(m.id, 16, 1).await?;
                p.field(m.id, 16, 0).await?;
                assert_eq!(p.objects.len(), 3 - fired as usize);
            }
            assert_eq!(a.objects, b.objects);
            game.stop().await
        })
        .await??;
    }
    Ok(())
}

#[tokio::test]
async fn two_players_observe_successive_ghast_charges_and_launches() -> Result<()> {
    timeout(Duration::from_secs(19), async {
        let dir = tempfile::tempdir()?;
        let (game, mut a, mut b) = prepare_encounter(dir.path(), 56, 1, false).await?;
        a.use_face(11, 3, 8, 1).await?;
        let id = a.mob().await?.id;
        assert_eq!(b.mob().await?.id, id);
        b.travel([7.5, 4., 14.5], false).await?;
        // Walker stays inside the launch distance while Watcher stands aside.
        for cycle in 1..=2 {
            for p in [&mut a, &mut b] {
                p.field(id, 16, 1).await?;
                p.field(id, 16, 0).await?;
                p.fence().await?;
                assert_eq!(p.objects.len(), cycle);
                let shot = &p.objects[cycle - 1];
                assert_eq!((shot.owner, shot.kind, shot.pos), (id, 63, [240, 208, 272]));
                assert_eq!(
                    p.effects
                        .iter()
                        .filter(|(k, _, _)| *k == 1007 || *k == 1008)
                        .map(|(k, _, _)| *k)
                        .collect::<Vec<_>>(),
                    [1007, 1008].repeat(cycle)
                );
            }
            assert_eq!(a.objects, b.objects);
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn build_both_golems_then_watch_them_defend_against_a_zombie() -> Result<()> {
    timeout(Duration::from_secs(25), async {
        let dir = tempfile::tempdir()?;
        let game = Running::with_operators(dir.path(), &["Keeper"]).await?;
        let mut a = Peer::join(game.addr, "Keeper").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        a.chat("/time set 15500").await?;
        a.fence().await?;
        for (x, material, kind) in [(13, 80, 97), (16, 42, 99)] {
            a.travel([f64::from(x) + 0.5, 4., 6.5], false).await?;
            a.select(material, 0).await?;
            for y in [3, 4] {
                a.use_face(x, y, 9, 1).await?;
                a.expect_change([x, i32::from(y) + 1, 9], material as u8, 0)
                    .await?;
            }
            if kind == 99 {
                for (face, offset) in [(4, -1), (5, 1)] {
                    a.use_face(x, 5, 9, face).await?;
                    a.expect_change([x + offset, 5, 9], 42, 0).await?;
                }
            }
            a.select(86, 0).await?;
            a.use_face(x, 5, 9, 1).await?;
            let mob = a.mob().await?;
            assert_eq!((mob.kind, b.mob().await?.id), (kind, mob.id));
            assert_eq!(mob.pos, [x * 32 + 16, 129, 9 * 32 + 16]);
            if kind == 99 {
                assert_eq!(mob.meta[&16], 1);
            }
            for p in [&mut a, &mut b] {
                p.expect_change([x, 4, 9], 0, 0).await?;
            }
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Keeper").await?;
        let mut b = Peer::join(game.addr, "Visitor").await?;
        let mut defenders = Vec::new();
        for _ in 0..2 {
            defenders.push(a.mob().await?);
            b.mob().await?;
        }
        assert!(defenders.iter().any(|m| m.kind == 97));
        assert_eq!(a.at(15, 5, 9).id, 0);
        a.select(383, 54).await?;
        a.use_face(17, 3, 9, 1).await?;
        let zombie = a.mob().await?;
        assert_eq!(b.mob().await?.id, zombie.id);
        assert_eq!(a.object(61, 0).await?, b.object(61, 0).await?);
        for p in [&mut a, &mut b] {
            p.status(zombie.id, 2).await?;
            p.status(zombie.id, 3).await?;
        }
        game.stop().await
    })
    .await?
}

/// Seed only the initial native Entities list in this test's disposable Anvil file.
pub(super) fn seed_entities(dir: &Path, entities: Vec<fastnbt::Value>) -> Result<()> {
    seed_column_entities(dir, (0, 0), entities)
}
pub(super) fn seed_column_entities(
    dir: &Path,
    (x, z): (i32, i32),
    entities: Vec<fastnbt::Value>,
) -> Result<()> {
    let col = (x.rem_euclid(32) as usize, z.rem_euclid(32) as usize);
    use fastnbt::Value;
    let world = crate::world::World::open_mode(dir, Some(crate::config::Mode::Creative))?;
    drop(world);
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(dir.join(format!(
            "region/r.{}.{}.mca",
            x.div_euclid(32),
            z.div_euclid(32)
        )))?;
    let mut region = fastanvil::Region::from_stream(file)?;
    let mut root: Value = fastnbt::from_bytes(&region.read_chunk(col.0, col.1)?.unwrap())?;
    let Value::Compound(root_tag) = &mut root else {
        unreachable!()
    };
    let Some(Value::Compound(level)) = root_tag.get_mut("Level") else {
        unreachable!()
    };
    level.insert("Entities".into(), Value::List(entities));
    region.write_chunk(col.0, col.1, &fastnbt::to_bytes(&root)?)?;
    Ok(())
}
pub(super) fn native_mob(
    name: &str,
    pos: [f64; 3],
    fields: &[(&str, fastnbt::Value)],
) -> fastnbt::Value {
    use fastnbt::Value;
    let mut t = std::collections::HashMap::from([
        ("id".into(), Value::String(name.into())),
        ("Pos".into(), Value::List(pos.map(Value::Double).to_vec())),
    ]);
    t.extend(fields.iter().map(|(key, v)| (key.to_string(), v.clone())));
    Value::Compound(t)
}

#[tokio::test]
async fn imported_colored_sheep_laying_chicken_and_dividing_slime() -> Result<()> {
    use fastnbt::Value;
    timeout(Duration::from_secs(18), async {
        let dir = tempfile::tempdir()?;
        seed_entities(
            dir.path(),
            vec![
                native_mob(
                    "Sheep",
                    [11.5, 4., 7.5],
                    &[("Color", Value::Byte(9)), ("Health", Value::Short(1))],
                ),
                native_mob(
                    "Chicken",
                    [7.5, 4., 12.5],
                    &[("EggLayTime", Value::Int(30))],
                ),
                native_mob(
                    "Slime",
                    [13.5, 4., 12.5],
                    &[("Size", Value::Int(1)), ("Health", Value::Short(1))],
                ),
            ],
        )?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Keeper").await?;
        let mut b = Peer::join(game.addr, "Visitor").await?;
        let mut mobs = Vec::new();
        for _ in 0..3 {
            mobs.push(a.mob().await?);
            b.mob().await?;
        }
        let sheep = mobs.iter().find(|m| m.kind == 91).unwrap();
        assert_eq!(sheep.meta[&16], 9);
        a.select(276, 0).await?;
        a.attack(sheep.id).await?;
        b.status(sheep.id, 3).await?;
        assert_eq!(
            a.spawned_item((35, 1, 9)).await?.0,
            b.spawned_item((35, 1, 9)).await?.0
        );
        let slime = mobs.iter().find(|m| m.kind == 55).unwrap();
        assert_eq!(slime.meta[&16], 2);
        b.mob_position(slime.id, |p| p[1] > 128).await?;
        b.fence().await?;
        let [x, y, z] = b.movement[&slime.id].map(|n| f64::from(n) / 32.);
        a.travel([x - 1., y, z], false).await?;
        a.attack(slime.id).await?;
        b.status(slime.id, 3).await?;
        for _ in 0..2 {
            let child = a.mob().await?;
            let seen = b.mob().await?;
            assert_eq!(
                (child.kind, child.meta[&16], seen.kind, seen.meta[&16]),
                (55, 1, 55, 1)
            );
        }
        let egg = a.spawned_item((344, 1, 0)).await?;
        assert_eq!(b.spawned_item((344, 1, 0)).await?.0, egg.0);
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut c = Peer::join(game.addr, "Visitor").await?;
        c.spawned_item((344, 1, 0)).await?;
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn roofed_zombie_is_protected_until_players_remove_the_roof() -> Result<()> {
    timeout(Duration::from_secs(24), async {
        let dir = tempfile::tempdir()?;
        let game = Running::with_operators(dir.path(), &["Keeper"]).await?;
        let mut a = Peer::join(game.addr, "Keeper").await?;
        let mut b = Peer::join(game.addr, "Observer").await?;
        a.chat("/time set 15500").await?;
        a.fence().await?;
        a.select(1, 0).await?;
        // A two-block-high pen leaves the occupant under one roof cell.
        for (x, z) in [(10, 8), (12, 8), (11, 7), (11, 9)] {
            for y in [3, 4] {
                a.use_face(x, y, z, 1).await?;
                a.expect_change([x, i32::from(y) + 1, z], 1, 0).await?;
            }
        }
        a.use_face(10, 5, 8, 1).await?;
        a.expect_change([10, 6, 8], 1, 0).await?;
        a.use_face(10, 6, 8, 5).await?;
        a.expect_change([11, 6, 8], 1, 0).await?;
        a.select(383, 54).await?;
        a.use_face(11, 3, 8, 1).await?;
        let zombie = a.mob().await?;
        assert_eq!(b.mob().await?.id, zombie.id);
        a.chat("/time set 6000").await?;
        a.fence().await?;
        tokio::time::sleep(Duration::from_millis(2100)).await;
        for p in [&mut a, &mut b] {
            p.fence().await?;
            assert_eq!(p.fields[&zombie.id][&0], 0);
        }
        a.dig(11, 6, 8).await?;
        for p in [&mut a, &mut b] {
            p.field(zombie.id, 0, 1).await?;
            p.status(zombie.id, 2).await?;
        }
        a.select(9, 0).await?;
        a.use_face(11, 3, 8, 1).await?;
        for p in [&mut a, &mut b] {
            p.expect_change([11, 4, 8], 9, 0).await?;
            p.field(zombie.id, 0, 0).await?;
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn wild_ocelot_flees_then_follows_fish_and_villager_escapes_zombie() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        let game = Running::with_operators(dir.path(), &["Keeper"]).await?;
        let mut a = Peer::join(game.addr, "Keeper").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        a.chat("/time set 15500").await?;
        b.travel([-5.5, 4., 8.5], false).await?;
        a.fence().await?;
        for (kind, x) in [(98, 11), (120, 12)] {
            a.select(383, kind).await?;
            a.use_face(x, 3, 8, 1).await?;
            let m = a.mob().await?;
            assert_eq!((m.kind, b.mob().await?.id), (kind as u8, m.id));
            if kind == 98 {
                for p in [&mut a, &mut b] {
                    p.east_of(m.id, 14 * 32).await?;
                }
                a.select(349, 0).await?;
                for p in [&mut a, &mut b] {
                    p.mob_position(m.id, |pos| pos[0] < 13 * 32).await?;
                }
            } else if kind == 120 {
                // Place the zombie on its west side and watch the villager run east.
                a.select(383, 54).await?;
                a.use_face(10, 3, 8, 1).await?;
                let z = a.mob().await?;
                assert_eq!((z.kind, b.mob().await?.id), (54, z.id));
                for p in [&mut a, &mut b] {
                    p.east_of(m.id, 15 * 32).await?;
                }
                break;
            }
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn squid_moves_through_water_and_mooshroom_follows_wheat() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Keeper").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        a.travel([12.5, 4., 9.5], false).await?;
        // Dig a pool so the adjacent pasture stays dry as the water flows.
        for x in 10..=14 {
            for z in 8..=12 {
                a.dig(x, 3, z).await?;
                b.expect_change([x, 3, z], 0, 0).await?;
            }
        }
        a.select(9, 0).await?;
        for x in 10..=14 {
            for z in 8..=12 {
                a.use_face(x, 2, z, 1).await?;
                // Intermediate, same-ID flowing levels can already be queued for this cell.
                while a.change_at([x, 3, z], 9).await? != 0 {}
            }
        }
        a.select(383, 94).await?;
        a.use_face(12, 2, 10, 1).await?;
        let squid = a.mob().await?;
        assert_eq!(b.mob().await?.id, squid.id);
        for p in [&mut a, &mut b] {
            let pos = p
                .mob_position(squid.id, |pos| {
                    pos[0].abs_diff(squid.pos[0]) + pos[2].abs_diff(squid.pos[2]) > 16
                })
                .await?;
            assert!(matches!(
                p.at(pos[0].div_euclid(32), 3, pos[2].div_euclid(32)).id,
                8 | 9
            ));
        }
        a.select(20, 0).await?;
        a.use_face(14, 2, 8, 1).await?;
        b.expect_change([14, 3, 8], 20, 0).await?;
        a.travel([15.5, 4., 6.5], false).await?;
        a.select(383, 96).await?;
        a.use_face(16, 3, 6, 1).await?;
        let cow = a.mob().await?;
        assert_eq!(b.mob().await?.id, cow.id);
        a.travel([22.5, 4., 6.5], false).await?;
        a.select(296, 0).await?;
        for p in [&mut a, &mut b] {
            p.east_of(cow.id, 19 * 32).await?;
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn enderman_escapes_water_and_pursues_a_player_who_looks_at_it() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let dir = tempfile::tempdir()?;
        let game = Running::with_operators(dir.path(), &["Keeper"]).await?;
        let mut a = Peer::join(game.addr, "Keeper").await?;
        let mut b = Peer::join(game.addr, "Observer").await?;
        a.chat("/time set 15500").await?;
        a.fence().await?;
        a.select(9, 0).await?;
        a.use_face(10, 3, 8, 1).await?;
        a.expect_change([10, 4, 8], 9, 0).await?;
        a.select(383, 58).await?;
        a.use_face(10, 3, 8, 1).await?;
        let m = a.mob().await?;
        assert_eq!(b.mob().await?.id, m.id);
        let moved = |pos: [i32; 3]| pos[0].abs_diff(336) + pos[2].abs_diff(272) > 80;
        for p in [&mut a, &mut b] {
            p.mob_position(m.id, moved).await?;
        }
        // Drain the source before testing pursuit. A flowing sheet can otherwise sweep
        // across the randomly chosen escape point or separate Keeper from the mob.
        a.select(325, 0).await?;
        a.travel([9.5, 4., 8.5], false).await?;
        let mut aim = vec![0x0c];
        aim.extend((-90_f32).to_be_bytes());
        aim.extend(40_f32.to_be_bytes());
        aim.push(1);
        a.socket.write_all(&aim).await?;
        a.use_face(-1, 255, -1, 255).await?;
        b.expect_change([10, 4, 8], 0, 0).await?;
        game.stop().await?;
        let game =
            Running::configured(dir.path(), &[], Some(crate::config::Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Keeper").await?;
        let mut b = Peer::join(game.addr, "Observer").await?;
        let m = a.mob().await?;
        let [x, _, z] = m.pos.map(|v| f64::from(v) / 32.);
        b.travel([-5.5, 4., 8.5], false).await?;
        let stand_z = if z >= 8.5 { z + 5. } else { z - 5. };
        a.travel([x, 4., stand_z], false).await?;
        tokio::time::sleep(Duration::from_millis(3100)).await;
        a.fence().await?;
        let mpos = a.movement[&m.id].map(|v| f64::from(v) / 32.);
        let dx = mpos[0] - a.pos[0];
        let dz = mpos[2] - a.pos[2];
        let yaw = (-dx.atan2(dz)).to_degrees() as f32;
        let pitch = (-(mpos[1] + 2.55 - a.pos[1] - 1.62).atan2(dx.hypot(dz))).to_degrees() as f32;
        let mut look = vec![0x0c];
        look.extend(yaw.to_be_bytes());
        look.extend(pitch.to_be_bytes());
        look.push(1);
        a.socket.write_all(&look).await?;
        assert!(a.health().await?.0 < 20);
        b.status(a.entity, 2).await?;
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn imported_dragon_flies_and_magma_cube_hops_into_contact() -> Result<()> {
    use fastnbt::Value;
    for (name, kind, fields) in [
        ("EnderDragon", 63, vec![("Health", Value::Short(200))]),
        ("LavaSlime", 62, vec![("Size", Value::Int(1))]),
    ] {
        timeout(Duration::from_secs(17), async {
            let dir = tempfile::tempdir()?;
            let y = if kind == 63 { 8. } else { 4. };
            seed_entities(dir.path(), vec![native_mob(name, [14.5, y, 8.5], &fields)])?;
            let game =
                Running::configured(dir.path(), &[], Some(crate::config::Mode::Survival)).await?;
            let mut a = Peer::join(game.addr, "Walker").await?;
            let mut b = Peer::join(game.addr, "Observer").await?;
            b.travel([-5.5, 4., 8.5], false).await?;
            b.fence().await?;
            let m = a.mob().await?;
            assert_eq!((m.kind, b.mob().await?.id), (kind, m.id));
            if kind == 63 {
                assert_eq!(m.meta[&16], 200);
                for p in [&mut a, &mut b] {
                    p.mob_position(m.id, |v| v[0] < 14 * 32 && v[1] < 8 * 32)
                        .await?;
                }
            } else {
                assert_eq!(m.meta[&16], 2);
                for p in [&mut a, &mut b] {
                    p.mob_position(m.id, |v| v[1] > 4 * 32).await?;
                }
            }
            assert!(a.health().await?.0 < 20);
            b.status(a.entity, 2).await?;
            game.stop().await?;
            let game = Running::start(dir.path()).await?;
            let mut c = Peer::join(game.addr, "Visitor").await?;
            assert_eq!(c.mob().await?.kind, kind);
            game.stop().await
        })
        .await??;
    }
    Ok(())
}

#[tokio::test]
async fn cooked_chicken_and_empty_drops_from_a_sheared_sheep_and_chick() -> Result<()> {
    use fastnbt::Value;
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        let hp = ("Health", Value::Short(1));
        seed_entities(
            dir.path(),
            vec![
                native_mob(
                    "Chicken",
                    [10.5, 4., 7.5],
                    &[hp.clone(), ("Fire", Value::Short(100))],
                ),
                native_mob(
                    "Sheep",
                    [11.5, 4., 9.5],
                    &[
                        hp.clone(),
                        ("Sheared", Value::Byte(1)),
                        ("Color", Value::Byte(5)),
                    ],
                ),
                native_mob(
                    "Chicken",
                    [10.5, 4., 11.5],
                    &[hp, ("Age", Value::Int(-1200))],
                ),
            ],
        )?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Keeper").await?;
        let mut b = Peer::join(game.addr, "Observer").await?;
        let mut mobs = Vec::new();
        for _ in 0..3 {
            mobs.push(a.mob().await?);
            b.mob().await?;
        }
        let adult = mobs
            .iter()
            .find(|m| m.kind == 93 && m.meta[&12] == 0)
            .unwrap();
        a.attack(adult.id).await?;
        assert_eq!(
            a.spawned_item((366, 1, 0)).await?.0,
            b.spawned_item((366, 1, 0)).await?.0
        );
        for m in mobs.iter().filter(|m| m.id != adult.id) {
            if m.kind == 91 {
                assert_eq!(m.meta[&16], 21);
            }
            a.attack(m.id).await?;
            b.status(m.id, 3).await?;
        }
        tokio::time::sleep(Duration::from_millis(1200)).await;
        for peer in [&mut a, &mut b] {
            for item in [35, 365] {
                assert!(peer.observed_drops(item).await?.is_empty());
            }
        }
        game.stop().await
    })
    .await?
}

fn night_pursuit(dir: &Path, species: &str) -> Result<()> {
    use crate::{config::Mode, play::Pose, world::World};
    seed_entities(dir, vec![native_mob(species, [13.5, 4., 8.5], &[])])?;
    let mut world = World::open_mode(dir, Some(Mode::Survival))?;
    world.save_time(16000)?;
    for (name, pos) in [
        ("runner", [13.5, 4., -12.5]),
        ("spotter", [-6.5, 4., 8.5]),
        ("newcomer", [-7.5, 4., 10.5]),
    ] {
        world.save_player(
            name,
            &Pose {
                pos,
                look: [0., 0.],
            },
            &PlayerState::empty(),
        )?;
    }
    Ok(())
}

async fn moving_target(species: &str) -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let dir = tempfile::tempdir()?;
        night_pursuit(dir.path(), species)?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Runner").await?;
        let mut b = Peer::join(game.addr, "Spotter").await?;
        let m = a.mob().await?;
        assert_eq!(b.mob().await?.id, m.id);
        tokio::time::sleep(Duration::from_millis(3110)).await;
        a.fence().await?;
        let [x, _, z] = a.movement[&m.id].map(|n| f64::from(n) / 32.);
        a.travel([x, 4., z - 12.], false).await?;
        a.travel([x, 4., z - 4.], false).await?;
        eprintln!(
            "{species} {} at {x},4,{z}, Runner approached from the north",
            m.id
        );
        tokio::try_join!(a.head_toward(m.id, 128), b.head_toward(m.id, 128))?;
        if species != "Zombie" {
            let (first, second) = tokio::try_join!(
                a.mob_position(m.id, |p| p[1] >= 151),
                b.mob_position(m.id, |p| p[1] >= 151)
            )?;
            for p in [first, second] {
                assert!(
                    f64::from(p[2]) / 32. < z - 0.45,
                    "jump must advance toward target: {p:?}"
                );
            }
        }
        let pos = a.movement[&m.id].map(|n| f64::from(n) / 32.);
        a.travel([pos[0] + 7., 4., pos[2]], false).await?;
        tokio::try_join!(a.head_toward(m.id, 192), b.head_toward(m.id, 192))?;
        if species != "Zombie" {
            tokio::try_join!(
                a.mob_position(m.id, |p| p[1] == 128),
                b.mob_position(m.id, |p| p[1] == 128)
            )?;
        }
        // A fresh viewer must receive the current absolute head angle in its spawn snapshot.
        let mut c = Peer::join(game.addr, "Newcomer").await?;
        assert_eq!(c.mob().await?.id, m.id);
        assert!((c.heads[&m.id].wrapping_sub(192) as i8).unsigned_abs() < 32);
        assert!(a.health().await?.0 < 20);
        tokio::try_join!(b.status(a.entity, 2), c.status(a.entity, 2))?;
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn spider_leaps_and_tracks_a_sidestepping_runner() -> Result<()> {
    moving_target("Spider").await
}
#[tokio::test]
async fn cave_spider_leaps_and_tracks_a_sidestepping_runner() -> Result<()> {
    moving_target("CaveSpider").await
}
#[tokio::test]
async fn zombie_turns_its_head_as_a_runner_changes_direction() -> Result<()> {
    moving_target("Zombie").await
}

#[tokio::test]
async fn airborne_spider_finishes_the_same_jump_after_restart() -> Result<()> {
    timeout(Duration::from_secs(14), async {
        let dir = tempfile::tempdir()?;
        night_pursuit(dir.path(), "Spider")?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Runner").await?;
        let mut b = Peer::join(game.addr, "Spotter").await?;
        let mob = a.mob().await?;
        assert_eq!(b.mob().await?.id, mob.id);
        let start = mob.pos;
        let [x, _, z] = start.map(|n| f64::from(n) / 32.);
        a.travel([x, 4., z - 12.], false).await?;
        a.travel([x, 4., z - 4.], false).await?;
        let (p, q) = tokio::try_join!(
            a.mob_position(mob.id, |p| p[1] > 138),
            b.mob_position(mob.id, |p| p[1] > 138)
        )?;
        assert!(p[2] < start[2] && q[2] < start[2]);
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut b = Peer::join(game.addr, "Spotter").await?;
        let mut c = Peer::join(game.addr, "Newcomer").await?;
        let resumed = b.mob().await?;
        let later = c.mob().await?;
        assert_eq!(later.id, resumed.id);
        assert!(resumed.pos[1] > 128, "resumed at {:?}", resumed.pos);
        for (peer, start_y) in [(&mut b, resumed.pos[1]), (&mut c, later.pos[1])] {
            if start_y > 128 {
                assert_eq!(
                    peer.socket.read_u8().await?,
                    0x1c,
                    "motion immediately after airborne spawn"
                );
                peer.read_velocity().await?;
                let (id, velocity) = peer.velocities.pop().unwrap();
                assert!(
                    id == resumed.id && velocity[2] < 0,
                    "restored spider {id} motion {velocity:?}"
                );
            }
            let landed = peer.mob_position(resumed.id, |p| p[1] == 128).await?;
            assert!(landed[2] < start[2] - 2 * 32, "landed at {landed:?}");
        }
        game.stop().await
    })
    .await?
}

async fn observe_lunge(peer: &mut Peer, mob: i32) -> Result<()> {
    let mut airborne = Vec::new();
    let stopped = loop {
        let (packet, entity, pos) = peer.next_movement().await?;
        if entity != mob {
            continue;
        }
        let velocity = peer
            .velocities
            .iter()
            .rev()
            .find(|v| v.0 == mob)
            .map(|v| v.1);
        peer.velocities.clear();
        if pos[1] > 128 {
            assert!(matches!(packet, 0x1f | 0x21), "airborne packet {packet:#x}");
            let v = velocity.expect("spider velocity must precede its airborne correction");
            assert!(v[2] < 0, "lost forward motion {v:?}");
            airborne.push((pos, v));
        } else if !airborne.is_empty() {
            assert_eq!(pos[1], 128);
            break velocity == Some([0; 3]);
        }
    };
    eprintln!("Spider {mob} position and velocity through the jump {airborne:?}");
    assert!(airborne.len() >= 3 && airborne.iter().any(|(p, _)| p[1] >= 159));
    assert!(airborne.first().unwrap().1[1] > 0 && airborne.last().unwrap().1[1] < 0);
    assert!(airborne.windows(2).all(|pair| pair[1].1[1] < pair[0].1[1]));
    if !stopped {
        while peer.velocity(mob).await? != [0; 3] {}
    }
    Ok(())
}

#[tokio::test]
async fn both_players_receive_spider_velocity_through_takeoff_apex_and_landing() -> Result<()> {
    for species in ["Spider", "CaveSpider"] {
        timeout(Duration::from_secs(10), async {
            let dir = tempfile::tempdir()?;
            night_pursuit(dir.path(), species)?;
            let game = Running::start(dir.path()).await?;
            let mut a = Peer::join(game.addr, "Runner").await?;
            let mut b = Peer::join(game.addr, "Spotter").await?;
            let mob = a.mob().await?;
            assert_eq!(b.mob().await?.id, mob.id);
            let [x, _, z] = mob.pos.map(|n| f64::from(n) / 32.);
            a.travel([x, 4., z - 12.], false).await?;
            a.travel([x, 4., z - 4.], false).await?;
            tokio::try_join!(observe_lunge(&mut a, mob.id), observe_lunge(&mut b, mob.id))?;
            game.stop().await
        })
        .await??;
    }
    Ok(())
}

/// Sample the socket as the mob approaches. Each position must be reconstructible
/// from the particular spawn and relative packets delivered to this viewer.
async fn walk_samples(p: &mut Peer, mob: i32, axis: usize, direction: i32) -> Result<()> {
    let mut last = p.movement[&mob];
    let mut times = Vec::new();
    let mut trail = Vec::new();
    while times.len() < 9 {
        let (packet, id, pos) = p.next_movement().await?;
        if id != mob || (pos[axis] - last[axis]) * direction <= 0 {
            if id == mob {
                last = pos;
            }
            continue;
        }
        let distance = last[axis].abs_diff(pos[axis]);
        assert!(matches!(packet, 0x1f | 0x21), "walking packet {packet:#x}");
        assert!(distance <= 24 && pos[1] == 128, "walk {last:?} -> {pos:?}");
        last = pos;
        times.push(std::time::Instant::now());
        trail.push(pos);
    }
    let mut gaps: Vec<_> = times
        .windows(2)
        .map(|t| (t[1] - t[0]).as_millis())
        .collect();
    eprintln!("Walk entity {mob} route {trail:?}, intervals ms {gaps:?}");
    gaps.sort_unstable();
    assert!(
        (70..=250).contains(&gaps[gaps.len() / 2]),
        "cadence {gaps:?}"
    );
    Ok(())
}

#[tokio::test]
async fn a_walking_zombie_advances_in_small_relative_steps_for_both_players() -> Result<()> {
    timeout(Duration::from_secs(12), async {
        let dir = tempfile::tempdir()?;
        night_pursuit(dir.path(), "Zombie")?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Runner").await?;
        let mut b = Peer::join(game.addr, "Spotter").await?;
        let mob = a.mob().await?;
        assert_eq!(b.mob().await?.id, mob.id);
        a.travel([13.5, 4., -5.5], false).await?;
        tokio::try_join!(
            walk_samples(&mut a, mob.id, 2, -1),
            walk_samples(&mut b, mob.id, 2, -1)
        )?;
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn three_viewers_track_a_pig_across_a_chunk_edge_and_resume_at_its_saved_position()
-> Result<()> {
    timeout(Duration::from_secs(24), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Breeder").await?;
        let mut b = Peer::join(game.addr, "Spotter").await?;
        // Leave the wheat holder as the nearest player throughout the crossing.
        b.travel([14.5, 4., 20.5], false).await?;
        a.travel([14.5, 4., 8.5], false).await?;
        a.select(383, 90).await?;
        a.use_face(15, 3, 8, 1).await?;
        let pig = a.mob().await?;
        assert_eq!(b.mob().await?.id, pig.id);
        a.travel([7.5, 4., 8.5], false).await?;
        a.select(296, 0).await?;
        tokio::try_join!(
            walk_samples(&mut a, pig.id, 0, -1),
            walk_samples(&mut b, pig.id, 0, -1)
        )?;
        let mut c = Peer::join(game.addr, "Newcomer").await?;
        let later = c.mob().await?;
        assert_eq!(later.id, pig.id);
        assert!(later.pos[0] < pig.pos[0] - 32);
        c.travel([14.5, 4., 22.5], false).await?;
        a.travel([19.5, 4., 8.5], false).await?;
        tokio::try_join!(
            walk_samples(&mut a, pig.id, 0, 1),
            walk_samples(&mut b, pig.id, 0, 1),
            walk_samples(&mut c, pig.id, 0, 1)
        )?;
        let arrived = |p: [i32; 3]| p[0] >= 567 && p[1] == 128;
        let (p, q, r) = tokio::try_join!(
            a.mob_position(pig.id, arrived),
            b.mob_position(pig.id, arrived),
            c.mob_position(pig.id, arrived)
        )?;
        assert!(p[0].abs_diff(q[0]) <= 1 && p[0].abs_diff(r[0]) <= 1);
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Breeder").await?;
        let mut c = Peer::join(game.addr, "Newcomer").await?;
        for peer in [&mut a, &mut c] {
            let saved = peer.mob().await?;
            assert_eq!(saved.kind, 90);
            assert!(saved.pos[0].abs_diff(p[0]) <= 2 && saved.pos[1] == p[1]);
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn skeleton_arrow_damage_on_normal_and_hard_tracks_impact_speed() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        for (difficulty, expected) in [(2, 16), (3, 14)] {
            let dir = tempfile::tempdir()?;
            let mut kit = PlayerState::empty();
            kit.slots[36] = Some(Item::new(383, 1, 51));
            kit.life.food = 17;
            survival::fixture(dir.path(), vec![("walker", kit)])?;
            let mut cfg: Config = toml::from_str(include_str!("../../server.example.toml"))?;
            cfg.view_distance = 2;
            cfg.world = dir.path().to_owned();
            cfg.operators = vec!["Walker".into()];
            cfg.difficulty = difficulty;
            cfg.spawn_animals = false;
            cfg.spawn_monsters = false;
            let game = Running::listen(cfg).await?;
            let mut a = Peer::join(game.addr, "Walker").await?;
            let mut b = Peer::join(game.addr, "Observer").await?;
            b.travel([-6.5, 4., 8.5], false).await?;
            a.chat("/time set 15500").await?;
            a.fence().await?;
            tokio::time::sleep(Duration::from_millis(3150)).await;
            a.travel([16.5, 4., 8.5], false).await?;
            a.use_face(11, 3, 8, 1).await?;
            let archer = a.mob().await?;
            assert_eq!(b.mob().await?.id, archer.id);
            let shot = a.object(60, archer.id).await?;
            assert_eq!(b.object(60, archer.id).await?, shot);
            assert!(shot.motion.unwrap()[0] > 12000);
            assert_eq!(a.health().await?.0, expected);
            b.status(a.entity, 2).await?;
            game.stop().await?;
        }
        Ok::<_, anyhow::Error>(())
    })
    .await?
}

#[tokio::test]
async fn cave_spiders_wait_for_darkness_or_provocation() -> Result<()> {
    timeout(Duration::from_secs(30), async {
        for provoke in [false, true] {
            let dir = tempfile::tempdir()?;
            let mut kit = PlayerState::empty();
            kit.slots[36] = Some(Item::new(383, 1, 59));
            survival::fixture(dir.path(), vec![("walker", kit)])?;
            let game = Running::with_operators(dir.path(), &["Walker"]).await?;
            let mut a = Peer::join(game.addr, "Walker").await?;
            let mut b = Peer::join(game.addr, "Observer").await?;
            b.travel([-6.5, 4., 8.5], false).await?;
            b.fence().await?;
            a.chat("/time set 6000").await?;
            a.fence().await?;
            // Make sure spawn protection cannot hide an attack in daylight.
            tokio::time::sleep(Duration::from_millis(3100)).await;
            a.use_face(10, 3, 8, 1).await?;
            let spider = a.mob().await?;
            assert_eq!(spider.kind, 59);
            assert_eq!(b.mob().await?.id, spider.id);
            tokio::time::sleep(Duration::from_secs(2)).await;
            a.fence().await?;
            b.fence().await?;
            assert_eq!(a.vitals.unwrap().0, 20);
            assert!(!b.statuses.contains(&(a.entity, 2)));
            if provoke {
                a.attack(spider.id).await?;
                b.status(spider.id, 2).await?;
            } else {
                a.chat("/time set 15500").await?;
            }
            assert_eq!(a.health().await?.0, 18);
            b.status(a.entity, 2).await?;
            game.stop().await?;
        }
        Ok::<_, anyhow::Error>(())
    })
    .await?
}

#[tokio::test]
async fn two_keepers_see_snowballs_fired_each_second_after_a_pigman_arrives() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        seed_entities(
            dir.path(),
            vec![native_mob("SnowMan", [7.5, 4., 11.5], &[])],
        )?;
        {
            let mut w = crate::world::World::open(dir.path())?;
            let mut walls = Vec::new();
            for z in [5, 11] {
                for x in 6..=8 {
                    for dz in -1..=1 {
                        if x != 7 || dz != 0 {
                            walls.push((environment::p(x, 4, z + dz), 20, 0));
                        }
                        walls.push((environment::p(x, 6, z + dz), 1, 0));
                    }
                }
            }
            w.fixture_blocks(&walls)?;
            environment::supplies(&w, "keeper", [9.5, 4., 8.5], &[])?;
            environment::supplies(&w, "witness", [5.5, 4., 8.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Keeper").await?;
        let mut b = Peer::join(game.addr, "Witness").await?;
        let defender = a.mob().await?;
        assert_eq!((defender.kind, defender.id), (97, b.mob().await?.id));
        a.select(383, 50).await?;
        a.use_face(11, 3, 9, 1).await?;
        assert_eq!(a.mob().await?.id, b.mob().await?.id);
        tokio::time::sleep(Duration::from_millis(1200)).await;
        for p in [&mut a, &mut b] {
            p.fence().await?;
            assert!(!p.objects.iter().any(|o| o.kind == 61));
        }
        a.select(383, 57).await?;
        a.use_face(7, 3, 5, 1).await?;
        let target = a.mob().await?;
        assert_eq!((target.kind, target.id), (57, b.mob().await?.id));
        let start = std::time::Instant::now();
        for _ in 0..3 {
            let shot = b.object(61, 0).await?;
            assert_eq!(shot, a.object(61, 0).await?);
            assert!(shot.motion.is_none());
            let v = b.velocity(shot.id).await?;
            assert_eq!(v, a.velocity(shot.id).await?);
            assert!(v[2] < 0);
            for p in [&mut a, &mut b] {
                p.objects.retain(|o| o.id != shot.id);
            }
        }
        assert!((1.5..4.6).contains(&start.elapsed().as_secs_f32()));
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn keepers_watch_snowball_recoil_without_player_credit_and_an_enderman_dodge() -> Result<()> {
    use fastnbt::Value;
    for (kind, species, hp) in [
        (57, "PigZombie", 20),
        (61, "Blaze", 4),
        (58, "Enderman", 40),
    ] {
        timeout(Duration::from_secs(15), async {
            let dir = tempfile::tempdir()?;
            seed_entities(
                dir.path(),
                vec![native_mob(
                    species,
                    [7.5, 4., 8.5],
                    &[("Health", Value::Short(hp))],
                )],
            )?;
            {
                let w = crate::world::World::open(dir.path())?;
                environment::supplies(&w, "keeper", [9.5, 4., 10.5], &[])?;
                environment::supplies(&w, "witness", [5.5, 4., 10.5], &[])?;
            }
            let game = Running::start(dir.path()).await?;
            let mut a = Peer::join(game.addr, "Keeper").await?;
            let mut b = Peer::join(game.addr, "Witness").await?;
            let target = a.mob().await?;
            assert_eq!((target.kind, target.id), (kind, b.mob().await?.id));
            a.select(80, 0).await?;
            for y in [3, 4] {
                a.use_face(7, y, 11, 1).await?;
                a.expect_change([7, i32::from(y) + 1, 11], 80, 0).await?;
            }
            a.select(86, 0).await?;
            a.use_face(7, 5, 11, 1).await?;
            let defender = a.mob().await?;
            assert_eq!((defender.kind, defender.id), (97, b.mob().await?.id));
            let shot = a.object(61, 0).await?;
            assert_eq!(shot, b.object(61, 0).await?);
            assert_eq!(shot.pos, [234, 175, 368]);
            let v = a.velocity(shot.id).await?;
            assert_eq!(v, b.velocity(shot.id).await?);
            assert!(v[2] < -8000);
            for p in [&mut a, &mut b] {
                if kind == 58 {
                    p.mob_position(target.id, |pos| {
                        pos[0].abs_diff(240) + pos[2].abs_diff(272) > 80
                    })
                    .await?;
                    assert!(!p.statuses.contains(&(target.id, 2)));
                } else {
                    p.status(target.id, 2).await?;
                    let impulse = p.velocity(target.id).await?;
                    assert!(impulse[1] > 0 && impulse[2] < 0);
                }
            }
            if kind == 61 {
                for p in [&mut a, &mut b] {
                    p.status(target.id, 2).await?;
                    p.status(target.id, 3).await?;
                }
                tokio::time::sleep(Duration::from_millis(1200)).await;
                for p in [&mut a, &mut b] {
                    p.fence().await?;
                    assert!(p.orbs.is_empty());
                    assert!(p.observed_drops(369).await?.is_empty());
                }
            }
            game.stop().await?;
            if kind == 57 {
                assert_eq!(splash::saved_creatures(dir.path(), (0, 0))?[species].0, 20);
            }
            Ok::<_, anyhow::Error>(())
        })
        .await??;
    }
    Ok(())
}

#[tokio::test]
async fn two_keepers_observe_a_stationary_golem_fire_at_ten_blocks_but_not_eleven() -> Result<()> {
    timeout(Duration::from_secs(12), async {
        let dir = tempfile::tempdir()?;
        seed_entities(
            dir.path(),
            vec![native_mob("SnowMan", [7.5, 4., 13.5], &[])],
        )?;
        {
            let mut w = crate::world::World::open(dir.path())?;
            let mut walls = Vec::new();
            for (x, z) in [(7, 13), (7, 2), (13, 5)] {
                for dx in -1..=1 {
                    for dz in -1..=1 {
                        if dx != 0 || dz != 0 {
                            walls.push((environment::p(x + dx, 4, z + dz), 20, 0));
                        }
                        walls.push((environment::p(x + dx, 6, z + dz), 1, 0));
                    }
                }
            }
            w.fixture_blocks(&walls)?;
            environment::supplies(&w, "keeper", [11.5, 4., 3.5], &[])?;
            environment::supplies(&w, "witness", [7.5, 4., 8.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Keeper").await?;
        let mut b = Peer::join(game.addr, "Witness").await?;
        assert_eq!(a.mob().await?.id, b.mob().await?.id);
        a.select(383, 57).await?;
        a.use_face(7, 3, 2, 1).await?;
        assert_eq!(a.mob().await?.id, b.mob().await?.id);
        tokio::time::sleep(Duration::from_millis(1300)).await;
        for p in [&mut a, &mut b] {
            p.fence().await?;
            assert!(!p.objects.iter().any(|o| o.kind == 61));
        }
        a.use_face(13, 3, 5, 1).await?;
        assert_eq!(a.mob().await?.id, b.mob().await?.id);
        let shot = a.object(61, 0).await?;
        assert_eq!(shot, b.object(61, 0).await?);
        let v = a.velocity(shot.id).await?;
        assert_eq!(v, b.velocity(shot.id).await?);
        assert!(v[0] > 0 && v[2] < 0);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn keepers_see_the_struck_mob_answer_the_golem_without_player_credit() -> Result<()> {
    for (species, reply) in [
        ("Skeleton", Some(60)),
        ("PigZombie", None),
        ("Blaze", Some(64)),
        ("Zombie", None),
    ] {
        golem_response(species, reply, true).await?;
    }
    Ok(())
}

#[tokio::test]
async fn keepers_see_a_snowball_draw_a_melee_reply_from_short_mobs() -> Result<()> {
    for species in ["Spider", "CaveSpider", "Silverfish"] {
        golem_response(species, None, false).await?;
    }
    Ok(())
}

async fn golem_response(species: &str, reply: Option<u8>, check_death: bool) -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        let z = if species == "Silverfish" { 6.5 } else { 8.5 };
        seed_entities(dir.path(), vec![native_mob(species, [7.5, 4., z], &[])])?;
        {
            let mut w = crate::world::World::open(dir.path())?;
            w.save_time(16000)?;
            environment::supplies(&w, "keeper", [9.5, 4., 10.5], &[])?;
            environment::supplies(&w, "witness", [5.5, 4., 10.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Keeper").await?;
        let mut b = Peer::join(game.addr, "Witness").await?;
        let target = a.mob().await?;
        assert_eq!(target.id, b.mob().await?.id);
        a.select(80, 0).await?;
        for y in [3, 4] {
            a.use_face(7, y, 11, 1).await?;
            a.expect_change([7, i32::from(y) + 1, 11], 80, 0).await?;
        }
        for p in [&mut a, &mut b] {
            p.fence().await?;
            assert!(!p.objects.iter().any(|o| matches!(o.kind, 60 | 64)));
        }
        a.select(86, 0).await?;
        a.use_face(7, 5, 11, 1).await?;
        let defender = a.mob().await?;
        assert_eq!((defender.kind, defender.id), (97, b.mob().await?.id));
        assert_eq!(a.object(61, 0).await?, b.object(61, 0).await?);
        for p in [&mut a, &mut b] {
            p.status(target.id, 2).await?;
        }
        if let Some(kind) = reply {
            let shot = a.object(kind, target.id).await?;
            assert_eq!(shot, b.object(kind, target.id).await?);
            assert!(shot.motion.unwrap()[2] > 0);
        }
        if species != "Zombie" {
            for p in [&mut a, &mut b] {
                p.status(defender.id, 2).await?;
                if check_death {
                    p.status(defender.id, 3).await?;
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(1300)).await;
        for p in [&mut a, &mut b] {
            p.fence().await?;
            assert!(p.orbs.is_empty());
            if species == "Zombie" {
                assert!(!p.statuses.contains(&(defender.id, 2)));
                let pos = p.movement[&defender.id];
                assert_eq!(pos[1], 128);
                assert!(pos[2] < 11 * 32, "golem did not advance {pos:?}");
            }
        }
        game.stop().await?;
        let saved = splash::saved_creatures(dir.path(), (0, 0))?;
        assert!(saved.contains_key(species));
        if check_death {
            assert_eq!(saved.contains_key("SnowMan"), species == "Zombie");
        } else if let Some((health, _)) = saved.get("SnowMan") {
            assert!(*health < 4);
        }
        Ok::<_, anyhow::Error>(())
    })
    .await
    .unwrap_or_else(|_| panic!("timed out on {species}"))
}

#[tokio::test]
async fn a_skeleton_switches_from_a_survival_player_to_the_thrower_then_back() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let dir = tempfile::tempdir()?;
        seed_entities(
            dir.path(),
            vec![native_mob("SnowMan", [7.5, 4., 11.5], &[])],
        )?;
        {
            let mut w =
                crate::world::World::open_mode(dir.path(), Some(crate::config::Mode::Survival))?;
            w.save_time(16000)?;
            environment::supplies(&w, "keeper", [2.5, 4., 8.5], &[(383, 1, 51)])?;
            environment::supplies(&w, "witness", [1.5, 4., 10.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Keeper").await?;
        let mut b = Peer::join(game.addr, "Witness").await?;
        let defender = a.mob().await?;
        assert_eq!(defender.id, b.mob().await?.id);
        a.use_face(7, 3, 8, 1).await?;
        let archer = a.mob().await?;
        assert_eq!((archer.kind, archer.id), (51, b.mob().await?.id));
        for axis in [0, 2, 0] {
            let arrow = a.object(60, archer.id).await?;
            assert_eq!(arrow, b.object(60, archer.id).await?);
            let motion = arrow.motion.unwrap();
            assert!(
                if axis == 0 {
                    motion[0] < -5000
                } else {
                    motion[2] > 5000
                },
                "{motion:?}"
            );
            for p in [&mut a, &mut b] {
                p.objects.retain(|o| o.id != arrow.id);
                if axis == 2 {
                    p.status(defender.id, 2).await?;
                    p.status(defender.id, 3).await?;
                }
            }
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn iron_golem_swing_lifts_a_skeleton_and_preserves_the_fall_across_restart() -> Result<()> {
    for (seed, lethal) in [(31, false), (34, true)] {
        timeout(Duration::from_secs(20), async {
            let dir = tempfile::tempdir()?;
            {
                let mut w = crate::world::World::open_mode(
                    dir.path(),
                    Some(crate::config::Mode::Creative),
                )?;
                w.save_time(16000)?;
                environment::supplies(&w, "keeper", [10.5, 4., 9.5], &[])?;
                environment::supplies(&w, "visitor", [4.5, 4., 9.5], &[])?;
            }
            let game = Running::start(dir.path()).await?;
            let mut keeper = Peer::join(game.addr, "Keeper").await?;
            let mut visitor = Peer::join(game.addr, "Visitor").await?;
            keeper.select(42, 0).await?;
            for (y, face, x, placed_y) in [(3, 1, 7, 4), (4, 1, 7, 5), (5, 4, 6, 5), (5, 5, 8, 5)] {
                keeper.use_face(7, y, 11, face).await?;
                keeper.expect_change([x, placed_y, 11], 42, 0).await?;
            }
            keeper.select(86, 0).await?;
            keeper.use_face(7, 5, 11, 1).await?;
            let defender = keeper.mob().await?;
            assert_eq!((defender.kind, defender.id), (99, visitor.mob().await?.id));
            game.state.upgrade().unwrap().seed_pasture(seed);
            keeper.select(383, 51).await?;
            keeper.use_face(7, 3, 7, 1).await?;
            let skeleton = keeper.mob().await?;
            assert_eq!((skeleton.kind, skeleton.id), (51, visitor.mob().await?.id));
            for p in [&mut keeper, &mut visitor] {
                p.status(defender.id, 4).await?;
                p.status(skeleton.id, 2).await?;
                if lethal {
                    p.status(skeleton.id, 3).await?;
                }
                let v = p.velocity(skeleton.id).await?;
                assert_eq!(v[1], 5337);
                p.mob_position(skeleton.id, |pos| pos[1] >= 160).await?;
                assert!(p.movement[&defender.id][2] < 11 * 32);
            }
            if lethal {
                tokio::time::sleep(Duration::from_millis(1200)).await;
                for p in [&mut keeper, &mut visitor] {
                    p.fence().await?;
                    assert!(p.orbs.is_empty());
                }
            } else {
                assert_eq!(
                    keeper.object(60, skeleton.id).await?,
                    visitor.object(60, skeleton.id).await?
                );
            }
            game.stop().await?;
            let saved = splash::saved_creatures(dir.path(), (0, 0))?;
            if lethal {
                assert!(!saved.contains_key("Skeleton"));
            } else {
                assert_eq!(saved["Skeleton"].0, 13);
                let game = Running::start(dir.path()).await?;
                let mut a = Peer::join(game.addr, "Keeper").await?;
                let mut b = Peer::join(game.addr, "Visitor").await?;
                for p in [&mut a, &mut b] {
                    let first = p.mob().await?;
                    let second = p.mob().await?;
                    let target = if first.kind == 51 { first } else { second };
                    assert_eq!(target.kind, 51);
                    p.status(target.id, 2).await?;
                    p.mob_position(target.id, |pos| pos[1] == 128).await?;
                }
                game.stop().await?;
                assert_eq!(
                    splash::saved_creatures(dir.path(), (0, 0))?["Skeleton"].0,
                    12
                );
            }
            Ok::<_, anyhow::Error>(())
        })
        .await??;
    }
    Ok(())
}

#[tokio::test]
async fn a_low_roof_limits_the_iron_golems_throw_and_a_creeper_is_ignored() -> Result<()> {
    for (kind, name, hp) in [
        (57, "PigZombie", 14),
        (58, "Enderman", 33),
        (61, "Blaze", 13),
    ] {
        timeout(Duration::from_secs(12), async {
            let dir = tempfile::tempdir()?;
            seed_entities(
                dir.path(),
                vec![native_mob("VillagerGolem", [7.5, 4., 10.5], &[])],
            )?;
            {
                let mut w = crate::world::World::open(dir.path())?;
                w.save_time(16000)?;
                let roof = (4..=10)
                    .flat_map(|x| (2..=13).map(move |z| (environment::p(x, 7, z), 1, 0)))
                    .collect::<Vec<_>>();
                w.fixture_blocks(&roof)?;
                environment::supplies(&w, "keeper", [10.5, 4., 9.5], &[])?;
                environment::supplies(&w, "visitor", [4.5, 4., 9.5], &[])?;
            }
            let game = Running::start(dir.path()).await?;
            let mut a = Peer::join(game.addr, "Keeper").await?;
            let mut b = Peer::join(game.addr, "Visitor").await?;
            let guardian = a.mob().await?;
            assert_eq!((guardian.kind, guardian.id), (99, b.mob().await?.id));
            a.select(383, 50).await?;
            a.use_face(9, 3, 10, 1).await?;
            let creeper = a.mob().await?;
            assert_eq!(creeper.id, b.mob().await?.id);
            tokio::time::sleep(Duration::from_millis(800)).await;
            for p in [&mut a, &mut b] {
                p.fence().await?;
                assert!(!p.statuses.contains(&(guardian.id, 4)));
            }
            game.state.upgrade().unwrap().seed_pasture(31);
            a.select(383, kind).await?;
            a.use_face(7, 3, 7, 1).await?;
            let target = a.mob().await?;
            assert_eq!((target.kind, target.id), (kind as u8, b.mob().await?.id));
            for p in [&mut a, &mut b] {
                p.status(guardian.id, 4).await?;
                p.status(target.id, 2).await?;
                assert!(!p.statuses.contains(&(creeper.id, 2)));
            }
            tokio::time::sleep(Duration::from_millis(450)).await;
            for p in [&mut a, &mut b] {
                p.fence().await?;
                assert!(p.movement[&target.id][1] <= 167);
            }
            game.stop().await?;
            assert_eq!(splash::saved_creatures(dir.path(), (0, 0))?[name].0, hp);
            Ok::<_, anyhow::Error>(())
        })
        .await??;
    }
    Ok(())
}

#[tokio::test]
async fn only_an_unbuilt_iron_golem_swings_back_at_the_player_who_hit_it() -> Result<()> {
    use crate::config::Mode;
    for (mode, built) in [
        (Mode::Survival, false),
        (Mode::Creative, false),
        (Mode::Survival, true),
        (Mode::Creative, true),
    ] {
        timeout(Duration::from_secs(12), async {
            let dir = tempfile::tempdir()?;
            seed_entities(
                dir.path(),
                vec![native_mob(
                    "VillagerGolem",
                    [7.5, 4., 8.5],
                    &[("PlayerCreated", fastnbt::Value::Byte(i8::from(built)))],
                )],
            )?;
            {
                let mut w = crate::world::World::open_mode(dir.path(), Some(mode))?;
                let mut walls = Vec::new();
                for x in 5..=9 {
                    for z in 6..=10 {
                        if x == 5 || x == 9 || z == 6 || z == 10 {
                            for y in 4..=6 {
                                walls.push((environment::p(x, y, z), 1, 0));
                            }
                        }
                    }
                }
                w.fixture_blocks(&walls)?;
                environment::supplies(&w, "striker", [6.5, 4., 8.5], &[])?;
                environment::supplies(&w, "witness", [8.5, 4., 8.5], &[])?;
            }
            let game = Running::configured(dir.path(), &[], Some(mode)).await?;
            let mut a = Peer::join(game.addr, "Striker").await?;
            let mut b = Peer::join(game.addr, "Witness").await?;
            let guardian = a.mob().await?;
            assert_eq!((guardian.kind, guardian.id), (99, b.mob().await?.id));
            assert_eq!(guardian.meta[&16], i32::from(built));
            let vulnerable = matches!(mode, Mode::Survival) && !built;
            tokio::time::sleep(Duration::from_millis(if vulnerable { 3150 } else { 250 })).await;
            for p in [&mut a, &mut b] {
                p.fence().await?;
                assert!(!p.statuses.contains(&(guardian.id, 4)));
            }
            game.state.upgrade().unwrap().seed_pasture(31);
            a.attack(guardian.id).await?;
            for p in [&mut a, &mut b] {
                p.status(guardian.id, 2).await?;
                if !built {
                    p.status(guardian.id, 4).await?;
                }
            }
            if vulnerable {
                let v = a.velocity(a.entity).await?;
                assert_eq!(v, b.velocity(a.entity).await?);
                assert_eq!(v[1], 5337);
                b.status(a.entity, 2).await?;
            } else {
                tokio::time::sleep(Duration::from_millis(1200)).await;
            }
            for p in [&mut a, &mut b] {
                p.fence().await?;
                if built {
                    assert!(!p.statuses.contains(&(guardian.id, 4)));
                }
            }
            if matches!(mode, Mode::Creative) {
                assert!(a.vitals.is_none() && b.vitals.is_none());
            } else {
                assert_eq!(b.vitals.unwrap().0, 20);
                assert_eq!(a.vitals.unwrap().0, if vulnerable { 13 } else { 20 });
            }
            game.stop().await
        })
        .await??;
    }
    Ok(())
}
