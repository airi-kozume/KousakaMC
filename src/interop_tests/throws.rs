//! Hand-thrown snowballs, eggs and XP bottles across two sockets, including an in-flight restart.
use super::*;
use crate::{config::Mode, world::World};

async fn throw(a: &mut Peer, b: &mut Peer, pitch: f32, remaining: i8) -> Result<i32> {
    let mut look = vec![12];
    look.extend(0f32.to_be_bytes());
    look.extend(pitch.to_be_bytes());
    look.push(1);
    a.socket.write_all(&look).await?;
    a.use_face(-1, 255, -1, 255).await?;
    a.packet(0x68).await?;
    let contents = a.contents(0).await?;
    let item = a.hotbar;
    let kind = match item {
        332 => 61,
        344 => 62,
        384 => 75,
        _ => unreachable!(),
    };
    assert_eq!(
        contents[36],
        (remaining > 0).then_some((item, remaining, 0))
    );
    let shot = a.object(kind, 0).await?;
    assert_eq!(b.object(kind, 0).await?, shot);
    assert_eq!(shot.pos, [298, 176, (a.pos[2] * 32.) as i32]);
    assert!(shot.motion.is_none());
    let velocity = b.velocity(shot.id).await?;
    assert_eq!(velocity, a.velocity(shot.id).await?);
    let (speed, lift) = if kind == 75 {
        (5600., 20.)
    } else {
        (12000., 0.)
    };
    let y = -(pitch - lift).to_radians().sin();
    let z = pitch.to_radians().cos();
    for (v, d) in velocity.into_iter().zip([0., y, z]) {
        assert!((f32::from(v) - speed * d / y.hypot(z)).abs() < speed * 0.02);
    }
    a.objects.retain(|o| o.id != shot.id);
    b.objects.retain(|o| o.id != shot.id);
    Ok(shot.id)
}

#[tokio::test]
async fn a_cow_recoils_from_snowballs_and_eggs_in_both_modes_and_both_players_see_the_hit()
-> Result<()> {
    for (creative, item) in [(true, 332), (false, 332), (true, 344), (false, 344)] {
        timeout(Duration::from_secs(12), async {
            let dir = tempfile::tempdir()?;
            {
                let mode = if creative {
                    Mode::Creative
                } else {
                    Mode::Survival
                };
                let mut w = World::open_mode(dir.path(), Some(mode))?;
                let mut walls = Vec::new();
                for (x, z) in [(8, 11), (10, 11), (9, 12)] {
                    for y in [4, 5] {
                        walls.push((environment::p(x, y, z), 20, 0));
                    }
                }
                w.fixture_blocks(&walls)?;
                environment::supplies(&w, "pitcher", [9.5, 4., 8.5], &[(item, 16, 0)])?;
                environment::supplies(&w, "observer", [6.5, 4., 8.5], &[])?;
            }
            encounters::seed_entities(
                dir.path(),
                vec![encounters::native_mob("Cow", [9.5, 4., 11.5], &[])],
            )?;
            let g = Running::start(dir.path()).await?;
            let mut a = Peer::join(g.addr, "Pitcher").await?;
            let mut b = Peer::join(g.addr, "Observer").await?;
            let cow = a.mob().await?;
            assert_eq!((cow.kind, cow.id), (92, b.mob().await?.id));
            environment::held(&mut a, 0, item, 0).await?;
            g.state.upgrade().unwrap().seed_pasture(0);
            let shot = throw(&mut a, &mut b, 10., if creative { 16 } else { 15 }).await?;
            for p in [&mut a, &mut b] {
                p.status(cow.id, 2).await?;
                let impulse = p.velocity(cow.id).await?;
                assert!(impulse[1] > 0 && impulse[2] > 0);
                p.wait_destroyed(shot).await?;
            }
            g.stop().await?;
            assert_eq!(splash::saved_creatures(dir.path(), (0, 0))?["Cow"].0, 10);
            Ok::<_, anyhow::Error>(())
        })
        .await??;
    }
    Ok(())
}

