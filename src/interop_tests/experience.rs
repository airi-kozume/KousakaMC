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
        a.packet(9).await?;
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
