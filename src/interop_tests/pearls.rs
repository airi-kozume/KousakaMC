//! Reference trials in tests/reference_pearl.py.
use super::*;
use crate::{config::Mode, world::World};

#[tokio::test]
async fn pearl_lands_before_the_wall_across_a_chunk_and_both_peers_resume() -> Result<()> {
    timeout(Duration::from_secs(25), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[(environment::p(9, 5, 18), 1, 0)])?;
            environment::supplies(&w, "pitcher", [9.5, 4., 14.5], &[(368, 4, 0)])?;
            environment::supplies(&w, "watcher", [6.5, 4., 14.5], &[])?;
        }
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Pitcher").await?;
        let mut b = Peer::join(g.addr, "Watcher").await?;
        environment::held(&mut a, 0, 368, 0).await?;
        tokio::time::sleep(Duration::from_millis(3150)).await;
        a.use_face(-1, 255, -1, 255).await?;
        a.packet(0x68).await?;
        assert_eq!(a.contents(0).await?[36], Some((368, 3, 0)));
        let shot = a.object(65, 0).await?;
        assert_eq!(shot, b.object(65, 0).await?);
        assert_eq!(shot.pos, [298, 176, 464]);
        assert!(shot.motion.is_none());
        let v = a.velocity(shot.id).await?;
        assert_eq!(v, b.velocity(shot.id).await?);
        assert!((11750..12250).contains(&v[2]));
        a.packet(13).await?;
        let x = a.socket.read_f64().await?;
        let stance = a.socket.read_f64().await?;
        let y = a.socket.read_f64().await?;
        let z = a.socket.read_f64().await?;
        assert_eq!(stance, y + f64::from(1.62_f32));
        let mut tail = [0; 9];
        a.socket.read_exact(&mut tail).await?;
        assert_eq!(tail, [0; 9]);
        let dest = [x, y, z];
        for ((from, to), speed) in [9.34, 5.52, 14.5].into_iter().zip(dest).zip(v) {
            let gravity = if from == 5.52 { 0.03 } else { 0. };
            assert!((to - from - 1.99 * f64::from(speed) / 8000. + gravity).abs() < 0.001);
        }
        a.step(dest, false).await?;
        assert_eq!(a.health().await?.0, 15);
        let expected = dest.map(|p| (p * 32.).floor() as i32);
        b.mob_position(a.entity, |p| p == expected).await?;
        b.wait_destroyed(shot.id).await?;
        g.stop().await?;
        let g = Running::start(dir.path()).await?;
        let mut b = Peer::join(g.addr, "Watcher").await?;
        let a = Peer::join(g.addr, "Pitcher").await?;
        assert_eq!(a.pos, dest);
        assert_eq!(a.initial_inventory[36], Some((368, 3, 0)));
        assert_eq!(a.vitals.unwrap().0, 15);
        b.mob_position(a.entity, |p| p == expected).await?;
        g.stop().await
    })
    .await?
}

#[tokio::test]
async fn creative_pearl_does_not_launch_or_consume() -> Result<()> {
    timeout(Duration::from_secs(10), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Creative))?;
            environment::supplies(&w, "pitcher", [9.5, 4., 8.5], &[(368, 4, 0)])?;
        }
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Pitcher").await?;
        environment::held(&mut a, 0, 368, 0).await?;
        a.use_face(-1, 255, -1, 255).await?;
        a.packet(0x68).await?;
        assert_eq!(a.contents(0).await?[36], Some((368, 4, 0)));
        a.fence().await?;
        assert!(a.objects.iter().all(|o| o.kind != 65));
        g.stop().await
    })
    .await?
}

#[tokio::test]
async fn protected_thrower_moves_without_damage_and_a_later_throw_cannot_follow_a_new_session()
-> Result<()> {
    timeout(Duration::from_secs(18), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            environment::supplies(&w, "pitcher", [9.5, 4., 8.5], &[(368, 4, 0)])?;
            environment::supplies(&w, "watcher", [6.5, 4., 8.5], &[])?;
        }
        let g = Running::start(dir.path()).await?;
        let mut b = Peer::join(g.addr, "Watcher").await?;
        let mut a = Peer::join(g.addr, "Pitcher").await?;
        environment::held(&mut a, 0, 368, 0).await?;
        a.use_face(-1, 255, -1, 255).await?;
        a.packet(13).await?;
        let x = a.socket.read_f64().await?;
        let _stance = a.socket.read_f64().await?;
        let y = a.socket.read_f64().await?;
        let z = a.socket.read_f64().await?;
        a.socket.read_exact(&mut [0; 9]).await?;
        assert!(z > 19. && (4.0..4.5).contains(&y));
        let landed = [x, y, z];
        a.step(landed, false).await?;
        a.fence().await?;
        assert_eq!(a.vitals.unwrap().0, 20);
        let first = b.object(65, 0).await?;
        b.wait_destroyed(first.id).await?;
        b.objects.clear();
        let mut look = vec![12];
        look.extend(0f32.to_be_bytes());
        look.extend((-75f32).to_be_bytes());
        look.push(0);
        a.socket.write_all(&look).await?;
        a.use_face(-1, 255, -1, 255).await?;
        let second = b.object(65, 0).await?;
        let old = a.entity;
        drop(a);
        b.wait_destroyed(old).await?;
        let mut a = Peer::join(g.addr, "Pitcher").await?;
        assert_ne!(old, a.entity);
        assert_eq!(a.initial_inventory[36], Some((368, 2, 0)));
        assert_eq!(a.pos, landed);
        b.wait_destroyed(second.id).await?;
        a.fence().await?;
        assert_eq!(a.corrections, 0);
        assert_eq!(a.vitals.unwrap().0, 20);
        g.stop().await
    })
    .await?
}
