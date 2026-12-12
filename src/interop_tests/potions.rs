//! Independent drinkers, opponents and witnesses using ordinary protocol actions.
use super::*;
use crate::{config::Mode, world::World};

async fn use_held(p: &mut Peer, slot: u8, item: i16, damage: i16) -> Result<()> {
    environment::held(p, slot, item, damage).await?;
    p.use_face(-1, 255, -1, 255).await
}

#[tokio::test]
async fn a_cancelled_drink_mixed_colors_reconnect_restart_and_milk() -> Result<()> {
    timeout(Duration::from_secs(32), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            environment::supplies(
                &w,
                "drinker",
                [9.5, 4., 8.5],
                &[(373, 1, 8194), (373, 1, 8195), (335, 1, 0)],
            )?;
        }
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Drinker").await?;
        let mut b = Peer::join(g.addr, "Watcher").await?;
        use_held(&mut a, 0, 373, 8194).await?;
        b.field(a.entity, 0, 16).await?;
        a.dig_status(0, 0, 0, 5).await?;
        b.field(a.entity, 0, 0).await?;
        tokio::time::sleep(Duration::from_millis(1700)).await;
        a.fence().await?;
        assert!(a.potions.is_empty());
        use_held(&mut a, 0, 373, 8194).await?;
        assert_eq!(a.active_potion(1).await?, (0, 3600));
        b.field(a.entity, 8, 8171462).await?;
        use_held(&mut a, 1, 373, 8195).await?;
        assert_eq!(a.active_potion(12).await?, (0, 3600));
        b.field(a.entity, 8, 11576448).await?;
        assert!(b.potions.is_empty());
        drop(a);
        b.fence().await?;
        let mut late = Peer::join(g.addr, "Late").await?;
        let mut a = Peer::join(g.addr, "Drinker").await?;
        assert_eq!(a.hotbar, 374);
        assert!((3300..=3600).contains(&a.active_potion(1).await?.1));
        late.field(a.entity, 8, 11576448).await?;
        g.stop().await?;
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Drinker").await?;
        let mut b = Peer::join(g.addr, "Watcher").await?;
        let (level, left) = a.active_potion(12).await?;
        assert_eq!(level, 0);
        assert!((3400..=3600).contains(&left));
        b.field(a.entity, 8, 11576448).await?;
        use_held(&mut a, 2, 335, 0).await?;
        b.field(a.entity, 8, 0).await?;
        a.fence().await?;
        assert!(a.potions.is_empty());
        g.stop().await?;
        let w = World::open(dir.path())?;
        let (_, inv) = w.player("drinker")?.unwrap();
        assert!(inv.effects.is_empty());
        assert_eq!(
            inv.slots[36..39]
                .iter()
                .map(|s| s.as_ref().unwrap().id)
                .collect::<Vec<_>>(),
            [374, 374, 325]
        );
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn damaged_duelists_drink_healing_harming_strength_and_weakness() -> Result<()> {
    timeout(Duration::from_secs(35), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            environment::supplies(
                &w,
                "first",
                [8.5, 4., 8.5],
                &[(276, 1, 0), (373, 1, 8197), (373, 1, 8204), (373, 1, 8201)],
            )?;
            environment::supplies(
                &w,
                "second",
                [10.5, 4., 8.5],
                &[(276, 1, 0), (373, 1, 8200)],
            )?;
        }
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "First").await?;
        let mut b = Peer::join(g.addr, "Second").await?;
        tokio::time::sleep(Duration::from_millis(3160)).await;
        b.attack(a.entity).await?;
        assert_eq!(a.health().await?.0, 13);
        use_held(&mut a, 1, 373, 8197).await?;
        assert_eq!(a.active_potion(6).await?, (0, 1));
        assert_eq!(a.health().await?.0, 19);
        use_held(&mut a, 2, 373, 8204).await?;
        assert_eq!(a.active_potion(7).await?, (0, 1));
        let next = a.health().await?.0;
        let hurt = if next > 14 { a.health().await?.0 } else { next };
        assert!((13..=14).contains(&hurt));
        b.status(a.entity, 2).await?;
        use_held(&mut a, 3, 373, 8201).await?;
        use_held(&mut b, 1, 373, 8200).await?;
        assert_eq!(a.active_potion(5).await?, (0, 3600));
        assert_eq!(b.active_potion(18).await?, (0, 1800));
        environment::held(&mut a, 0, 276, 0).await?;
        environment::held(&mut b, 0, 276, 0).await?;
        a.attack(b.entity).await?;
        assert_eq!(b.health().await?.0, 10);
        a.fence().await?;
        let before = a.vitals.unwrap().0;
        b.attack(a.entity).await?;
        assert_eq!(a.health().await?.0, before - 5);
        g.stop().await
    })
    .await?
}