#[tokio::test]
async fn target_takes_no_damage_and_the_two_players_resume_the_last_throw_mid_flight() -> Result<()>
{
    timeout(Duration::from_secs(22), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            environment::supplies(&w, "pitcher", [9.5, 4., 8.5], &[(332, 4, 0)])?;
            environment::supplies(&w, "target", [9.5, 4., 11.5], &[])?;
        }
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Pitcher").await?;
        let mut b = Peer::join(g.addr, "Target").await?;
        environment::held(&mut a, 0, 332, 0).await?;
        tokio::time::sleep(Duration::from_millis(3050)).await;
        for remaining in [3, 2, 1] {
            let shot = throw(&mut a, &mut b, 0., remaining).await?;
            let target = b.entity;
            for p in [&mut a, &mut b] {
                p.wait_destroyed(shot).await?;
                assert!(!p.statuses.contains(&(target, 2)));
            }
        }
        assert_eq!(b.vitals.unwrap().0, 20);
        throw(&mut a, &mut b, -78., 0).await?;
        g.stop().await?;
        let g = Running::start(dir.path()).await?;
        let mut b = Peer::join(g.addr, "Target").await?;
        let mut a = Peer::join(g.addr, "Pitcher").await?;
        let flying = b.object(61, 0).await?;
        assert_eq!(a.object(61, 0).await?.id, flying.id);
        assert_eq!(a.hotbar, -1);
        for p in [&mut a, &mut b] {
            p.mob_position(flying.id, |pos| pos[1] > 8 * 32).await?;
            p.wait_destroyed(flying.id).await?;
        }
        g.stop().await?;
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Pitcher").await?;
        a.fence().await?;
        assert!(a.objects.iter().all(|o| o.kind != 61));
        g.stop().await
    })
    .await?
}

#[tokio::test]
async fn two_keepers_hatch_single_and_quadruple_chicks_and_restart_during_the_last_egg()
-> Result<()> {
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            environment::supplies(&w, "pitcher", [9.5, 4., 8.5], &[(344, 4, 0)])?;
            environment::supplies(&w, "observer", [6.5, 4., 8.5], &[])?;
        }
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Pitcher").await?;
        let mut b = Peer::join(g.addr, "Observer").await?;
        environment::held(&mut a, 0, 344, 0).await?;
        let mut chicks = std::collections::BTreeSet::new();
        for (seed, count, remaining) in [(0, 0, 3), (6, 1, 2), (370, 4, 1)] {
            g.state.upgrade().unwrap().seed_pasture(seed);
            let egg = throw(&mut a, &mut b, 65., remaining).await?;
            for p in [&mut a, &mut b] {
                p.wait_destroyed(egg).await?;
            }
            for _ in 0..count {
                let chick = a.mob().await?;
                assert_eq!((chick.kind, chick.id), (93, b.mob().await?.id));
                assert!(chicks.insert(chick.id));
                assert!((-24000..-23800).contains(&chick.meta[&12]));
            }
        }
        assert_eq!(chicks.len(), 5);
        // Throw clear of the new chicks and allow several ticks in the air.
        a.travel([9.5, 4., 7.5], false).await?;
        a.travel([9.5, 4., 6.5], false).await?;
        let flying = throw(&mut a, &mut b, -78., 0).await?;
        tokio::time::sleep(Duration::from_millis(260)).await;
        for p in [&mut a, &mut b] {
            p.fence().await?;
            assert!(!p.removed.contains(&flying));
        }
        g.stop().await?;
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Pitcher").await?;
        let mut c = Peer::join(g.addr, "Visitor").await?;
        assert_eq!(a.hotbar, -1);
        for _ in 0..5 {
            let young = a.mob().await?;
            assert_eq!((young.kind, young.id), (93, c.mob().await?.id));
            assert!(young.meta[&12] < 0);
        }
        for p in [&mut a, &mut c] {
            p.fence().await?;
            assert!(p.objects.iter().all(|o| o.kind != 62));
            assert_eq!(
                p.fields
                    .values()
                    .filter(|m| m.get(&12).is_some_and(|age| *age < 0))
                    .count(),
                5
            );
        }
        g.stop().await
    })
    .await?
}

