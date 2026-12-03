//! Players shoot native enchanted bows, share impacts, and revisit lodged arrows.
use super::{
    archery::draw,
    enchanted_tools::{equip, tool},
    *,
};
use crate::{config::Mode, inventory::Item, world::World};

#[tokio::test]
async fn archers_compare_power_and_punch_on_a_target_watched_by_a_third_player() -> Result<()> {
    timeout(Duration::from_secs(28), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            equip(
                &w,
                "archer",
                [8.5, 4., 5.5],
                vec![
                    tool(261, &[])?,
                    tool(261, &[(48, 5)])?,
                    tool(261, &[(49, 2)])?,
                    Item::new(262, 3, 0),
                ],
            )?;
            equip(&w, "target", [8.5, 4., 8.5], vec![])?;
            equip(&w, "judge", [11.5, 4., 8.5], vec![])?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Archer").await?;
        let mut b = Peer::join(game.addr, "Target").await?;
        let mut c = Peer::join(game.addr, "Judge").await?;
        tokio::time::sleep(Duration::from_millis(3200)).await;
        let mut hp = 20;
        for slot in 0..3 {
            a.socket.write_all(&[16, 0, slot]).await?;
            draw(&mut a, 0., 405).await?;
            let shot = a.object(60, a.entity).await?;
            for q in [&mut b, &mut c] {
                assert_eq!(q.object(60, a.entity).await?, shot);
            }
            let next = b.health().await?.0;
            let damage = hp - next;
            if slot == 1 {
                assert!((4..=7).contains(&damage), "Power V dealt {damage}");
            } else {
                assert!((2..=3).contains(&damage), "ordinary arrow dealt {damage}");
            }
            hp = next;
            let velocity = b.velocity(b.entity).await?;
            let observed = c.velocity(b.entity).await?;
            assert_eq!(velocity, observed);
            if slot == 2 {
                assert!(
                    (6600..=7200).contains(&velocity[2]),
                    "Punch II {velocity:?}"
                );
                assert!((2900..=3080).contains(&velocity[1]));
            } else {
                assert!((1500..=1900).contains(&velocity[2]));
            }
            tokio::time::sleep(Duration::from_millis(570)).await;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Archer").await?;
        let (_, slots, _) = a.click(0, 9, 1, None, false).await?;
        assert_eq!(
            &slots[36..40],
            &[
                Some((261, 1, 1)),
                Some((261, 1, 1)),
                Some((261, 1, 1)),
                None
            ]
        );
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_flame_arrow_ignites_a_player_water_puts_it_out_and_an_observer_tracks_both() -> Result<()>
{
    timeout(Duration::from_secs(26), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[(environment::p(10, 3, 8), 9, 0)])?;
            equip(
                &w,
                "ranger",
                [8.5, 4., 5.5],
                vec![tool(261, &[(50, 1)])?, Item::new(262, 1, 0)],
            )?;
            equip(&w, "wader", [8.5, 4., 8.5], vec![])?;
            let (pose, mut wader) = w.player("wader")?.unwrap();
            wader.life.food = 16;
            w.save_player("wader", &pose, &wader)?;
            equip(&w, "lookout", [12.5, 4., 9.5], vec![])?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Ranger").await?;
        let mut b = Peer::join(game.addr, "Wader").await?;
        let mut c = Peer::join(game.addr, "Lookout").await?;
        tokio::time::sleep(Duration::from_millis(3200)).await;
        draw(&mut a, 0., 405).await?;
        let shot = c.object(60, a.entity).await?;
        c.field(shot.id, 0, 1).await?;
        let first = b.health().await?.0;
        assert!((17..=18).contains(&first));
        for p in [&mut a, &mut c] {
            p.field(b.entity, 0, 1).await?;
        }
        let burn = b.health().await?.0;
        assert_eq!(burn, first - 1);
        b.travel([10.5, 3.2, 8.5], false).await?;
        for p in [&mut a, &mut c] {
            p.field(b.entity, 0, 0).await?;
        }
        tokio::time::sleep(Duration::from_millis(1250)).await;
        b.fence().await?;
        assert!(b.vitals.unwrap().0 >= burn);
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let b = Peer::join(game.addr, "Wader").await?;
        assert!(b.vitals.unwrap().0 >= burn);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn an_infinity_archer_borrows_one_arrow_and_visits_the_uncollectible_shot_after_restart()
-> Result<()> {
    timeout(Duration::from_secs(23), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            let mut wall = vec![(environment::p(10, 4, 6), 54, 2)];
            for x in 7..=9 {
                for y in 4..=7 {
                    wall.push((environment::p(x, y, 15), 4, 0));
                }
            }
            w.fixture_blocks(&wall)?;
            equip(
                &w,
                "archer",
                [8.5, 4., 5.5],
                vec![tool(261, &[(48, 4), (49, 2), (50, 1), (51, 1)])?],
            )?;
            equip(&w, "fletcher", [11.5, 4., 6.5], vec![Item::new(262, 1, 0)])?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Archer").await?;
        let mut b = Peer::join(game.addr, "Fletcher").await?;
        draw(&mut a, 0., 500).await?;
        b.fence().await?;
        assert!(!b.objects.iter().any(|o| o.kind == 60));
        let (w, s) = a.open_container([10, 4, 6], 0, 27).await?;
        assert_eq!(s[54], Some((261, 1, 0)));
        let (v, _) = b.open_container([10, 4, 6], 0, 27).await?;
        assert!(b.click(v, 54, 1, Some((262, 1, 0)), false).await?.0);
        assert!(b.click(v, 0, 2, None, false).await?.0);
        loop {
            a.packet(104).await?;
            if a.contents(w).await?[0].is_some() {
                break;
            }
        }
        assert!(a.click(w, 0, 1, Some((262, 1, 0)), false).await?.0);
        assert!(a.click(w, 55, 2, None, false).await?.0);
        a.socket.write_all(&[101, w]).await?;
        b.socket.write_all(&[101, v]).await?;
        draw(&mut a, 0., 1050).await?;
        let shot = a.object(60, a.entity).await?;
        assert_eq!(b.object(60, a.entity).await?, shot);
        for p in [&mut a, &mut b] {
            p.field(shot.id, 0, 1).await?;
            p.mob_position(shot.id, |pos| pos[2] >= 15 * 32 - 2).await?;
        }
        let embedded = a.movement[&shot.id];
        assert_eq!(
            embedded[2],
            15 * 32 - 2,
            "arrow should protrude from the near face"
        );
        game.stop().await?;
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_ENCHANTED_ARROW") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Archer").await?;
        let mut b = Peer::join(game.addr, "Fletcher").await?;
        let restored = b.object_at(60, embedded).await?;
        a.object_at(60, embedded).await?;
        b.fence().await?;
        assert_ne!(b.fields.get(&restored.id).and_then(|f| f.get(&0)), Some(&1));
        b.travel(
            [
                f64::from(embedded[0]) / 32.,
                4.,
                f64::from(embedded[2]) / 32. - 0.5,
            ],
            false,
        )
        .await?;
        tokio::time::sleep(Duration::from_millis(600)).await;
        b.fence().await?;
        assert!(!b.removed.contains(&restored.id));
        let (_, bag, _) = b.click(0, 9, 1, None, false).await?;
        assert!(!bag.iter().flatten().any(|s| s.0 == 262));
        let (_, bag, _) = a.click(0, 9, 1, None, false).await?;
        assert_eq!(&bag[36..38], &[Some((261, 1, 1)), Some((262, 1, 0))]);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn two_hunters_rejoin_a_burning_chicken_and_find_cooked_meat_after_its_death() -> Result<()> {
    timeout(Duration::from_secs(26), async {
        let dir = tempfile::tempdir()?;
        encounters::seed_entities(
            dir.path(),
            vec![encounters::native_mob(
                "Chicken",
                [8.5, 4., 11.5],
                &[("Health", fastnbt::Value::Short(4))],
            )],
        )?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            let mut pen = Vec::new();
            for (x, z) in [(7, 11), (9, 11), (8, 10), (8, 12)] {
                for y in [4, 5] {
                    pen.push((environment::p(x, y, z), 20, 0));
                }
            }
            // The open roof gives the archer on the scaffold a clear shot into the pen.
            pen.push((environment::p(8, 6, 10), 5, 0));
            w.fixture_blocks(&pen)?;
            equip(
                &w,
                "hunter",
                [8.5, 7., 10.875],
                vec![tool(261, &[(50, 1)])?, Item::new(262, 1, 0)],
            )?;
            equip(&w, "partner", [12.5, 4., 10.5], vec![])?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Hunter").await?;
        let mut b = Peer::join(game.addr, "Partner").await?;
        let chicken = b.mob().await?;
        assert_eq!(chicken.kind, 93);
        a.hotbar = 261;
        a.use_face(-1, 255, -1, 255).await?;
        tokio::time::sleep(Duration::from_millis(400)).await;
        a.fence().await?;
        let pos = a.movement[&chicken.id].map(|p| f64::from(p) / 32.);
        let dx = pos[0] - a.pos[0];
        let dz = pos[2] - a.pos[2];
        let mut look = vec![12];
        look.extend(((-dx.atan2(dz)).to_degrees() as f32).to_be_bytes());
        look.extend(
            (((a.pos[1] + 1.52 - pos[1] - 0.44)
                .atan2(dx.hypot(dz))
                .to_degrees()
                - 3.) as f32)
                .to_be_bytes(),
        );
        look.push(1);
        a.socket.write_all(&look).await?;
        a.dig_status(0, 0, 0, 5).await?;
        for peer in [&mut a, &mut b] {
            peer.status(chicken.id, 2).await?;
            peer.field(chicken.id, 0, 1).await?;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Hunter").await?;
        let mut b = Peer::join(game.addr, "Partner").await?;
        let cooked = a.spawned_item((366, 1, 0)).await?;
        let partner = b.spawned_item((366, 1, 0)).await?;
        assert_eq!(partner.0, cooked.0);
        assert_eq!((partner.1[0], partner.1[2]), (cooked.1[0], cooked.1[2]));
        assert!(b.observed_drops(365).await?.is_empty());
        game.stop().await?;
        let w = World::open(dir.path())?;
        assert_eq!(
            w.player("hunter")?.unwrap().1.slots[36]
                .as_ref()
                .unwrap()
                .damage,
            1
        );
        Ok(())
    })
    .await?
}