#[tokio::test]
async fn poison_spares_the_last_heart_point_and_regeneration_restores_it() -> Result<()> {
    timeout(Duration::from_secs(28), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            environment::supplies(
                &w,
                "patient",
                [8.5, 4., 8.5],
                &[(373, 1, 8228), (335, 1, 0), (373, 1, 8225)],
            )?;
            let (pos, mut inv) = w.player("patient")?.unwrap();
            inv.life.health = 6;
            inv.life.food = 14;
            w.save_player("patient", &pos, &inv)?;
        }
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Patient").await?;
        let mut b = Peer::join(g.addr, "Medic").await?;
        tokio::time::sleep(Duration::from_millis(1800)).await;
        use_held(&mut a, 0, 373, 8228).await?;
        assert_eq!(a.active_potion(19).await?, (1, 450));
        b.field(a.entity, 8, 5149489).await?;
        for health in (1..6).rev() {
            assert_eq!(a.health().await?.0, health);
        }
        tokio::time::sleep(Duration::from_millis(1250)).await;
        a.fence().await?;
        assert_eq!(a.vitals.unwrap().0, 1);
        use_held(&mut a, 1, 335, 0).await?;
        b.field(a.entity, 8, 0).await?;
        use_held(&mut a, 2, 373, 8225).await?;
        assert_eq!(a.active_potion(10).await?, (1, 450));
        for health in 2..=4 {
            assert_eq!(a.health().await?.0, health);
        }
        b.field(a.entity, 8, 13458603).await?;
        g.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_fireproof_explorer_can_drink_milk_in_a_burning_hearth() -> Result<()> {
    timeout(Duration::from_secs(24), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[
                (environment::p(9, 3, 8), 87, 0),
                (environment::p(9, 4, 8), 51, 0),
            ])?;
            environment::supplies(
                &w,
                "explorer",
                [7.5, 4., 8.5],
                &[(373, 1, 8195), (335, 1, 0)],
            )?;
        }
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Explorer").await?;
        let mut b = Peer::join(g.addr, "Witness").await?;
        use_held(&mut a, 0, 373, 8195).await?;
        assert_eq!(a.active_potion(12).await?, (0, 3600));
        b.field(a.entity, 8, 14981690).await?;
        a.step([9.5, 4., 8.5], true).await?;
        b.field_matches(a.entity, 0, |flags| flags & 1 != 0).await?;
        tokio::time::sleep(Duration::from_millis(2100)).await;
        a.fence().await?;
        assert_eq!(a.vitals.unwrap().0, 20);
        use_held(&mut a, 1, 335, 0).await?;
        b.field(a.entity, 8, 0).await?;
        assert_eq!(a.health().await?.0, 19);
        b.status(a.entity, 2).await?;
        g.stop().await
    })
    .await?
}