async fn bottle_award(a: &mut Peer, b: &mut Peer) -> Result<(i16, [i32; 3])> {
    let center = a.world_effect(2002, 0, None).await?;
    assert_eq!(center, b.world_effect(2002, 0, None).await?);
    for p in [&mut *a, &mut *b] {
        if p.orbs.is_empty() {
            p.packet(0x1a).await?;
            p.read_orb().await?;
        }
        p.fence().await?;
    }
    let mut total = 0;
    assert_eq!(a.orbs.len(), b.orbs.len());
    for (&id, &(_, value)) in &a.orbs {
        assert_eq!(value, b.orbs[&id].1);
        assert!(matches!(value, 1 | 3 | 7));
        total += value;
    }
    assert!((3..=11).contains(&total));
    Ok((total, center))
}

#[tokio::test]
async fn keepers_match_bottle_awards_and_revisit_the_collectors_level_in_both_modes() -> Result<()>
{
    for creative in [true, false] {
        timeout(Duration::from_secs(18), async {
            let dir = tempfile::tempdir()?;
            {
                let mode = if creative {
                    Mode::Creative
                } else {
                    Mode::Survival
                };
                let w = World::open_mode(dir.path(), Some(mode))?;
                environment::supplies(&w, "pitcher", [9.5, 4., 8.5], &[(384, 1, 0)])?;
                environment::supplies(&w, "observer", [22.5, 4., 8.5], &[])?;
            }
            let g = Running::start(dir.path()).await?;
            let mut a = Peer::join(g.addr, "Pitcher").await?;
            let mut b = Peer::join(g.addr, "Observer").await?;
            environment::held(&mut a, 0, 384, 0).await?;
            let shot = throw(&mut a, &mut b, 0., i8::from(creative)).await?;
            let (total, center) = bottle_award(&mut a, &mut b).await?;
            assert!(
                (9..=10).contains(&center[0]) && center[1] == 4 && (14..=16).contains(&center[2])
            );
            a.wait_destroyed(shot).await?;
            b.wait_destroyed(shot).await?;
            for z in [10.5, 12.5, 14.5, 15.5] {
                a.travel([9.5, 4., z], false).await?;
                a.fence().await?;
            }
            while a.experience.is_none_or(|(_, _, n)| n < total) {
                a.packet(0x2b).await?;
                a.read_xp().await?;
            }
            assert_eq!(a.experience.unwrap().2, total);
            for &id in a.orbs.keys() {
                b.collected(id, a.entity).await?;
            }
            g.stop().await?;
            let g = Running::start(dir.path()).await?;
            let mut a = Peer::join(g.addr, "Pitcher").await?;
            if a.experience.is_none() {
                a.packet(0x2b).await?;
                a.read_xp().await?;
            }
            assert_eq!(a.experience.unwrap().2, total);
            assert_eq!(a.hotbar, if creative { 384 } else { -1 });
            g.stop().await
        })
        .await??;
    }
    Ok(())
}

#[tokio::test]
async fn an_experience_bottle_shatters_once_after_a_midflight_restart() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            environment::supplies(&w, "pitcher", [9.5, 4., 8.5], &[(384, 1, 0)])?;
            environment::supplies(&w, "observer", [22.5, 4., 8.5], &[])?;
        }
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Pitcher").await?;
        let mut b = Peer::join(g.addr, "Observer").await?;
        environment::held(&mut a, 0, 384, 0).await?;
        throw(&mut a, &mut b, -78., 0).await?;
        g.stop().await?;
        let g = Running::start(dir.path()).await?;
        let mut b = Peer::join(g.addr, "Observer").await?;
        let mut a = Peer::join(g.addr, "Pitcher").await?;
        let shot = b.object(75, 0).await?;
        assert_eq!(a.object(75, 0).await?.id, shot.id);
        assert_eq!(a.hotbar, -1);
        bottle_award(&mut a, &mut b).await?;
        a.wait_destroyed(shot.id).await?;
        g.stop().await?;
        let g = Running::start(dir.path()).await?;
        let mut b = Peer::join(g.addr, "Observer").await?;
        b.fence().await?;
        assert!(!b.objects.iter().any(|o| o.kind == 75));
        g.stop().await
    })
    .await?
}
