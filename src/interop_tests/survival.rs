use super::*;
use crate::{
    config::Mode,
    inventory::{Item, PlayerState},
    play::Pose,
    world::World,
};

pub(super) fn fixture(dir: &Path, rows: Vec<(&str, PlayerState)>) -> Result<()> {
    let world = World::open_mode(dir, Some(Mode::Survival))?;
    for (name, state) in rows {
        world.save_player(
            name,
            &Pose {
                pos: [8.5, 4., 8.5],
                look: [0., 0.],
            },
            &state,
        )?;
    }
    Ok(())
}

pub(super) async fn fall_onto(peer: &mut Peer, floor: f64) -> Result<()> {
    let [x, mut y, z] = peer.pos;
    let mut velocity = 0.;
    while y > floor {
        velocity = (velocity - 0.08) * 0.98;
        y = (y + velocity).max(floor);
        peer.step([x, y, z], y == floor).await?;
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    Ok(())
}

#[tokio::test]
async fn multiplayer_combat_drops_loot_and_respawns_with_the_reference_vitals() -> Result<()> {
    timeout(Duration::from_secs(30), async {
        let dir = tempfile::tempdir()?;
        let mut attacker = PlayerState::empty();
        attacker.slots[37] = Some(Item::new(276, 1, 0));
        let mut defender = PlayerState::empty();
        defender.slots[36] = Some(Item::new(264, 1, 0));
        fixture(
            dir.path(),
            vec![("fighter", attacker), ("defender", defender)],
        )?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Fighter").await?;
        let mut b = Peer::join(game.addr, "Defender").await?;
        let mut w = Peer::join(game.addr, "Referee").await?;
        w.travel([16.5, 4., 8.5], false).await?;
        let target = b.entity;
        tokio::time::sleep(Duration::from_millis(3150)).await;
        a.attack(target).await?;
        assert_eq!(b.health().await?.0, 19);
        w.status(target, 2).await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Fighter").await?;
        let mut b = Peer::join(game.addr, "Defender").await?;
        let mut w = Peer::join(game.addr, "Referee").await?;
        assert_eq!(b.vitals.unwrap().0, 19);
        let target = b.entity;
        // Wait for natural healing after a clean restart.
        loop {
            if b.health().await?.0 == 20 {
                break;
            }
        }
        a.socket.write_all(&[0x10, 0, 1]).await?;
        for hp in [13, 6, 0] {
            a.attack(target).await?;
            assert_eq!(b.health().await?.0, hp);
            w.status(target, if hp == 0 { 3 } else { 2 }).await?;
            if hp > 0 {
                tokio::time::sleep(Duration::from_millis(560)).await;
            }
        }
        let loot = a.spawned_item((264, 1, 0)).await?;
        assert_eq!(w.spawned_item((264, 1, 0)).await?.0, loot.0);
        // Follow the scattered item until it lands. Dead players cannot reclaim it.
        let [x, _, z] = a.mob_position(loot.0, |p| p[1] == 132).await?;
        a.travel([f64::from(x) / 32., 4., f64::from(z) / 32.], false)
            .await?;
        let owner = a.entity;
        for peer in [&mut a, &mut w] {
            peer.collected(loot.0, owner).await?;
        }
        respawn_flat(&mut b).await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Fighter").await?;
        let b = Peer::join(game.addr, "Defender").await?;
        assert_eq!(
            a.click(0, 36, 1, Some((264, 1, 0)), false).await?.2,
            Some((264, 1, 0))
        );
        assert_eq!(b.hotbar, -1);
        assert_eq!(b.pos, [8.5, 4., 8.5]);
        assert_eq!(b.vitals, Some((20, 20, 5.0)));
        game.stop().await
    })
    .await?
}
#[tokio::test]
async fn eat_bread_cancel_a_meal_and_take_fall_damage() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let dir = tempfile::tempdir()?;
        let mut walker = PlayerState::empty();
        walker.slots[36] = Some(Item::new(297, 2, 0));
        walker.life.food = 13;
        walker.life.saturation = 0.;
        {
            let mut world = World::open_mode(dir.path(), Some(Mode::Survival))?;
            for y in 3..10 {
                world.interact(
                    crate::world::Interaction {
                        target: crate::world::BlockPos { x: 8, y, z: 8 },
                        face: Some(1),
                        held: (1, 0),
                        yaw: 0.,
                        feet: [8.5, 4., 8.5],
                        in_reach: true,
                    },
                    None,
                )?;
            }
            world.save_player(
                "walker",
                &Pose {
                    pos: [8.5, 11., 8.5],
                    look: [0., 0.],
                },
                &walker,
            )?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Walker").await?;
        let mut b = Peer::join(game.addr, "Spotter").await?;
        let target = a.entity;
        assert_eq!(a.vitals, Some((20, 13, 0.0)));
        a.use_face(-1, 255, -1, 255).await?;
        a.dig_status(0, 0, 0, 5).await?;
        tokio::time::sleep(Duration::from_millis(1750)).await;
        a.use_face(-1, 255, -1, 255).await?;
        assert_eq!(a.health().await?, (20, 18, 6.0));
        assert_eq!(a.at(8, 10, 8).id, 1);
        a.step([9.5, 11., 8.5], false).await?;
        fall_onto(&mut a, 4.).await?;

        assert_eq!(a.health().await?.0, 16);
        b.status(target, 2).await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Walker").await?;
        assert_eq!(a.vitals, Some((16, 18, 6.0)));
        assert_eq!(
            a.click(0, 36, 1, Some((297, 1, 0)), false).await?.2,
            Some((297, 1, 0))
        );
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn pig_follows_wheat_over_a_chunk_boundary_then_survives_one_sword_hit() -> Result<()> {
    timeout(Duration::from_secs(25), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Breeder").await?;
        let mut b = Peer::join(game.addr, "Farmer").await?;
        a.travel([14.5, 4., 8.5], false).await?;
        b.travel([18.5, 4., 8.5], false).await?;
        a.select(383, 90).await?;
        a.use_face(15, 3, 8, 1).await?;
        let pig = a.mob().await?;
        let observed = b.mob().await?;
        assert_eq!((pig.kind, pig.pos), (90, [496, 128, 272]));
        assert_eq!(
            pig.meta,
            std::collections::HashMap::from([(0, 0), (1, 300), (8, 0), (12, 0), (16, 0)])
        );
        assert_eq!((observed.id, observed.pos), (pig.id, pig.pos));
        // The nearest player must hold wheat; observe from beyond the farmer.
        a.travel([14.5, 4., 13.5], false).await?;
        b.select(296, 0).await?;
        for peer in [&mut a, &mut b] {
            // Stop at wheat across the seam so both restart snapshots have a stationary baseline.
            peer.east_of(pig.id, 536).await?;
        }
        a.select(276, 0).await?;
        game.stop().await?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut b = Peer::join(game.addr, "Farmer").await?;
        let mut a = Peer::join(game.addr, "Breeder").await?;
        let pig = a.mob().await?;
        let watched = b.mob().await?;
        assert_eq!((pig.id, pig.pos), (watched.id, watched.pos));
        assert!(pig.pos[0] >= 512);
        b.socket.write_all(&[0x10, 0, 1]).await?;
        a.attack(pig.id).await?;
        for peer in [&mut a, &mut b] {
            peer.status(pig.id, 2).await?;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Breeder").await?;
        let mut b = Peer::join(game.addr, "Farmer").await?;
        let mut c = Peer::join(game.addr, "Guest").await?;
        c.travel([14.5, 4., 10.5], false).await?;
        let pig = a.mob().await?;
        assert_eq!(b.mob().await?.id, pig.id);
        assert_eq!(c.mob().await?.id, pig.id);
        tokio::time::sleep(Duration::from_millis(1200)).await;
        // Follow the fleeing pig and close melee range before the second swing.
        a.fence().await?;
        let position = a.movement[&pig.id].map(|n| f64::from(n) / 32.);
        a.travel([position[0] - 1.5, 4., position[2]], false)
            .await?;
        a.attack(pig.id).await?;
        for peer in [&mut a, &mut b, &mut c] {
            peer.status(pig.id, 3).await?;
        }
        a.travel([12.5, 4., 8.5], false).await?;
        b.travel([20.5, 4., 8.5], false).await?;
        tokio::time::sleep(Duration::from_millis(550)).await;
        let pork = a.observed_drops(319).await?;
        assert!(pork.len() <= 2);
        eprintln!("observed {} raw pork entities", pork.len());
        for peer in [&mut b, &mut c] {
            let seen = peer.observed_drops(319).await?;
            assert_eq!(seen.len(), pork.len());
            for ((id, n, [x, y, z]), expected) in seen.iter().zip(&pork) {
                assert_eq!(
                    (*id, *n, *x, *z),
                    (expected.0, 1, expected.2[0], expected.2[2])
                );
                assert!((132..=136).contains(y));
            }
        }
        if let Some((_, _, pos)) = pork.first() {
            c.travel(pos.map(|n| n as f64 / 32.), false).await?;
            let collector = c.entity;
            for (id, _, _) in &pork {
                for peer in [&mut a, &mut b, &mut c] {
                    peer.collected(*id, collector).await?;
                }
            }
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut c = Peer::join(game.addr, "Guest").await?;
        let expected = (!pork.is_empty()).then_some((319, pork.len() as i8, 0));
        assert_eq!(c.click(0, 36, 1, expected, false).await?.2, expected);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn survival_zombie_pursues_a_player_hurts_them_and_resumes_after_restart() -> Result<()> {
    timeout(Duration::from_secs(25), async {
        let dir = tempfile::tempdir()?;
        let mut starter = PlayerState::empty();
        // Keep natural healing from concealing the first post-restart hit.
        starter.life.food = 17;
        starter.slots[36] = Some(Item::new(383, 1, 54));
        fixture(dir.path(), vec![("walker", starter)])?;
        let game = Running::with_operators(dir.path(), &["Walker"]).await?;
        let mut walker = Peer::join(game.addr, "Walker").await?;
        let mut observer = Peer::join(game.addr, "Observer").await?;
        assert_eq!((walker.mode, observer.mode), (0, 0));
        observer.travel([-4.5, 4., 8.5], false).await?;
        observer.fence().await?;
        walker.chat("/time set 15500").await?;
        walker.fence().await?;
        walker.use_face(11, 3, 8, 1).await?;
        walker.travel([17.5, 4., 8.5], false).await?;
        let zombie = walker.mob().await?;
        let seen = observer.mob().await?;
        assert_eq!((zombie.kind, seen.id), (54, zombie.id));
        observer.east_of(zombie.id, 14 * 32).await?;
        let mut first_hit = None;
        for health in [17, 14] {
            assert_eq!(walker.health().await?.0, health);
            let now = tokio::time::Instant::now();
            if let Some(first) = first_hit {
                let interval = now.duration_since(first);
                assert!(
                    (Duration::from_millis(850)..Duration::from_millis(1300)).contains(&interval),
                    "{interval:?}"
                );
            }
            first_hit = Some(now);
            let velocity = walker.velocity(walker.entity).await?;
            assert!((1700..=1750).contains(&velocity[0]) && (2150..=2250).contains(&velocity[1]));
            observer.status(walker.entity, 2).await?;
            assert_eq!(observer.velocity(walker.entity).await?, velocity);
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut walker = Peer::join(game.addr, "Walker").await?;
        let mut observer = Peer::join(game.addr, "Observer").await?;
        assert_eq!(walker.vitals.unwrap().0, 14);
        assert_eq!(walker.hotbar, -1);
        let zombie = observer.mob().await?;
        assert_eq!(zombie.kind, 54);
        assert!(zombie.pos[0] > 15 * 32);
        observer.status(walker.entity, 2).await?;
        assert_eq!(walker.health().await?.0, 11);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn sleeping_sets_a_survival_respawn_point_across_a_restart() -> Result<()> {
    timeout(Duration::from_secs(22), async {
        let dir = tempfile::tempdir()?;
        let mut kit = PlayerState::empty();
        kit.slots[36] = Some(Item::new(355, 1, 0));
        fixture(dir.path(), vec![("resident", kit)])?;
        let game = Running::with_operators(dir.path(), &["Resident"]).await?;
        let mut resident = Peer::join(game.addr, "Resident").await?;
        resident.travel([20.5, 4., 8.5], false).await?;
        resident.use_face(21, 3, 8, 1).await?;
        resident.expect_change([21, 4, 9], 26, 8).await?;
        resident.chat("/time set 15500").await?;
        resident.fence().await?;
        resident.use_face(21, 4, 8, 1).await?;
        resident.sleeping_at(resident.entity, [21, 4, 9]).await?;
        resident.woke(resident.entity).await?;
        game.stop().await?;

        let game = Running::start(dir.path()).await?;
        let mut resident = Peer::join(game.addr, "Resident").await?;
        let mut observer = Peer::join(game.addr, "Observer").await?;
        resident.travel([9.5, 4., 8.5], false).await?;
        tokio::time::sleep(Duration::from_millis(3150)).await;
        for y in [18., 31.] {
            resident.step([9.5, y, 8.5], false).await?;
        }
        fall_onto(&mut resident, 4.).await?;
        assert_eq!(resident.health().await?.0, 0);
        observer.status(resident.entity, 3).await?;
        let mut request = vec![9, 0, 0, 0, 0, 1, 0, 1, 0];
        utf(&mut request, "flat");
        resident.socket.write_all(&request).await?;
        resident.respawn_header().await?;
        resident.socket.read_exact(&mut [0; 8]).await?;
        assert_eq!(text(&mut resident.socket).await?, "flat");
        assert_eq!(resident.socket.read_u8().await?, 0x0d);
        let x = resident.socket.read_f64().await?;
        let eye = resident.socket.read_f64().await?;
        let y = resident.socket.read_f64().await?;
        let z = resident.socket.read_f64().await?;
        resident.socket.read_exact(&mut [0; 9]).await?;
        assert_eq!([x, z], [20.5, 8.5]);
        assert!((y - 4.1).abs() < 1e-5);
        assert_eq!(eye - y, f64::from(1.62_f32));
        assert_eq!(resident.health().await?.0, 20);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn distant_respawn_has_a_floor_before_the_camera_and_ignores_inflight_movement() -> Result<()>
{
    timeout(Duration::from_secs(30), async {
        let dir = tempfile::tempdir()?;
        let death_site = [120.5, 4., 8.5];
        let landing = [8.5, 4., 8.5];
        {
            let world = World::open_mode(dir.path(), Some(Mode::Survival))?;
            for name in ["traveler", "spotter"] {
                world.save_player(
                    name,
                    &Pose {
                        pos: death_site,
                        look: [0.; 2],
                    },
                    &PlayerState::empty(),
                )?;
            }
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Traveler").await?;
        let mut death_witness = Peer::join(game.addr, "Spotter").await?;
        let mut at_spawn = Peer::join(game.addr, "Greeter").await?;
        assert!(!a.loaded((0, 0)));
        tokio::time::sleep(Duration::from_millis(3100)).await;
        for y in [18., 31.] {
            a.step([death_site[0], y, death_site[2]], false).await?;
        }
        fall_onto(&mut a, 4.).await?;
        assert_eq!(a.health().await?.0, 0);
        death_witness.status(a.entity, 3).await?;
        a.step([120.5, 1., 8.5], false).await?;
        a.fence().await?;
        assert_eq!(a.corrections, 0);
        let mut request = vec![9, 0, 0, 0, 0, 1, 0, 1, 0];
        utf(&mut request, "flat");
        a.socket.write_all(&request).await?;
        a.step(death_site, true).await?;
        boats::paddle(&mut a, 0.1, 0.03).await?;
        a.step([8.5, 1., 8.5], false).await?;
        a.socket.write_all(&request).await?;
        a.respawn_header().await?;
        a.socket.read_exact(&mut [0; 8]).await?;
        assert_eq!(text(&mut a.socket).await?, "flat");
        assert!(
            a.loaded((0, 0)),
            "the landing column must already be available"
        );
        assert_eq!(a.at(8, 3, 8).id, 2);
        assert_eq!(
            a.socket.read_u8().await?,
            0x0d,
            "no intervening terrain packets"
        );
        let x = a.socket.read_f64().await?;
        let eye = a.socket.read_f64().await?;
        let y = a.socket.read_f64().await?;
        let z = a.socket.read_f64().await?;
        a.socket.read_exact(&mut [0; 9]).await?;
        assert_eq!([x, y, z], landing);
        assert_eq!(eye - y, f64::from(1.62_f32));
        assert_eq!(a.health().await?.0, 20);
        a.fence().await?;
        assert!(!a.loaded((7, 0)));
        assert_eq!(
            a.corrections, 0,
            "stale input must not trigger a correction loop"
        );
        at_spawn.packet(0x14).await?;
        assert_eq!(at_spawn.socket.read_i32().await?, a.entity);
        assert_eq!(text(&mut at_spawn.socket).await?, "Traveler");
        for expected in [272, 128, 272] {
            assert_eq!(at_spawn.socket.read_i32().await?, expected);
        }
        at_spawn.socket.read_exact(&mut [0; 4]).await?;
        a.step(landing, false).await?;
        a.travel([9.5, 4., 8.5], false).await?;
        at_spawn.east_of(a.entity, 304).await?;
        a.fence().await?;
        assert_eq!(a.corrections, 0);
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let a = Peer::join(game.addr, "Traveler").await?;
        assert_eq!(a.pos, [9.5, 4., 8.5]);
        assert_eq!(a.vitals.unwrap().0, 20);
        game.stop().await
    })
    .await?
}

async fn difficulty_trial(difficulty: u8, kind: i16, damage: i16) -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut walker = PlayerState::empty();
    walker.life.food = 17;
    walker.slots[36] = Some(Item::new(383, 1, kind));
    fixture(tmp.path(), vec![("walker", walker)])?;
    let start = || -> Result<Config> {
        let mut cfg: Config = toml::from_str(include_str!("../../server.example.toml"))?;
        cfg.world = tmp.path().to_owned();
        cfg.difficulty = difficulty;
        cfg.spawn_animals = false;
        cfg.spawn_monsters = false;
        cfg.view_distance = 2;
        cfg.operators = vec!["Walker".into()];
        Ok(cfg)
    };
    let game = Running::listen(start()?).await?;
    let mut a = Peer::join(game.addr, "Walker").await?;
    let mut b = Peer::join(game.addr, "Observer").await?;
    assert_eq!((a.difficulty, b.difficulty), (difficulty, difficulty));
    b.travel([-4.5, 4., 8.5], false).await?;
    b.fence().await?;
    a.chat("/time set 15500").await?;
    a.fence().await?;
    a.use_face(11, 3, 8, 1).await?;
    a.travel([17.5, 4., 8.5], false).await?;
    let mob = a.mob().await?;
    assert_eq!(mob.kind, kind as u8);
    assert_eq!(b.mob().await?.id, mob.id);
    // Stop after the first cave spider bite, before the first poison pulse.
    let hits = if kind == 59 { 1 } else { 2 };
    let venom = match (kind, difficulty) {
        (59, 2) => 140,
        (59, 3) => 300,
        _ => 0,
    };
    if difficulty == 0 {
        for peer in [&mut a, &mut b] {
            peer.wait_destroyed(mob.id).await?;
            peer.fence().await?;
            assert_eq!(peer.vitals.unwrap().0, 20);
            assert!(!peer.saw_drop(287) && !peer.saw_drop(367));
        }
    } else {
        for n in 1..=hits {
            assert_eq!(a.health().await?.0, 20 - damage * n);
            b.status(a.entity, 2).await?;
        }
    }
    a.fence().await?;
    if venom > 0 {
        assert_eq!(a.potions.get(&(a.entity, 19)), Some(&(0, venom)));
        b.field(a.entity, 8, 5149489).await?;
    } else {
        assert!(!a.potions.contains_key(&(a.entity, 19)));
    }
    assert!(b.potions.is_empty());
    game.stop().await?;
    let game = Running::listen(start()?).await?;
    let mut late = Peer::join(game.addr, "Walker").await?;
    assert_eq!(late.difficulty, difficulty);
    assert_eq!(late.hotbar, -1);
    assert_eq!(late.vitals.unwrap().0, 20 - hits * damage);
    if venom > 0 {
        let (level, remaining) = late.active_potion(19).await?;
        assert_eq!(level, 0);
        assert!((1..=venom).contains(&remaining));
        let mut observer = Peer::join(game.addr, "Newcomer").await?;
        observer.field(late.entity, 8, 5149489).await?;
    }
    if difficulty == 0 {
        late.fence().await?;
        assert!(late.movement.is_empty());
    } else {
        assert_eq!(late.mob().await?.kind, kind as u8);
    }
    game.stop().await
}

#[tokio::test]
async fn peaceful_removes_egg_monsters_for_both_players_without_drops_or_hits() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        for kind in [52, 54, 59] {
            difficulty_trial(0, kind, 0).await?;
        }
        Ok::<_, anyhow::Error>(())
    })
    .await?
}

#[tokio::test]
async fn cave_spider_venom_depends_on_difficulty_and_survives_restart() -> Result<()> {
    timeout(Duration::from_secs(42), async {
        for (difficulty, damage) in [(1, 2), (2, 2), (3, 3)] {
            difficulty_trial(difficulty, 59, damage).await?;
        }
        Ok::<_, anyhow::Error>(())
    })
    .await?
}

#[tokio::test]
async fn normal_and_hard_zombie_hits_survive_a_restart() -> Result<()> {
    timeout(Duration::from_secs(30), async {
        difficulty_trial(2, 54, 4).await?;
        difficulty_trial(3, 54, 6).await
    })
    .await?
}

#[tokio::test]
async fn spider_hits_at_three_difficulties_match_the_original() -> Result<()> {
    timeout(Duration::from_secs(42), async {
        for (difficulty, damage) in [(1, 2), (2, 2), (3, 3)] {
            difficulty_trial(difficulty, 52, damage).await?;
        }
        Ok::<_, anyhow::Error>(())
    })
    .await?
}

async fn hunger_trial(difficulty: u8, expected: [i16; 3]) -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let hungry = |health| {
        let mut state = PlayerState::empty();
        state.life.health = health;
        state.life.food = 0;
        state.life.saturation = 0.;
        state
    };
    fixture(
        tmp.path(),
        vec![
            ("walker", hungry(11)),
            ("builder", hungry(10)),
            ("miner", hungry(1)),
        ],
    )?;
    let mut cfg: Config = toml::from_str(include_str!("../../server.example.toml"))?;
    cfg.world = tmp.path().to_owned();
    cfg.spawn_animals = false;
    cfg.spawn_monsters = false;
    cfg.view_distance = 2;
    cfg.difficulty = difficulty;
    let game = Running::listen(cfg).await?;
    let mut a = Peer::join(game.addr, "Walker").await?;
    let mut b = Peer::join(game.addr, "Builder").await?;
    let mut c = Peer::join(game.addr, "Miner").await?;
    let ids = [a.entity, b.entity, c.entity];
    tokio::time::sleep(Duration::from_millis(4350)).await;
    for (peer, hp) in [&mut a, &mut b, &mut c].into_iter().zip(expected) {
        peer.fence().await?;
        let (actual, food, _) = peer.vitals.unwrap();
        assert_eq!(food, 0);
        if difficulty == 0 {
            assert!((hp..=hp + 1).contains(&actual), "{actual} vs {hp}");
        } else {
            assert_eq!(actual, hp, "difficulty {difficulty}");
        }
        assert!(peer.statuses.contains(&(ids[0], 2)));
        assert_eq!(peer.statuses.contains(&(ids[1], 2)), difficulty != 1);
    }
    if difficulty == 3 {
        for witness in [&a, &b] {
            assert!(witness.statuses.contains(&(c.entity, 2)));
            assert!(!witness.statuses.contains(&(c.entity, 3)));
        }
        let mut request = vec![9, 0, 0, 0, 0, 1, 0, 1, 0];
        utf(&mut request, "flat");
        c.socket.write_all(&request).await?;
        c.respawn_header().await?;
        assert_eq!(c.socket.read_i32().await?, 0);
        assert_eq!(c.socket.read_u8().await?, 3);
        assert_eq!(c.socket.read_u8().await?, 0);
        assert_eq!(c.socket.read_u16().await?, 256);
        assert_eq!(text(&mut c.socket).await?, "flat");
        assert_eq!(c.health().await?.0, 20);
    }
    game.stop().await
}
#[tokio::test]
async fn hungry_players_compare_peaceful_healing_and_easy_starvation() -> Result<()> {
    timeout(Duration::from_secs(22), async {
        hunger_trial(0, [14, 13, 5]).await?;
        hunger_trial(1, [10, 10, 1]).await
    })
    .await?
}
#[tokio::test]
async fn normal_spares_the_last_health_point_and_hard_requires_respawn() -> Result<()> {
    timeout(Duration::from_secs(22), async {
        hunger_trial(2, [10, 9, 1]).await?;
        hunger_trial(3, [10, 9, 0]).await
    })
    .await?
}

#[tokio::test]
async fn a_defeated_player_scatters_nine_stacks_across_the_seam() -> Result<()> {
    timeout(Duration::from_secs(90), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            let mut victim = PlayerState::empty();
            victim.life.health = 1;
            for slot in &mut victim.slots[36..45] {
                *slot = Some(Item::new(264, 1, 0));
            }
            w.save_player(
                "carrier",
                &Pose {
                    pos: [15.5, 4., 8.5],
                    look: [0., 0.],
                },
                &victim,
            )?;
            environment::supplies(&w, "fighter", [14.5, 4., 8.5], &[(276, 1, 0)])?;
            environment::supplies(&w, "watcher", [24.5, 4., 8.5], &[(54, 1, 0)])?;
        }
        let game = Running::start(dir.path()).await?;
        game.state.upgrade().unwrap().seed_scatter(121217);
        let mut a = Peer::join(game.addr, "Fighter").await?;
        let mut b = Peer::join(game.addr, "Carrier").await?;
        let mut w = Peer::join(game.addr, "Watcher").await?;
        tokio::time::sleep(Duration::from_millis(3200)).await;
        a.attack(b.entity).await?;
        assert_eq!(b.health().await?.0, 0);
        w.status(b.entity, 3).await?;
        let mut velocities = std::collections::BTreeSet::new();
        let mut ids = vec![];
        for _ in 0..9 {
            let item = a.spawned_item((264, 1, 0)).await?;
            ids.push(item.0);
            assert_eq!(item.1, [496, 170, 272]);
            let [x, y, z] = a.drop_velocity[&item.0];
            assert_eq!(y, 25);
            assert!(i32::from(x).pow(2) + i32::from(z).pow(2) <= 4096);
            velocities.insert((x, z));
        }
        for _ in 0..9 {
            let (id, pos) = w.spawned_item((264, 1, 0)).await?;
            assert!(ids.contains(&id));
            assert_eq!(pos, [496, 170, 272]);
            assert_eq!(w.drop_velocity[&id], a.drop_velocity[&id]);
        }
        assert_eq!(velocities.len(), 9);
        a.travel([5.5, 4., 8.5], false).await?;
        tokio::time::sleep(Duration::from_millis(1750)).await;
        w.fence().await?;
        let mut landed: Vec<_> = ids.iter().map(|id| w.movement[id]).collect();
        landed.sort();
        assert!(landed.first().unwrap()[0] < 512 && landed.last().unwrap()[0] >= 512);
        assert!(landed.iter().all(|p| p[1] == 132));
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut w = Peer::join(game.addr, "Watcher").await?;
        let mut a = Peer::join(game.addr, "Fighter").await?;
        let mut route = w.expect_drops(264, 9).await?;
        let mut saved: Vec<_> = route.iter().map(|d| d.2).collect();
        saved.sort();
        assert_eq!(saved, landed);

        let seed = std::env::var("KOUSAKA_QA_SEED")
            .ok()
            .map(|s| s.parse::<u32>())
            .transpose()?
            .unwrap_or(121217);
        let mut draw = crate::world::random::Draw(u64::from(seed));
        let slot = draw.next(27) as i16;
        route.sort_by_key(|drop| drop.2);
        for i in 1..route.len() {
            route.swap(i, draw.next((i + 1) as i32) as usize);
        }
        eprintln!("Loot recovery seed {seed}, chest slot {slot}, route {route:?}");
        let chest = [24, 4, 10];
        w.use_face(24, 3, 10, 1).await?;
        for peer in [&mut w, &mut a] {
            peer.expect_change(chest, 54, 2).await?;
        }
        // Native pickup delays may still be active on the first tick after load.
        tokio::time::sleep(Duration::from_millis(2100)).await;
        let peer_owner = w.entity;
        for (id, _, [x, _, z]) in route {
            eprintln!("Recover entity {id} at packed X {x}, Z {z}");
            walk_to(&mut w, f64::from(x) / 32., f64::from(z) / 32.).await?;
            for peer in [&mut w, &mut a] {
                // Nearby stacks may already be in the collection queue. Keep
                // reading both sockets even when collected() returns immediately.
                peer.fence().await?;
                peer.collected(id, peer_owner).await?;
            }
        }
        walk_to(&mut w, 24.5, 8.5).await?;
        a.fence().await?;
        w.fence().await?;
        walk_to(&mut a, 23.5, 8.5).await?;
        w.hotbar = 264;
        let (wa, _) = a.open_container(chest, 0, 27).await?;
        let (ww, slots) = w.open_container(chest, 0, 27).await?;
        let stack = Some((264, 9, 0));
        assert_eq!(slots[54], stack);
        assert_eq!(w.click(ww, 54, 1, stack, false).await?.2, stack);
        assert!(w.click(ww, slot, 2, None, false).await?.0);
        loop {
            a.packet(0x68).await?;
            if a.contents(wa).await?[slot as usize] == stack {
                break;
            }
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        for name in ["Fighter", "Watcher", "Archivist"] {
            let mut reader = Peer::join(game.addr, name).await?;
            walk_to(&mut reader, 23.5, 8.5).await?;
            let (_, slots) = reader.open_container(chest, 0, 27).await?;
            assert_eq!(slots[slot as usize], stack);
            assert_eq!(slots.iter().flatten().filter(|s| s.0 == 264).count(), 1);
        }
        game.stop().await
    })
    .await?
}

async fn walk_to(peer: &mut Peer, x: f64, z: f64) -> Result<()> {
    let [x0, _, z0] = peer.pos;
    let steps = ((x - x0).hypot(z - z0) / 0.22).ceil().max(1.) as i32;
    for step in 1..=steps {
        let t = f64::from(step) / f64::from(steps);
        peer.step([x0 + (x - x0) * t, 4., z0 + (z - z0) * t], true)
            .await?;
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    Ok(())
}

#[tokio::test]
async fn self_respawn_obeys_protection_and_drops_one_stack_before_a_clean_return() -> Result<()> {
    timeout(Duration::from_secs(25), async {
        let dir = tempfile::tempdir()?;
        let mut inv = PlayerState::empty();
        inv.slots[36] = Some(Item::new(4, 3, 0));
        fixture(dir.path(), vec![("watcher", inv)])?;
        let game = Running::start(dir.path()).await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        b.chat("/kill").await?;
        b.fence().await?;
        assert_eq!(b.vitals.unwrap().0, 20);
        let mut a = Peer::join(game.addr, "QA").await?;
        b.travel([14.5, 4., 8.5], false).await?;
        b.fence().await?;
        tokio::time::sleep(Duration::from_millis(3150)).await;
        b.chat("/kill").await?;
        b.status(b.entity, 2).await?;
        assert_eq!(b.health().await?, (-980, 20, 5.0));
        a.status(b.entity, 2).await?;
        for peer in [&mut a, &mut b] {
            peer.packet(3).await?;
            assert_eq!(text(&mut peer.socket).await?, "Watcher died");
        }
        let item = (4, 3, 0);
        assert_eq!(a.spawned_item(item).await?, b.spawned_item(item).await?);
        respawn_flat(&mut b).await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let b = Peer::join(game.addr, "Watcher").await?;
        assert_eq!(b.vitals.unwrap().0, 20);
        assert_eq!(b.hotbar, -1);
        game.stop().await
    })
    .await?
}

pub(super) async fn respawn_flat(b: &mut Peer) -> Result<()> {
    let mut packet = vec![9, 0, 0, 0, 0, 1, 0, 1, 0];
    utf(&mut packet, "flat");
    b.socket.write_all(&packet).await?;
    b.respawn_header().await?;
    assert_eq!(b.socket.read_i32().await?, 0);
    assert_eq!(b.socket.read_u8().await?, 1);
    assert_eq!(b.socket.read_u8().await?, 0);
    assert_eq!(b.socket.read_u16().await?, 256);
    assert_eq!(text(&mut b.socket).await?, "flat");
    assert_eq!(b.health().await?, (20, 20, 5.0));
    Ok(())
}

#[tokio::test]
async fn creative_self_respawn_does_not_remove_a_builders_inventory() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Watcher").await?;
        let mut b = Peer::join(game.addr, "Builder").await?;
        b.set_stack(36, 4, 3, 0).await?;
        tokio::time::sleep(Duration::from_millis(3150)).await;
        b.chat("/kill").await?;
        b.fence().await?;
        assert!(b.vitals.is_none_or(|v| v.0 == 20));
        b.use_face(10, 3, 8, 1).await?;
        a.expect_change([10, 4, 8], 4, 0).await?;
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn airborne_rejoin_preserves_descent_but_respects_login_grace() -> Result<()> {
    timeout(Duration::from_secs(30), async {
        let dir = tempfile::tempdir()?;
        {
            let world = World::open_mode(dir.path(), Some(Mode::Survival))?;
            for (name, x) in [("diver", 8.5), ("watcher", 11.5), ("early", 14.5)] {
                world.save_player(
                    name,
                    &Pose {
                        pos: [x, 16., 8.5],
                        look: [0.; 2],
                    },
                    &PlayerState::empty(),
                )?;
            }
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Diver").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        let mut c = Peer::join(game.addr, "Early").await?;
        for p in [&mut a, &mut b, &mut c] {
            for y in (10..16).rev() {
                p.step([p.pos[0], f64::from(y), 8.5], false).await?;
            }
            p.fence().await?;
        }
        let id = a.entity;
        drop(a);
        b.wait_destroyed(id).await?;
        let mut a = Peer::join(game.addr, "Diver").await?;
        assert_eq!(a.pos[1], 10.);
        tokio::time::sleep(Duration::from_millis(3300)).await;
        let id = c.entity;
        drop(c);
        b.wait_destroyed(id).await?;
        let mut c = Peer::join(game.addr, "Early").await?;
        assert_eq!(c.pos[1], 10.);
        for p in [&mut c, &mut a, &mut b] {
            for y in (4..10).rev() {
                p.step([p.pos[0], f64::from(y), 8.5], y == 4).await?;
            }
            p.fence().await?;
        }
        assert_eq!(c.vitals.unwrap().0, 20);
        assert_eq!(b.vitals.unwrap().0, 12);
        assert_eq!(a.vitals.unwrap().0, 12);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn airborne_restart_keeps_fractional_descent_only_for_the_player_who_missed_the_ledge()
-> Result<()> {
    timeout(Duration::from_secs(30), async {
        let dir = tempfile::tempdir()?;
        {
            let mut world = World::open_mode(dir.path(), Some(Mode::Survival))?;
            world.fixture_blocks(&[(crate::world::BlockPos { x: 11, y: 9, z: 8 }, 1, 0)])?;
            let mut state = PlayerState::empty();
            state.life.food = 16; // Keep regeneration out of the landing comparison.
            for (name, x) in [("diver", 8.5), ("watcher", 11.5)] {
                world.save_player(
                    name,
                    &Pose {
                        pos: [x, 16.25, 8.5],
                        look: [0.; 2],
                    },
                    &state,
                )?;
            }
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Diver").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        tokio::time::sleep(Duration::from_millis(3300)).await;
        for y in (10..16).rev() {
            a.step([8.5, f64::from(y), 8.5], false).await?;
            b.step([11.5, f64::from(y), 8.5], y == 10).await?;
        }
        a.fence().await?;
        assert_eq!(b.health().await?.0, 17);
        a.status(b.entity, 2).await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Diver").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        assert_eq!((a.pos[1], b.pos[1]), (10., 10.));
        tokio::time::sleep(Duration::from_millis(3300)).await;
        b.step([12.5, 10., 8.5], false).await?;
        for y in (4..10).rev() {
            a.step([8.5, f64::from(y), 8.5], y == 4).await?;
            b.step([12.5, f64::from(y), 8.5], y == 4).await?;
        }
        assert_eq!(a.health().await?.0, 11);
        assert_eq!(b.health().await?.0, 15);
        a.status(b.entity, 2).await?;
        b.status(a.entity, 2).await?;
        game.stop().await
    })
    .await?
}
