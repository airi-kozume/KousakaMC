//! Hand-thrown snowballs across two sockets, including an in-flight restart.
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
    assert_eq!(contents[36], (remaining > 0).then_some((332, remaining, 0)));
    let shot = a.object(61, 0).await?;
    assert_eq!(b.object(61, 0).await?, shot);
    assert_eq!(shot.pos, [298, 176, 272]);
    assert!(shot.motion.is_none());
    let velocity = b.velocity(shot.id).await?;
    assert_eq!(velocity, a.velocity(shot.id).await?);
    let expected = [0., -pitch.to_radians().sin(), pitch.to_radians().cos()];
    for (v, d) in velocity.into_iter().zip(expected) {
        assert!((f32::from(v) - 12000. * d).abs() < 240.);
    }
    a.objects.retain(|o| o.id != shot.id);
    b.objects.retain(|o| o.id != shot.id);
    Ok(shot.id)
}

#[tokio::test]
async fn a_cow_recoils_from_snowballs_in_both_modes_and_both_players_see_the_hit() -> Result<()> {
    for creative in [true, false] {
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
                environment::supplies(&w, "pitcher", [9.5, 4., 8.5], &[(332, 16, 0)])?;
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
            environment::held(&mut a, 0, 332, 0).await?;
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
