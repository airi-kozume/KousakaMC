//! Movement-conditioned melee, with the attacker, target and referee on separate TCP connections.
use super::{
    enchanted_tools::{equip, tool},
    *,
};
use crate::{config::Mode, play::Effect, world::World};
use fastnbt::Value;

const ATTACKER: [f64; 3] = [8.5, 4., 6.5];
const VICTIM: [f64; 3] = [8.5, 4., 8.5];

fn arena(dir: &Path, item: i16, enchantments: &[(i16, i16)]) -> Result<()> {
    let w = World::open_mode(dir, Some(Mode::Survival))?;
    equip(&w, "runner", ATTACKER, vec![tool(item, enchantments)?])?;
    equip(&w, "partner", VICTIM, vec![tool(280, &[])?])?;
    let (pose, mut state) = w.player("partner")?.unwrap();
    state.life.food = 16;
    w.save_player("partner", &pose, &state)?;
    equip(&w, "witness", [11.5, 4., 8.5], vec![])
}

async fn sprint(actor: &mut Peer, on: bool) -> Result<()> {
    let mut packet = vec![0x13];
    packet.extend(actor.entity.to_be_bytes());
    packet.push(if on { 4 } else { 5 });
    actor.socket.write_all(&packet).await?;
    actor.field(actor.entity, 0, if on { 8 } else { 0 }).await
}

async fn jump(actor: &mut Peer, descending: bool) -> Result<()> {
    let [x, y, z] = actor.pos;
    for dy in [0.42, 0.75, 1., 1.15, 1.2] {
        actor.step([x, y + dy, z], false).await?;
    }
    if descending {
        for dy in [1.12, 0.96, 0.7, 0.4, 0.2] {
            actor.step([x, y + dy, z], false).await?;
        }
    }
    Ok(())
}

