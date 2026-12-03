//! Survival players, livestock and lookouts inside a storm's strike area.
use super::lightning::STRIKE;
use super::*;
use crate::{
    config::Mode,
    inventory::{Item, PlayerState},
    play::Pose,
    world::World,
};

#[tokio::test]
async fn sheltered_players_face_the_same_bolt_with_iron_a_potion_and_bare_hands() -> Result<()> {
    timeout(Duration::from_secs(25), async {
        let dir = tempfile::tempdir()?;
        weather::prepare(dir.path(), true, 12000)?;
        {
            let mut w = World::open(dir.path())?;
            let roof: Vec<_> = (12..=16)
                .flat_map(|x| (6..=10).map(move |z| (environment::p(x, 6, z), 20, 0)))
                .collect();
            w.fixture_blocks(&roof)?;
            for (name, x) in [
                ("walker", 13.5),
                ("smith", 14.5),
                ("brewer", 15.5),
                ("lookout", 8.5),
            ] {
                let mut inv = PlayerState::empty();
                inv.life.food = 16;
                if name == "smith" {
                    for (slot, id) in (5..9).zip(306..=309) {
                        inv.slots[slot] = Some(Item::new(id, 1, 0));
                    }
                }
                if name == "brewer" {
                    inv.slots[36] = Some(Item::new(373, 1, 8195));
                }
                w.save_player(
                    name,
                    &Pose {
                        pos: [x, 4., 8.5],
                        look: [0.; 2],
                    },
                    &inv,
                )?;
            }
        }
        let g = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(g.addr, "Walker").await?;
        let mut b = Peer::join(g.addr, "Smith").await?;
        let mut c = Peer::join(g.addr, "Brewer").await?;
        let mut d = Peer::join(g.addr, "Lookout").await?;
        environment::held(&mut c, 0, 373, 8195).await?;
        c.use_face(-1, 255, -1, 255).await?;
        c.active_potion(12).await?;
        d.field(c.entity, 8, 14981690).await?;
        tokio::time::sleep(Duration::from_millis(1700)).await;
        g.state.upgrade().unwrap().replay_lightning(STRIKE)?;
        let top = [15, 7, 8];
        let id = d.bolt(top).await?;
        for p in [&mut a, &mut b, &mut c] {
            assert_eq!(p.bolt(top).await?, id);
        }
        d.status(a.entity, 2).await?;
        d.status(b.entity, 2).await?;
        tokio::time::sleep(Duration::from_millis(1200)).await;
        for (p, hp) in [(&mut a, 15), (&mut b, 18), (&mut c, 20), (&mut d, 20)] {
            p.fence().await?;
            assert_eq!(p.vitals.unwrap().0, hp);
        }
        let (_, kit, _) = b.click(0, 9, 1, None, false).await?;
        for (slot, id) in (5..9).zip(306..=309) {
            assert_eq!(kit[slot], Some((id, 1, 1)));
        }
        g.stop().await?;
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_STORM_WALKER") {
            let out = Path::new(&dest);
            export_region_fixture(dir.path(), out)?;
            let mut inv = PlayerState::empty();
            inv.life.food = 16;
            World::open(out)?.save_player(
                "houseprobe",
                &Pose {
                    pos: [13.5, 4., 8.5],
                    look: [-90., -28.],
                },
                &inv,
            )?;
        }
        let g = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let b = Peer::join(g.addr, "Smith").await?;
        let a = Peer::join(g.addr, "Walker").await?;
        assert_eq!(a.vitals.unwrap().0, 15);
        assert_eq!(b.vitals.unwrap().0, 18);
        assert_eq!(b.initial_inventory[5..9], kit[5..9]);
        assert_eq!(b.at(15, 6, 8).id, 20);
        g.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_late_arrival_takes_a_second_flash_and_both_clients_see_the_field_fire_clear()
-> Result<()> {
    timeout(Duration::from_secs(25), async {
        let dir = tempfile::tempdir()?;
        weather::prepare(dir.path(), true, 12000)?;
        {
            let w = World::open(dir.path())?;
            for (name, x) in [("walker", 13.5), ("rescuer", 10.5), ("lookout", 40.5)] {
                let mut inv = PlayerState::empty();
                inv.life.food = 16;
                w.save_player(
                    name,
                    &Pose {
                        pos: [x, 4., 8.5],
                        look: [0.; 2],
                    },
                    &inv,
                )?;
            }
        }
        let g = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(g.addr, "Walker").await?;
        let mut b = Peer::join(g.addr, "Rescuer").await?;
        let mut d = Peer::join(g.addr, "Lookout").await?;
        tokio::time::sleep(Duration::from_millis(3150)).await;
        g.state.upgrade().unwrap().replay_lightning(STRIKE)?;
        let cell = [15, 4, 8];
        let id = b.bolt(cell).await?;
        b.step([13.5, 4., 9.5], true).await?;
        assert_eq!(a.bolt(cell).await?, id);
        assert_eq!(d.bolt(cell).await?, id);
        for p in [&mut a, &mut b] {
            p.expect_change(cell, 51, 0).await?;
        }
        d.status(a.entity, 2).await?;
        d.status(b.entity, 2).await?;
        d.status(a.entity, 2).await?;
        for p in [&mut a, &mut b] {
            p.expect_change(cell, 0, 0).await?;
            p.fence().await?;
        }
        assert!(matches!(a.vitals.unwrap().0, 5 | 10));
        assert!(matches!(b.vitals.unwrap().0, 10 | 15));
        assert_eq!(d.vitals.unwrap().0, 20);
        let late = Peer::join(g.addr, "Visitor").await?;
        assert_eq!(late.at(15, 4, 8).id, 0);
        g.stop().await
    })
    .await?
}

#[tokio::test]
async fn neighboring_livestock_keep_their_lightning_wounds_and_a_second_storm_finishes_the_hunt()
-> Result<()> {
    timeout(Duration::from_secs(25), async {
        let dir = tempfile::tempdir()?;
        weather::prepare(dir.path(), true, 12000)?;
        {
            let mut w = World::open(dir.path())?;
            let mut walls = Vec::new();
            for (x, z) in [(14, 7), (16, 9), (14, 11)] {
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    for y in [4, 5] {
                        walls.push((environment::p(x + dx, y, z + dz), 20, 0));
                    }
                }
            }
            walls.push((environment::p(15, 6, 8), 20, 0));
            w.fixture_blocks(&walls)?;
            for (name, x) in [("keeper", 13.5), ("witness", 11.5)] {
                environment::supplies(&w, name, [x, 4., 9.5], &[])?;
            }
        }
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Keeper").await?;
        let mut b = Peer::join(g.addr, "Witness").await?;
        let mut stock = Vec::new();
        for (kind, x, z) in [(92, 14, 7), (91, 16, 9), (93, 14, 11)] {
            a.select(383, kind).await?;
            a.use_face(x, 3, z, 1).await?;
            let animal = a.mob().await?;
            assert_eq!((animal.kind, b.mob().await?.id), (kind as u8, animal.id));
            stock.push(animal.id);
        }
        g.state.upgrade().unwrap().replay_lightning(STRIKE)?;
        for p in [&mut a, &mut b] {
            p.bolt([15, 7, 8]).await?;
            p.status(stock[0], 2).await?;
            p.status(stock[1], 2).await?;
        }
        tokio::time::sleep(Duration::from_millis(1150)).await;
        g.stop().await?;
        let first = splash::saved_creatures(dir.path(), (0, 0))?;
        let second = splash::saved_creatures(dir.path(), (1, 0))?;
        assert_eq!(first["Cow"].0, 5);
        assert_eq!(first["Chicken"].0, 4);
        assert_eq!(second["Sheep"].0, 3);
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Keeper").await?;
        let mut b = Peer::join(g.addr, "Witness").await?;
        let mut herd = std::collections::HashMap::new();
        for _ in 0..3 {
            let mob = a.mob().await?;
            herd.insert(mob.kind, mob.id);
        }
        g.state.upgrade().unwrap().replay_lightning(STRIKE)?;
        for p in [&mut a, &mut b] {
            p.bolt([15, 7, 8]).await?;
            p.status(herd[&92], 3).await?;
            p.status(herd[&91], 3).await?;
            p.spawned_item((35, 1, 0)).await?;
        }
        g.stop().await
    })
    .await?
}

#[tokio::test]
async fn rain_extinguishes_the_saved_lightning_fire_after_a_clean_restart() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let dir = tempfile::tempdir()?;
        weather::prepare(dir.path(), true, 12000)?;
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Keeper").await?;
        let mut b = Peer::join(g.addr, "Witness").await?;
        let cell = [15, 4, 8];
        g.state.upgrade().unwrap().replay_lightning(STRIKE)?;
        assert_eq!(a.bolt(cell).await?, b.bolt(cell).await?);
        for p in [&mut a, &mut b] {
            p.expect_change(cell, 51, 0).await?;
        }
        g.stop().await?;
        let g = Running::start(dir.path()).await?;
        let mut b = Peer::join(g.addr, "Witness").await?;
        let mut c = Peer::join(g.addr, "Visitor").await?;
        for p in [&mut b, &mut c] {
            assert_eq!(p.at(15, 4, 8).id, 51);
            p.expect_change(cell, 0, 0).await?;
            assert_eq!(p.at(15, 3, 8).id, 2);
        }
        g.stop().await
    })
    .await?
}
