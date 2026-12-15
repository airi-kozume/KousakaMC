//! Real players collect native orbs, gain levels, die, recover XP and reconnect.
use super::*;
use crate::{config::Mode, world::World};
use fastnbt::Value;

#[tokio::test]
async fn survival_players_collect_native_orbs_level_up_and_recover_the_death_drop() -> Result<()> {
    timeout(Duration::from_secs(36), async {
        let dir = tempfile::tempdir()?;
        let make = |v| {
            super::encounters::native_mob(
                "XPOrb",
                [8.5, 4.2, 8.5],
                &[("Value", Value::Short(v)), ("Age", Value::Short(0))],
            )
        };
        super::encounters::seed_entities(dir.path(), vec![make(7), make(10), make(14), make(9)])?;
        {
            let w = World::open(dir.path())?;
            environment::supplies(&w, "learner", [-5.5, 4., 8.5], &[])?;
            environment::supplies(&w, "rival", [22.5, 4., 8.5], &[(276, 1, 0)])?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Learner").await?;
        let mut b = Peer::join(game.addr, "Rival").await?;
        for p in [&mut a, &mut b] {
            while p.orbs.len() < 4 {
                p.packet(0x1a).await?;
                p.read_orb().await?;
            }
        }
        a.step([3.5, 4., 8.5], true).await?;
        let id = *b.orbs.keys().next().unwrap();
        b.mob_position(id, |p| p[0] < 8 * 32).await?;
        while a.experience.is_none_or(|(_, _, total)| total < 40) {
            a.packet(0x2b).await?;
            a.read_xp().await?;
        }
        let (progress, level, total) = a.experience.unwrap();
        assert_eq!((level, total), (3, 40));
        assert!((progress - 9. / 17.).abs() < 0.0001);
        for id in b.orbs.keys().copied().collect::<Vec<_>>() {
            b.collected(id, a.entity).await?;
        }
        game.stop().await?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Learner").await?;
        let mut b = Peer::join(game.addr, "Rival").await?;
        a.packet(0x2b).await?;
        a.read_xp().await?;
        assert_eq!(a.experience.unwrap().2, 40);
        b.step([12.5, 4., 8.5], true).await?;
        b.step([4.5, 4., 8.5], true).await?;
        b.fence().await?;
        tokio::time::sleep(Duration::from_millis(3200)).await;
        for hp in [13, 6, 0] {
            b.attack(a.entity).await?;
            assert_eq!(a.health().await?.0, hp);
            tokio::time::sleep(Duration::from_millis(535)).await;
        }
        while b.experience.is_none_or(|(_, _, total)| total < 21) {
            b.packet(0x2b).await?;
            b.read_xp().await?;
        }
        assert_eq!(b.experience.unwrap().2, 21);
        let mut request = vec![9, 0, 0, 0, 0, 1, 0, 1, 0];
        utf(&mut request, "flat");
        a.socket.write_all(&request).await?;
        a.respawn_header().await?;
        assert_eq!(a.socket.read_i32().await?, 0);
        assert_eq!(a.socket.read_u32().await?, 0x01000100);
        assert_eq!(text(&mut a.socket).await?, "flat");
        a.packet(0x2b).await?;
        a.read_xp().await?;
        assert_eq!(a.experience.unwrap(), (0., 0, 0));
        game.stop().await?;
        let w = World::open(dir.path())?;
        assert_eq!(w.player("rival")?.unwrap().1.life.xp.total, 21);
        assert_eq!(w.player("learner")?.unwrap().1.life.xp.total, 0);
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn hunters_share_mob_experience_after_restarting_during_a_kill() -> Result<()> {
    timeout(Duration::from_secs(28), async {
        let dir = tempfile::tempdir()?;
        let mob = super::encounters::native_mob;
        super::encounters::seed_entities(
            dir.path(),
            vec![
                mob("Chicken", [8.5, 4., 8.5], &[("Age", Value::Int(-23000))]),
                mob("Chicken", [9.5, 4., 8.5], &[]),
                mob("Spider", [10.5, 4., 8.5], &[("Health", Value::Short(7))]),
                mob("Skeleton", [5.5, 4., 8.5], &[("Health", Value::Short(1))]),
            ],
        )?;
        {
            let w = World::open(dir.path())?;
            environment::supplies(&w, "hunter", [7.5, 4., 8.5], &[(276, 1, 0)])?;
            environment::supplies(&w, "witness", [20.5, 4., 8.5], &[])?;
        }
        let game = Running::configured(dir.path(), &["Hunter"], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Hunter").await?;
        let mut b = Peer::join(game.addr, "Witness").await?;
        let mut group = Vec::new();
        for _ in 0..4 {
            let m = a.mob().await?;
            assert_eq!(m.kind, b.mob().await?.kind);
            group.push(m);
        }
        let baby = group
            .iter()
            .find(|m| m.kind == 93 && m.meta[&12] < 0)
            .unwrap()
            .id;
        let skeleton = group.iter().find(|m| m.kind == 51).unwrap().id;
        let spider = group.iter().find(|m| m.kind == 52).unwrap().id;
        a.attack(baby).await?;
        b.status(baby, 3).await?;
        eprintln!("baby death observed");
        a.chat("/time set 6000").await?;
        b.wait_destroyed(baby).await?;
        b.wait_destroyed(skeleton).await?;
        eprintln!("daylight death observed");
        a.fence().await?;
        let pos = a.movement[&spider].map(|v| f64::from(v) / 32.);
        a.travel([pos[0] + 1.5, pos[1], pos[2]], true).await?;
        a.attack(spider).await?;
        b.status(spider, 3).await?;
        eprintln!("hunter kill observed");
        b.fence().await?;
        assert!(
            b.orbs.is_empty(),
            "juvenile and unassisted daylight death paid XP"
        );
        game.stop().await?;
        let game = Running::configured(dir.path(), &["Hunter"], Some(Mode::Survival)).await?;
        let mut b = Peer::join(game.addr, "Witness").await?;
        let mut a = Peer::join(game.addr, "Hunter").await?;
        while b.orbs.values().map(|(_, v)| v).sum::<i16>() < 5 {
            b.packet(0x1a).await?;
            b.read_orb().await?;
        }
        eprintln!("Spider XP wave {:?}", b.orbs);
        let mut wave: Vec<_> = b.orbs.values().map(|(_, v)| *v).collect();
        wave.sort();
        assert_eq!(wave, [1, 1, 3]);
        let live = loop {
            let m = a.mob().await?;
            if m.kind == 93 {
                break m;
            }
        };
        let pos = live.pos.map(|v| f64::from(v) / 32.);
        a.travel([pos[0] - 1., pos[1], pos[2]], true).await?;
        eprintln!("Adult chicken at {pos:?}");
        a.attack(live.id).await?;
        b.status(live.id, 3).await?;
        b.wait_destroyed(live.id).await?;
        eprintln!("Observed adult death");
        b.fence().await?;
        while b.orbs.values().map(|(_, v)| v).sum::<i16>() == 5 {
            b.packet(0x1a).await?;
            b.read_orb().await?;
        }
        tokio::time::sleep(Duration::from_millis(220)).await;
        b.fence().await?;
        let earned = b.orbs.values().map(|(_, v)| v).sum::<i16>();
        assert!((6..=8).contains(&earned));
        while a.experience.is_none_or(|(_, _, total)| total < earned) {
            a.packet(0x2b).await?;
            a.read_xp().await?;
        }
        game.stop().await?;
        let w = World::open(dir.path())?;
        let collected = w.player("hunter")?.unwrap().1.life.xp.total
            + w.player("witness")?.unwrap().1.life.xp.total;
        assert_eq!(collected, i32::from(earned));
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn sunlight_kills_only_reward_a_recent_player_hit() -> Result<()> {
    for recent in [false, true] {
        timeout(Duration::from_secs(23), async {
            let dir = tempfile::tempdir()?;
            super::encounters::seed_entities(
                dir.path(),
                vec![super::encounters::native_mob(
                    "Zombie",
                    [10.5, 4., 10.5],
                    &[
                        ("Health", Value::Short(8)),
                        ("Motion", Value::List(vec![Value::Double(0.); 3])),
                        ("Rotation", Value::List(vec![Value::Float(0.); 2])),
                        ("Air", Value::Short(300)),
                        ("OnGround", Value::Byte(1)),
                    ],
                )],
            )?;
            {
                let mut w = World::open(dir.path())?;
                w.save_time(16000)?;
                environment::supplies(&w, "duelist", [9.5, 4., 10.5], &[(276, 1, 0)])?;
                environment::supplies(&w, "ranger", [22.5, 4., 10.5], &[])?;
            }
            if !recent && let Some(dest) = std::env::var_os("KOUSAKA_EXPORT_WOUNDED_ZOMBIE") {
                export_region_fixture(dir.path(), Path::new(&dest))?;
            }
            let game = Running::configured(dir.path(), &["Duelist"], Some(Mode::Survival)).await?;
            game.state.upgrade().unwrap().seed_equipment_loot(1224);
            let mut a = Peer::join(game.addr, "Duelist").await?;
            let mut b = Peer::join(game.addr, "Ranger").await?;
            let id = a.mob().await?.id;
            assert_eq!(b.mob().await?.id, id);
            a.attack(id).await?;
            b.status(id, 2).await?;
            a.step([5.5, 4., 10.5], true).await?;
            if !recent {
                tokio::time::sleep(Duration::from_millis(5500)).await;
            }
            a.chat("/time set 6000").await?;
            b.status(id, 3).await?;
            b.wait_destroyed(id).await?;
            // Loose orbs are sent on the entity view clock.
            tokio::time::sleep(Duration::from_millis(400)).await;
            b.fence().await?;
            a.fence().await?;
            assert_eq!(a.saw_drop(267), recent);
            assert_eq!(b.saw_drop(267), recent);
            assert_eq!(
                b.orbs.values().map(|(_, v)| v).sum::<i16>(),
                if recent { 5 } else { 0 }
            );
            game.stop().await
        })
        .await??;
    }
    Ok(())
}

#[tokio::test]
async fn an_orb_released_at_foot_height_stays_on_grass_until_a_player_returns() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        super::encounters::seed_entities(
            dir.path(),
            vec![super::encounters::native_mob(
                "XPOrb",
                [8.5, 4., 8.5],
                &[
                    ("Value", Value::Short(3)),
                    (
                        "Motion",
                        Value::List([0.06, 0., 0.].map(Value::Double).to_vec()),
                    ),
                ],
            )],
        )?;
        {
            let w = World::open(dir.path())?;
            environment::supplies(&w, "farmer", [-6.5, 4., 8.5], &[])?;
            environment::supplies(&w, "rider", [22.5, 4., 8.5], &[])?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Farmer").await?;
        let mut b = Peer::join(game.addr, "Rider").await?;
        for p in [&mut a, &mut b] {
            p.packet(0x1a).await?;
            p.read_orb().await?;
        }
        let id = *a.orbs.keys().next().unwrap();
        assert!(b.orbs.contains_key(&id));
        tokio::time::sleep(Duration::from_millis(800)).await;
        for p in [&mut a, &mut b] {
            p.fence().await?;
            assert!(
                p.movement[&id][1] >= 128,
                "orb sank through grass: {:?}",
                p.movement[&id]
            );
        }
        game.stop().await?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Farmer").await?;
        let mut b = Peer::join(game.addr, "Rider").await?;
        a.packet(0x1a).await?;
        a.read_orb().await?;
        let (&id, &(pos, value)) = a.orbs.iter().next().unwrap();
        assert_eq!(value, 3);
        assert!(pos[1] >= 128);
        b.travel([pos[0] as f64 / 32., 4., pos[2] as f64 / 32.], false)
            .await?;
        a.collected(id, b.entity).await?;
        b.packet(0x2b).await?;
        b.read_xp().await?;
        assert_eq!(b.experience.unwrap().2, 3);
        game.stop().await
    })
    .await?
}