#[tokio::test]
async fn dairy_farmers_collect_milk_and_stew_from_the_same_observed_animals() -> Result<()> {
    timeout(Duration::from_secs(22), async {
        async fn use_animal(p: &mut Peer, id: i32) -> Result<Vec<Stack>> {
            p.use_entity(id).await?;
            p.packet(0x68).await?;
            p.contents(0).await
        }
        async fn equipped(p: &mut Peer, id: i32, item: i16) -> Result<()> {
            loop {
                p.packet(5).await?;
                let who = p.socket.read_i32().await?;
                let slot = p.socket.read_i16().await?;
                let value = p.socket.read_i16().await?;
                let _damage = p.socket.read_i16().await?;
                if who == id && slot == 0 && value == item {
                    return Ok(());
                }
            }
        }
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            environment::supplies(
                &w,
                "farmer",
                [8.5, 4., 8.5],
                &[(383, 1, 92), (383, 1, 96), (325, 1, 0), (281, 2, 0)],
            )?;
            environment::supplies(&w, "cook", [8.5, 4., 9.5], &[(325, 1, 0), (281, 1, 0)])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Farmer").await?;
        let mut b = Peer::join(game.addr, "Cook").await?;
        for (slot, kind, x) in [(0, 92, 9), (1, 96, 10)] {
            environment::held(&mut a, slot, 383, kind).await?;
            a.use_face(x, 3, 8, 1).await?;
            let first = a.mob().await?;
            let second = b.mob().await?;
            assert_eq!(
                (first.kind, second.kind, first.id),
                (kind as u8, kind as u8, second.id)
            );
            if kind == 92 {
                environment::held(&mut a, 2, 325, 0).await?;
                let slots = use_animal(&mut a, first.id).await?;
                assert_eq!(slots[38], Some((335, 1, 0)));
                equipped(&mut b, a.entity, 335).await?;
            } else {
                let slots = use_animal(&mut b, first.id).await?;
                assert_eq!(slots[36], Some((335, 1, 0)));
                equipped(&mut a, b.entity, 335).await?;
                environment::held(&mut b, 1, 281, 0).await?;
                let slots = use_animal(&mut b, first.id).await?;
                assert_eq!(slots[37], Some((282, 1, 0)));
                equipped(&mut a, b.entity, 282).await?;
                environment::held(&mut a, 3, 281, 0).await?;
                let slots = use_animal(&mut a, first.id).await?;
                assert_eq!(slots[39], Some((281, 1, 0)));
                assert!(slots.contains(&Some((282, 1, 0))));
            }
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let b = Peer::join(game.addr, "Cook").await?;
        assert_eq!(b.hotbar, 335);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn weaker_or_shorter_doses_resend_the_retained_effect() -> Result<()> {
    timeout(Duration::from_secs(32), async {
        let dir = tempfile::tempdir()?;
        let doses = [
            (8258, 1, 0, 9600, 8171462),
            (8194, 1, 0, 9600, 8171462),
            (8226, 1, 1, 1800, 8171462),
            (8194, 1, 1, 1800, 8171462),
            (8266, 2, 0, 4800, 7379119),
            (8202, 2, 0, 4800, 7379119),
        ];
        {
            let world = World::open_mode(dir.path(), Some(Mode::Survival))?;
            environment::supplies(
                &world,
                "drinker",
                [8.5, 4., 8.5],
                &doses.map(|(damage, ..)| (373, 1, damage)),
            )?;
            environment::supplies(&world, "watcher", [8.5, 4., 10.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Drinker").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        for (i, (damage, status, amp, limit, color)) in doses.into_iter().enumerate() {
            // The status packet precedes the empty-bottle inventory sync.
            a.potions.remove(&(a.entity, status));
            use_held(&mut a, i as u8, 373, damage).await?;
            a.packet(0x68).await?;
            let slots = a.contents(0).await?;
            assert_eq!(slots[36 + i], Some((374, 1, 0)));
            let &(level, duration) = a
                .potions
                .get(&(a.entity, status))
                .expect("dose should refresh the displayed status");
            assert_eq!(level, amp);
            if i % 2 == 0 {
                assert_eq!(duration, limit);
            } else {
                assert!(duration < limit && duration > limit - 200);
            }
            b.field(a.entity, 8, color).await?;
            b.fence().await?;
            assert!(b.potions.is_empty());
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Drinker").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        assert_eq!(a.active_potion(1).await?.0, 1);
        assert_eq!(a.active_potion(2).await?.0, 0);
        b.field(a.entity, 8, 7379119).await?;
        game.stop().await
    })
    .await?
}
