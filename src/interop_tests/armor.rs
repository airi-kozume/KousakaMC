//! Make and wear armor through real windows. Other players inspect equipment and hit it.
use super::*;
use crate::{
    config::Mode,
    inventory::{Item, PlayerState},
    play::Pose,
    world::World,
};

fn kit(w: &World, name: &str, pos: [f64; 3], items: &[(usize, i16, i8, i16)]) -> Result<()> {
    let mut state = PlayerState::empty();
    state.life.food = 16;
    for &(slot, id, n, wear) in items {
        state.slots[slot] = Some(Item::new(id, n, wear));
    }
    w.save_player(
        &name.to_ascii_lowercase(),
        &Pose { pos, look: [0.; 2] },
        &state,
    )
}

#[tokio::test]
async fn an_armorer_crafts_a_diamond_chestplate_wears_it_in_a_duel_and_passes_it_on() -> Result<()>
{
    timeout(Duration::from_secs(24), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[
                (environment::p(7, 4, 8), 58, 0),
                (environment::p(10, 4, 8), 54, 2),
            ])?;
            kit(&w, "smith", [8.5, 4., 8.5], &[(36, 264, 8, 0)])?;
            kit(&w, "duelist", [8.5, 4., 6.5], &[(36, 276, 1, 0)])?;
            kit(&w, "apprentice", [9.5, 4., 8.5], &[])?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Smith").await?;
        let mut b = Peer::join(game.addr, "Duelist").await?;
        let (w, _) = a.open_container([7, 4, 8], 1, 9).await?;
        assert!(a.click(w, 37, 1, Some((264, 8, 0)), false).await?.0);
        let mut seq = 1;
        for cell in [1, 3, 4, 5, 6, 7, 8, 9] {
            seq += 1;
            assert!(a.click(w, cell, seq, None, true).await?.0);
        }
        assert!(a.click(w, 0, 11, Some((311, 1, 0)), false).await?.0);
        assert!(a.click(w, 37, 12, None, false).await?.0);
        a.socket.write_all(&[101, w]).await?;
        assert!(a.click(0, 36, 13, Some((311, 1, 0)), false).await?.0);
        assert!(a.click(0, 6, 14, None, false).await?.0);
        b.equipped(a.entity, 3, (311, 0)).await?;
        tokio::time::sleep(Duration::from_millis(3110)).await;
        for hp in [16, 11] {
            b.attack(a.entity).await?;
            assert_eq!(a.health().await?.0, hp);
            b.status(a.entity, 2).await?;
            tokio::time::sleep(Duration::from_millis(555)).await;
        }
        assert_eq!(b.equipment.get(&(a.entity, 3)), Some(&(311, 0)));
        let mut c = Peer::join(game.addr, "Apprentice").await?;
        c.equipped(a.entity, 3, (311, 2)).await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Smith").await?;
        let mut c = Peer::join(game.addr, "Apprentice").await?;
        c.equipped(a.entity, 3, (311, 2)).await?;
        assert!(a.click(0, 6, 1, Some((311, 1, 2)), false).await?.0);
        assert!(a.click(0, 36, 2, None, false).await?.0);
        c.equipped(a.entity, 3, (-1, 0)).await?;
        let (w, _) = a.open_container([10, 4, 8], 0, 27).await?;
        assert!(a.click(w, 54, 3, Some((311, 1, 2)), false).await?.0);
        assert!(a.click(w, 0, 4, None, false).await?.0);
        let (w, _) = c.open_container([10, 4, 8], 0, 27).await?;
        assert!(c.click(w, 0, 1, Some((311, 1, 2)), false).await?.0);
        assert!(c.click(w, 54, 2, None, false).await?.0);
        c.socket.write_all(&[101, w]).await?;
        assert!(c.click(0, 36, 3, Some((311, 1, 2)), false).await?.0);
        assert!(c.click(0, 6, 4, None, false).await?.0);
        a.equipped(c.entity, 3, (311, 2)).await?;
        game.stop().await?;
        let w = World::open(dir.path())?;
        assert_eq!(
            w.player("apprentice")?.unwrap().1.slots[6]
                .as_ref()
                .unwrap()
                .damage,
            2
        );
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn smiths_compare_armor_materials_and_a_pumpkin_in_a_survival_training_yard() -> Result<()> {
    timeout(Duration::from_secs(26), async {
        let dir = tempfile::tempdir()?;
        let materials = [
            ("Hide", 298, 5),
            ("Chain", 302, 3),
            ("Iron", 306, 2),
            ("Gem", 310, 1),
            ("Gold", 314, 3),
            ("Pumpkin", 86, 7),
        ];
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            kit(&w, "trainer", [8.5, 4., 6.5], &[(36, 276, 1, 0)])?;
            for (i, &(name, base, _)) in materials.iter().enumerate() {
                let armor = if base == 86 {
                    vec![(5, 86, 1, 0)]
                } else {
                    (0..4).map(|n| (n + 5, base + n as i16, 1, 0)).collect()
                };
                kit(&w, name, [5.5 + i as f64, 4., 8.5], &armor)?;
            }
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Trainer").await?;
        let mut targets = Vec::new();
        for (name, _, _) in &materials {
            targets.push(Peer::join(game.addr, name).await?);
        }
        tokio::time::sleep(Duration::from_millis(3110)).await;
        for (b, &(_, base, damage)) in targets.iter_mut().zip(&materials) {
            eprintln!(
                "Training trial {:?} recipient {:?} at {:?}, helmet {base}, attacker {:?}",
                b.entity, b.vitals, b.pos, a.pos
            );
            a.equipped(b.entity, 4, (base, 0)).await?;
            a.attack(b.entity).await?;
            assert_eq!(b.health().await?.0, 20 - damage);
            a.status(b.entity, 2).await?;
            let (_, slots, _) = b.click(0, 9, 1, None, false).await?;
            assert_eq!(slots[5], Some((base, 1, i16::from(base != 86))));
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_battered_chestplate_stops_the_last_blow_then_breaks_in_front_of_an_observer()
-> Result<()> {
    timeout(Duration::from_secs(17), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            kit(&w, "guard", [8.5, 4., 8.5], &[(6, 311, 1, 527)])?;
            kit(&w, "fighter", [8.5, 4., 6.5], &[(36, 276, 1, 0)])?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut b = Peer::join(game.addr, "Guard").await?;
        let mut a = Peer::join(game.addr, "Fighter").await?;
        a.equipped(b.entity, 3, (311, 527)).await?;
        tokio::time::sleep(Duration::from_millis(3110)).await;
        for (seq, hp, armor) in [(1, 16, Some((311, 1, 528))), (2, 11, None), (3, 4, None)] {
            a.attack(b.entity).await?;
            assert_eq!(b.health().await?.0, hp);
            let (_, slots, _) = b.click(0, 9, seq, None, false).await?;
            assert_eq!(slots[6], armor);
            if seq == 2 {
                a.equipped(b.entity, 3, (-1, 0)).await?;
            }
            tokio::time::sleep(Duration::from_millis(555)).await;
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_bowyer_shoots_plate_armor_before_the_wearer_steps_off_a_tower() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            let pillar = (4..14)
                .map(|y| (environment::p(10, y, 8), 4, 0))
                .collect::<Vec<_>>();
            w.fixture_blocks(&pillar)?;
            kit(
                &w,
                "bowyer",
                [8.5, 4., 5.5],
                &[(36, 261, 1, 0), (37, 262, 2, 0)],
            )?;
            kit(
                &w,
                "guard",
                [8.5, 4., 8.5],
                &[
                    (5, 310, 1, 0),
                    (6, 311, 1, 0),
                    (7, 312, 1, 0),
                    (8, 313, 1, 0),
                ],
            )?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Bowyer").await?;
        let mut b = Peer::join(game.addr, "Guard").await?;
        a.equipped(b.entity, 3, (311, 0)).await?;
        tokio::time::sleep(Duration::from_millis(3120)).await;
        archery::draw(&mut a, 0., 1050).await?;
        let arrow = a.object(60, a.entity).await?;
        assert_eq!(b.object(60, a.entity).await?, arrow);
        a.status(b.entity, 2).await?;
        b.status(b.entity, 2).await?;
        b.fence().await?;
        let before = b.vitals.unwrap().0;
        assert!((18..=19).contains(&before), "plate wearer at {before}");
        let (_, gear, _) = b.click(0, 9, 1, None, false).await?;
        assert!(gear[5..9].iter().flatten().all(|s| (1..=2).contains(&s.2)));
        b.travel([10.5, 14., 8.5], false).await?;
        b.step([11.5, 14., 8.5], false).await?;
        for y in (5..14).rev() {
            b.step([11.5, f64::from(y), 8.5], false).await?;
            tokio::time::sleep(Duration::from_millis(55)).await;
        }
        b.step([11.5, 4., 8.5], true).await?;
        assert_eq!(b.health().await?.0, before - 6);
        a.status(b.entity, 2).await?;
        let (_, after, _) = b.click(0, 9, 2, None, false).await?;
        assert_eq!(after[5..9], gear[5..9]);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_survival_player_equips_one_pumpkin_from_a_stack_and_returns_to_the_same_outfit()
-> Result<()> {
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            kit(
                &w,
                "wearer",
                [8.5, 4., 8.5],
                &[(36, 311, 1, 0), (37, 86, 4, 0)],
            )?;
            kit(&w, "friend", [9.5, 4., 8.5], &[])?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Wearer").await?;
        let mut b = Peer::join(game.addr, "Friend").await?;
        a.use_face(-1, 255, -1, 255).await?;
        let (_, bag, _) = a
            .click_mode(0, 36, 1, Some((311, 1, 0)), false, true)
            .await?;
        assert_eq!((bag[6], bag[9], bag[36]), (None, Some((311, 1, 0)), None));
        assert!(a.click(0, 37, 2, Some((86, 4, 0)), false).await?.0);
        let (_, bag, cursor) = a.click(0, 5, 3, None, false).await?;
        assert_eq!((bag[5], cursor), (Some((86, 1, 0)), Some((86, 3, 0))));
        assert!(a.click(0, 37, 4, None, false).await?.0);
        b.equipped(a.entity, 4, (86, 0)).await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Wearer").await?;
        let mut b = Peer::join(game.addr, "Friend").await?;
        b.equipped(a.entity, 4, (86, 0)).await?;
        let (_, bag, _) = a.click(0, 38, 1, None, false).await?;
        assert_eq!(
            (bag[5], bag[9], bag[37]),
            (Some((86, 1, 0)), Some((311, 1, 0)), Some((86, 3, 0)))
        );
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn shift_click_moves_armor_to_the_pack_until_equipped_by_hand() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        let items = [86, 310, 311, 312, 313, 306];
        {
            let world = World::open_mode(dir.path(), Some(Mode::Survival))?;
            environment::supplies(
                &world,
                "tailor",
                [15.5, 4., 8.5],
                &items.map(|id| (id, 1, 0)),
            )?;
            environment::supplies(&world, "watcher", [16.5, 4., 8.5], &[])?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Tailor").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        for (i, id) in items.into_iter().enumerate() {
            let item = Some((id, 1, 0));
            let n = i as i16;
            let (ok, slots, cursor) = a.click_mode(0, 36 + n, 1 + n, item, false, true).await?;
            assert!(ok && cursor.is_none());
            assert_eq!(slots[9 + i], item);
            assert_eq!(slots[5..9], [None; 4]);
        }
        for (i, id) in items.into_iter().enumerate() {
            let n = i as i16;
            assert!(
                a.click(0, 9 + n, 10 + 2 * n, Some((id, 1, 0)), false)
                    .await?
                    .0
            );
            let armor = (1..=4).contains(&n);
            let dest = if armor { 4 + n } else { 36 + n };
            assert!(a.click(0, dest, 11 + 2 * n, None, false).await?.0);
            if armor {
                b.equipped(a.entity, 5 - n, (id, 0)).await?;
            }
        }
        for (i, &id) in items[1..5].iter().enumerate() {
            let n = i as i16;
            let item = Some((id, 1, 0));
            let (ok, slots, _) = a.click_mode(0, 5 + n, 30 + n, item, false, true).await?;
            assert!(ok);
            assert_eq!(slots[9], item);
            b.equipped(a.entity, 4 - n, (-1, 0)).await?;
            assert!(a.click(0, 9, 40 + 2 * n, item, false).await?.0);
            assert!(a.click(0, 37 + n, 41 + 2 * n, None, false).await?.0);
        }
        game.stop().await
    })
    .await?
}
