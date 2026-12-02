use super::*;
use crate::{
    config::Mode,
    inventory::{Item, PlayerState},
    play::Pose,
    world::World,
};

fn fixture(dir: &Path, rows: Vec<(&str, PlayerState)>) -> Result<()> {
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
        w.travel([12.5, 4., 8.5], false).await?;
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
        assert_eq!(w.spawned_item((264, 1, 0)).await?, loot);
        // Dead players cannot reclaim the stack.
        a.travel([8.5, 4., 9.3], false).await?;
        let owner = a.entity;
        for peer in [&mut a, &mut w] {
            peer.collected(loot.0, owner).await?;
        }
        let mut packet = vec![9, 0, 0, 0, 0, 1, 0, 1, 0];
        utf(&mut packet, "flat");
        b.socket.write_all(&packet).await?;
        b.packet(9).await?;
        assert_eq!(b.socket.read_i32().await?, 0);
        assert_eq!(b.socket.read_u8().await?, 1);
        assert_eq!(b.socket.read_u8().await?, 0);
        assert_eq!(b.socket.read_u16().await?, 256);
        assert_eq!(text(&mut b.socket).await?, "flat");
        assert_eq!(b.health().await?, (20, 20, 5.0));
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
        let (mut y, mut vy) = (11_f64, 0.);
        a.step([9.5, y, 8.5], false).await?;
        while y > 4. {
            vy = (vy - 0.08) * 0.98;
            y = (y + vy).max(4.);
            a.step([9.5, y, 8.5], y == 4.).await?;
            tokio::time::sleep(Duration::from_millis(50)).await;
        }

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