#[tokio::test]
async fn referee_sees_the_immediate_recoil_when_a_moving_player_is_struck() -> Result<()> {
    timeout(Duration::from_secs(14), async {
        let dir = tempfile::tempdir()?;
        arena(dir.path(), 267, &[(19, 2)])?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Runner").await?;
        let mut b = Peer::join(game.addr, "Partner").await?;
        let mut c = Peer::join(game.addr, "Witness").await?;
        tokio::time::sleep(Duration::from_millis(3150)).await;
        b.step([8.5, 4., 8.6], true).await?;
        b.fence().await?;
        a.attack(b.entity).await?;
        let v = b.velocity(b.entity).await?;
        assert_eq!(c.velocity(b.entity).await?, v);
        // The independent sockets can straddle the 50 ms world-tick boundary.
        assert!(v == [0, 2298, 3338] || v == [0, 2985, 6115], "{v:?}");
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn sprint_survives_an_immune_hit_then_both_duelists_can_attack_at_once() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        arena(dir.path(), 267, &[])?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Runner").await?;
        let mut b = Peer::join(game.addr, "Partner").await?;
        b.step(VICTIM, true).await?;
        tokio::time::sleep(Duration::from_millis(3150)).await;
        sprint(&mut a, true).await?;
        b.field(a.entity, 0, 8).await?;
        let mut c = Peer::join(game.addr, "Witness").await?;
        c.field(a.entity, 0, 8).await?;
        sprint(&mut a, false).await?;
        c.field(a.entity, 0, 0).await?;
        a.attack(b.entity).await?;
        assert_eq!(b.health().await?.0, 14);
        assert_eq!(b.velocity(b.entity).await?, [0, 2201, 1747]);
        assert_eq!(a.velocity(b.entity).await?, [0, 2201, 1747]);
        sprint(&mut a, true).await?;
        a.attack(b.entity).await?;
        a.fence().await?;
        c.fence().await?;
        assert_eq!(c.fields[&a.entity][&0], 8);
        b.fence().await?;
        assert_eq!(b.vitals.unwrap().0, 14);
        tokio::time::sleep(Duration::from_millis(600)).await;
        let (attacker, victim) = (a.entity, b.entity);
        tokio::try_join!(a.attack(victim), b.attack(attacker))?;
        assert_eq!(b.health().await?.0, 8);
        assert_eq!(a.health().await?.0, 19);
        assert_eq!(c.velocity(victim).await?, [0, 2201, 1747]);
        for player in [&mut a, &mut b, &mut c] {
            assert_eq!(player.velocity(victim).await?, [0, 2985, 3931]);
            player.field(attacker, 0, 0).await?;
        }
        game.stop().await?;
        let w = World::open(dir.path())?;
        let runner = w.player("runner")?.unwrap().1;
        assert_eq!(runner.slots[36].as_ref().unwrap().damage, 2);
        assert_eq!(w.player("partner")?.unwrap().1.life.health, 8);
        drop(w);
        let game = Running::start(dir.path()).await?;
        let b = Peer::join(game.addr, "Partner").await?;
        assert_eq!(b.vitals.unwrap().0, 8);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn opposite_halves_of_a_jump_give_different_damage_and_particles_to_three_players()
-> Result<()> {
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        arena(dir.path(), 267, &[])?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Runner").await?;
        let mut b = Peer::join(game.addr, "Partner").await?;
        let mut c = Peer::join(game.addr, "Witness").await?;
        tokio::time::sleep(Duration::from_millis(3150)).await;
        let target = b.entity;
        jump(&mut a, false).await?;
        a.attack(target).await?;
        assert_eq!(b.health().await?.0, 14);
        for p in [&mut a, &mut b, &mut c] {
            p.fence().await?;
            assert!(!p.animations.contains(&(target, 6)));
        }
        a.step(ATTACKER, true).await?;
        tokio::time::sleep(Duration::from_millis(600)).await;
        jump(&mut a, true).await?;
        a.attack(target).await?;
        let hp = b.health().await?.0;
        assert!((6..=10).contains(&(14 - hp)));
        for p in [&mut a, &mut b, &mut c] {
            p.animation(target, 6).await?;
        }
        game.stop().await?;
        assert_eq!(
            World::open(dir.path())?
                .player("partner")?
                .unwrap()
                .1
                .life
                .health,
            hp
        );
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn blindness_water_and_a_ladder_prevent_a_descending_critical() -> Result<()> {
    for surface in ["blind", "water", "ladder"] {
        timeout(Duration::from_secs(15), async {
            let dir = tempfile::tempdir()?;
            arena(dir.path(), 267, &[])?;
            {
                let mut w = World::open(dir.path())?;
                if surface == "blind" {
                    let (pose, mut a) = w.player("runner")?.unwrap();
                    a.effects.push(Effect {
                        id: 15,
                        amplifier: 0,
                        duration: 6000,
                    });
                    w.save_player("runner", &pose, &a)?;
                } else {
                    let block = if surface == "water" { 9 } else { 65 };
                    w.fixture_blocks(&[
                        (environment::p(7, 4, 6), 1, 0),
                        (
                            environment::p(8, 4, 6),
                            block,
                            if block == 65 { 5 } else { 0 },
                        ),
                    ])?;
                }
            }
            let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
            let mut a = Peer::join(game.addr, "Runner").await?;
            let mut b = Peer::join(game.addr, "Partner").await?;
            tokio::time::sleep(Duration::from_millis(3150)).await;
            if surface == "blind" {
                a.active_potion(15).await?;
            }
            a.step(ATTACKER, true).await?;
            jump(&mut a, true).await?;
            a.attack(b.entity).await?;
            assert_eq!(b.health().await?.0, 14, "{surface}");
            let target = b.entity;
            for p in [&mut a, &mut b] {
                p.fence().await?;
                assert!(!p.animations.contains(&(target, 6)), "{surface}");
            }
            game.stop().await
        })
        .await??;
    }
    Ok(())
}

#[tokio::test]
async fn sprinting_falling_hunter_and_observer_see_pig_recoil_and_both_particles() -> Result<()> {
    timeout(Duration::from_secs(16), async {
        let dir = tempfile::tempdir()?;
        encounters::seed_entities(
            dir.path(),
            vec![encounters::native_mob(
                "Pig",
                VICTIM,
                &[("Health", Value::Short(40)), ("OnGround", Value::Byte(1))],
            )],
        )?;
        arena(dir.path(), 267, &[(16, 1)])?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Runner").await?;
        let mut c = Peer::join(game.addr, "Witness").await?;
        let pig = a.mob().await?;
        assert_eq!(c.mob().await?.id, pig.id);
        let pos = pig.pos.map(|n| f64::from(n) / 32.);
        a.step([pos[0], pos[1], pos[2] - 2.], true).await?;
        sprint(&mut a, true).await?;
        c.field(a.entity, 0, 8).await?;
        jump(&mut a, true).await?;
        a.attack(pig.id).await?;
        let hunter = a.entity;
        let mut observed = None;
        for p in [&mut a, &mut c] {
            p.status(pig.id, 2).await?;
            p.animation(pig.id, 6).await?;
            p.animation(pig.id, 7).await?;
            loop {
                let motion = p.velocity(pig.id).await?;
                if motion[2] > 6500 {
                    // The pig may have walked sideways since its initial spawn.
                    let radial = f64::from(motion[0]).hypot(f64::from(motion[2] - 4000));
                    assert!((3197.0..=3203.0).contains(&radial), "{motion:?}");
                    assert_eq!(motion[1], 3686);
                    if let Some(first) = observed {
                        assert_eq!(motion, first);
                    }
                    observed = Some(motion);
                    break;
                }
            }
            p.field(hunter, 0, 0).await?;
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn creative_flyer_descends_over_a_pen_and_both_players_see_a_critical() -> Result<()> {
    timeout(Duration::from_secs(14), async {
        let dir = tempfile::tempdir()?;
        encounters::seed_entities(
            dir.path(),
            vec![encounters::native_mob(
                "Pig",
                VICTIM,
                &[("Health", Value::Short(40)), ("OnGround", Value::Byte(1))],
            )],
        )?;
        let ledge = [8.5, 5., 7.5];
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Creative))?;
            let walls =
                [(8, 7), (7, 8), (9, 8), (8, 9)].map(|(x, z)| (environment::p(x, 4, z), 1, 0));
            w.fixture_blocks(&walls)?;
            equip(&w, "runner", ledge, vec![tool(267, &[])?])?;
            equip(&w, "witness", [8.5, 5., 9.5], vec![])?;
            if let Some(dest) = std::env::var_os("KOUSAKA_QA_STRIKE_PEN") {
                let dest = Path::new(&dest);
                export_region_fixture(dir.path(), dest)?;
                let pen = World::open_mode(dest, Some(Mode::Survival))?;
                let (mut pose, state) = w.player("runner")?.unwrap();
                pose.look = [0., 65.];
                pen.save_player("houseprobe", &pose, &state)?;
            }
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Creative)).await?;
        let mut a = Peer::join(game.addr, "Runner").await?;
        let mut c = Peer::join(game.addr, "Witness").await?;
        let pig = c.mob().await?;
        a.travel(ledge, true).await?;
        jump(&mut a, true).await?;
        a.attack(pig.id).await?;
        for p in [&mut a, &mut c] {
            p.status(pig.id, 2).await?;
            p.animation(pig.id, 6).await?;
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_stronger_second_hit_adds_only_the_difference_without_another_impulse() -> Result<()> {
    timeout(Duration::from_secs(11), async {
        let dir = tempfile::tempdir()?;
        arena(dir.path(), 276, &[])?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Runner").await?;
        let mut b = Peer::join(game.addr, "Partner").await?;
        let mut c = Peer::join(game.addr, "Witness").await?;
        environment::held(&mut a, 7, -1, 0).await?;
        tokio::time::sleep(Duration::from_millis(3150)).await;
        let victim = b.entity;
        // Queue both hits and the intervening slot change together. Waiting
        // for a chat round trip can let the damage immunity interval expire.
        let mut hits = Vec::new();
        for i in 0..2 {
            if i == 1 {
                hits.extend([0x10, 0, 0]);
            }
            hits.push(7);
            hits.extend(a.entity.to_be_bytes());
            hits.extend(victim.to_be_bytes());
            hits.push(1);
        }
        a.socket.write_all(&hits).await?;
        assert_eq!(b.health().await?.0, 19);
        assert_eq!(b.health().await?.0, 13);
        for peer in [&mut b, &mut c] {
            peer.fence().await?;
            assert_eq!(
                peer.statuses.iter().filter(|e| **e == (victim, 2)).count(),
                1
            );
            assert_eq!(
                peer.velocities
                    .iter()
                    .filter(|(id, _)| *id == victim)
                    .count(),
                1
            );
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn sneaking_survives_a_sprint_toggle_and_a_late_observer() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        arena(dir.path(), 267, &[])?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Runner").await?;
        let mut b = Peer::join(game.addr, "Partner").await?;
        let id = a.entity;
        let action = |op| {
            let mut packet = vec![0x13];
            packet.extend(id.to_be_bytes());
            packet.push(op);
            packet
        };
        for (op, flags) in [(1, 2), (4, 10), (2, 8), (1, 10), (5, 2)] {
            a.socket.write_all(&action(op)).await?;
            tokio::try_join!(a.field(id, 0, flags), b.field(id, 0, flags))?;
        }
        let mut c = Peer::join(game.addr, "Witness").await?;
        c.field(id, 0, 2).await?;
        for p in [&mut a, &mut b, &mut c] {
            p.fields.remove(&id);
        }
        a.socket.write_all(&action(1)).await?;
        a.fence().await?;
        for p in [&mut a, &mut b, &mut c] {
            p.fence().await?;
            assert!(p.fields.get(&id).is_none_or(|m| !m.contains_key(&0)));
        }
        a.socket.write_all(&action(2)).await?;
        tokio::try_join!(a.field(id, 0, 0), b.field(id, 0, 0), c.field(id, 0, 0))?;
        game.stop().await
    })
    .await?
}

// The first player learns about later arrivals on a subsequent server tick.
// Only count swings once all nearby observers have seen the relevant players.
async fn observe_swingers(a: &mut Peer, b: &mut Peer, c: &mut Peer) -> Result<()> {
    a.wait_player(b.entity).await?;
    b.wait_player(a.entity).await?;
    c.wait_player(a.entity).await?;
    c.wait_player(b.entity).await
}

#[tokio::test]
async fn arm_swings_are_visible_to_nearby_observers_and_coalesce_per_player() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            environment::supplies(&w, "distant", [120.5, 4., 8.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        let mut c = Peer::join(game.addr, "Witness").await?;
        let mut far = Peer::join(game.addr, "Distant").await?;
        for peer in [&mut a, &mut b, &mut c, &mut far] {
            peer.fence().await?;
        }
        observe_swingers(&mut a, &mut b, &mut c).await?;
        let swing = crate::protocol::animation(a.entity, 1);
        a.socket.write_all(&swing.repeat(6)).await?;
        b.socket
            .write_all(&crate::protocol::animation(b.entity, 1))
            .await?;
        a.animation(b.entity, 1).await?;
        b.animation(a.entity, 1).await?;
        c.animation(a.entity, 1).await?;
        c.animation(b.entity, 1).await?;
        tokio::time::sleep(Duration::from_millis(450)).await;
        for action in [0, 2, 3, 6, 7] {
            a.socket
                .write_all(&crate::protocol::animation(a.entity, action))
                .await?;
        }
        a.socket.write_all(&swing).await?;
        b.animation(a.entity, 1).await?;
        c.animation(a.entity, 1).await?;
        for peer in [&mut a, &mut b, &mut c, &mut far] {
            peer.fence().await?;
            assert!(
                peer.animations.is_empty(),
                "unexpected swing or echo {:?}",
                peer.animations
            );
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn haste_and_fatigue_change_the_actors_swing_cadence() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            for (name, id, x) in [("swift", 3, 7.5), ("slow", 4, 9.5)] {
                let pose = crate::play::Pose {
                    pos: [x, 4., 8.5],
                    look: [0.; 2],
                };
                let mut inv = crate::inventory::PlayerState::empty();
                inv.effects.push(Effect {
                    id,
                    amplifier: 0,
                    duration: 6000,
                });
                w.save_player(name, &pose, &inv)?;
            }
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Swift").await?;
        let mut b = Peer::join(game.addr, "Slow").await?;
        let mut c = Peer::join(game.addr, "Witness").await?;
        observe_swingers(&mut a, &mut b, &mut c).await?;
        let first = crate::protocol::animation(a.entity, 1);
        let second = crate::protocol::animation(b.entity, 1);
        for _ in 0..64 {
            a.socket.write_all(&first).await?;
            b.socket.write_all(&second).await?;
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        tokio::try_join!(a.fence(), b.fence())?;
        tokio::try_join!(a.fence(), b.fence(), c.fence())?;
        let swings = |peer: &Peer, id| {
            peer.animations
                .iter()
                .filter(|&&pair| pair == (id, 1))
                .count()
        };
        let rapid = swings(&c, a.entity);
        let slow = swings(&c, b.entity);
        assert!(rapid > slow && slow >= 2, "Haste {rapid}, fatigue {slow}");
        assert_eq!(swings(&a, b.entity), slow);
        assert_eq!(swings(&b, a.entity), rapid);
        assert_eq!(swings(&a, a.entity) + swings(&b, b.entity), 0);
        game.stop().await
    })
    .await?
}
