//! Heavily armored and lightly armored clients face the same hazards.
use super::{enchanted_tools::tool, *};
use crate::{
    config::Mode,
    inventory::{Item, PlayerState},
    play::Pose,
    world::World,
};

fn stage(w: &World, name: &str, pos: [f64; 3], kit: Vec<(usize, Item)>) -> Result<()> {
    let mut state = PlayerState::empty();
    state.life.food = 16;
    for (slot, item) in kit {
        state.slots[slot] = Some(item);
    }
    w.save_player(
        &name.to_ascii_lowercase(),
        &Pose { pos, look: [0.; 2] },
        &state,
    )
}

#[tokio::test]
async fn four_climbers_compare_protection_on_the_same_drop_and_rejoin_with_unworn_boots()
-> Result<()> {
    timeout(Duration::from_secs(24), async {
        let dir = tempfile::tempdir()?;
        let group = [
            ("Climber", vec![], 12, 12),
            ("Scout", vec![(0, 4)], 6, 9),
            ("Guide", vec![(2, 4)], 2, 6),
            ("Archer", vec![(4, 4)], 12, 12),
        ];
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            let ledge = (6..=9)
                .flat_map(|x| (4..20).map(move |y| (environment::p(x, y, 8), 4, 0)))
                .collect::<Vec<_>>();
            w.fixture_blocks(&ledge)?;
            for (i, (name, ench, _, _)) in group.iter().enumerate() {
                stage(
                    &w,
                    name,
                    [6.5 + i as f64, 20., 8.5],
                    vec![(8, tool(313, ench)?)],
                )?;
            }
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut climbers = Vec::new();
        for (name, _, _, _) in &group {
            climbers.push(Peer::join(game.addr, name).await?);
        }
        let mut watcher = Peer::join(game.addr, "Watcher").await?;
        tokio::time::sleep(Duration::from_millis(3110)).await;
        for b in &mut climbers {
            b.step([b.pos[0], 20., 9.5], false).await?;
        }
        for y in (4..20).rev() {
            for b in &mut climbers {
                b.step([b.pos[0], f64::from(y), 9.5], y == 4).await?;
            }
            tokio::time::sleep(Duration::from_millis(52)).await;
        }
        let mut end = vec![];
        for (b, (name, _, lo, hi)) in climbers.iter_mut().zip(&group) {
            let hp = b.health().await?.0;
            assert!(
                (*lo..=*hi).contains(&(20 - hp)),
                "{name} received {} fall damage",
                20 - hp
            );
            watcher.status(b.entity, 2).await?;
            let (_, bag, _) = b.click(0, 9, 1, None, false).await?;
            assert_eq!(bag[8], Some((313, 1, 0)));
            end.push(hp);
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        for ((name, _, _, _), hp) in group.iter().zip(end) {
            assert_eq!(Peer::join(game.addr, name).await?.vitals.unwrap().0, hp);
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_bowyer_compares_projectile_protection_with_plain_and_fireproof_chestplates() -> Result<()>
{
    timeout(Duration::from_secs(22), async {
        let dir = tempfile::tempdir()?;
        let targets = [
            ("Guard", vec![]),
            ("Ranger", vec![(4, 4)]),
            ("Smith", vec![(1, 4)]),
        ];
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            stage(
                &w,
                "Bowyer",
                [5.5, 4., 5.5],
                vec![(36, tool(261, &[(48, 4)])?), (37, Item::new(262, 3, 0))],
            )?;
            for (i, (n, ench)) in targets.iter().enumerate() {
                stage(
                    &w,
                    n,
                    [5.5 + 3. * i as f64, 4., 9.5],
                    vec![(6, tool(311, ench)?)],
                )?;
            }
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Bowyer").await?;
        let mut peers = Vec::new();
        for (n, _) in &targets {
            peers.push(Peer::join(game.addr, n).await?);
        }
        tokio::time::sleep(Duration::from_millis(3110)).await;
        let mut losses = vec![];
        let mut shots = Vec::new();
        for b in &mut peers {
            a.travel([b.pos[0], 4., 5.5], false).await?;
            // Every target can see the earlier lanes. Drain those spawns
            // before matching this lane's projectile by owner and kind.
            a.fence().await?;
            b.fence().await?;
            let earlier = b
                .objects
                .iter()
                .filter(|o| o.kind == 60 && o.owner == a.entity)
                .map(|o| o.id)
                .collect::<Vec<_>>();
            assert_eq!(earlier, shots);
            a.objects.clear();
            b.objects.clear();
            assert_eq!(b.vitals.take().unwrap().0, 20);
            archery::draw(&mut a, 0., 805).await?;
            let shot = a.object(60, a.entity).await?;
            assert_eq!(b.object(60, a.entity).await?, shot);
            assert!(!shots.contains(&shot.id), "repeated projectile {shot:?}");
            shots.push(shot.id);
            // A direct health update can precede the broadcast object packet.
            // Only a packet received since the checkpoint can fill vitals.
            let hp = match b.vitals {
                Some((hp, _, _)) => hp,
                None => b.health().await?.0,
            };
            eprintln!("Target {} saw {shot:?}, health {hp}", b.entity);
            a.status(b.entity, 2).await?;
            let (_, bag, _) = b.click(0, 9, 1, None, false).await?;
            assert!(bag[6].unwrap().2 > 0);
            losses.push(20 - hp);
        }
        assert!((3..=6).contains(&losses[1]), "{losses:?}");
        assert!(losses[0] > losses[1] && losses[2] > losses[1], "{losses:?}");
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn two_divers_mine_the_same_stone_on_the_seabed_and_while_treading_water() -> Result<()> {
    timeout(Duration::from_secs(25), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            let mut blocks = vec![];
            for x in 3..=13 {
                for z in 4..=10 {
                    for y in 4..=6 {
                        blocks.push((
                            environment::p(x, y, z),
                            if x == 3 || x == 13 || z == 4 || z == 10 {
                                20
                            } else {
                                9
                            },
                            0,
                        ));
                    }
                }
            }
            for x in [6, 10] {
                for z in [7, 8] {
                    blocks.push((environment::p(x, 3, z), 1, 0));
                }
            }
            w.fixture_blocks(&blocks)?;
            stage(&w, "Diver", [6.5, 4., 6.5], vec![(36, tool(278, &[])?)])?;
            stage(
                &w,
                "Miner",
                [10.5, 4., 6.5],
                vec![(36, tool(278, &[])?), (5, tool(310, &[(5, 3), (6, 1)])?)],
            )?;
        }
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_DIVE_WORLD") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Diver").await?;
        let mut b = Peer::join(game.addr, "Miner").await?;
        let mut c = Peer::join(game.addr, "Surveyor").await?;
        for (z, y, floating) in [(7, 4., false), (8, 4.5, true)] {
            for p in [&mut a, &mut b] {
                p.step([p.pos[0], y, 6.5], !floating).await?;
                p.fence().await?;
            }
            let start = tokio::time::Instant::now();
            for (p, x) in [(&mut a, 6), (&mut b, 10)] {
                p.dig(x, 3, z).await?;
                p.dig_status(x, 3, z, 2).await?;
            }
            c.expect_change([10, 3, z], 0, 0).await?;
            let fast = start.elapsed();
            c.expect_change([6, 3, z], 0, 0).await?;
            let slow = start.elapsed();
            if floating {
                assert!(
                    (Duration::from_millis(1200)..Duration::from_secs(3)).contains(&fast),
                    "{fast:?}"
                );
                assert!(
                    (Duration::from_secs(6)..Duration::from_secs(10)).contains(&slow),
                    "{slow:?}"
                );
            } else {
                assert!(fast < Duration::from_millis(900), "{fast:?}");
                assert!(
                    (Duration::from_millis(1100)..Duration::from_secs(3)).contains(&slow),
                    "{slow:?}"
                );
            }
            for p in [&mut a, &mut b] {
                p.expect_change([6, 3, z], 0, 0).await?;
                p.expect_change([10, 3, z], 0, 0).await?;
            }
        }
        c.fence().await?;
        let plain = c.fields[&a.entity][&1];
        let extended = c.fields[&b.entity][&1];
        assert!(extended > plain + 60, "air {plain} / {extended}");
        a.step([6.5, 6., 6.5], false).await?;
        b.step([10.5, 6., 6.5], false).await?;
        c.field(a.entity, 1, 300).await?;
        c.field(b.entity, 1, 300).await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut b = Peer::join(game.addr, "Miner").await?;
        let (_, bag, _) = b.click(0, 9, 1, None, false).await?;
        assert_eq!((bag[5], bag[36]), (Some((310, 1, 0)), Some((278, 1, 2))));
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn the_same_creeper_blast_hits_three_armored_players_and_only_blast_protection_helps()
-> Result<()> {
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        let group = [
            ("Keeper", vec![]),
            ("Miner", vec![(3, 4)]),
            ("Archer", vec![(4, 4)]),
        ];
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            for (name, effects) in &group {
                let mut kit = vec![
                    (5, tool(310, &[])?),
                    (6, tool(311, effects)?),
                    (7, tool(312, &[])?),
                    (8, tool(313, &[])?),
                ];
                if *name == "Keeper" {
                    kit.push((36, Item::new(383, 1, 50)));
                }
                stage(&w, name, [9.5, 4., 8.5], kit)?;
            }
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut clients = vec![];
        for (name, _) in &group {
            clients.push(Peer::join(game.addr, name).await?);
        }
        tokio::time::sleep(Duration::from_millis(3110)).await;
        clients[0].use_face(10, 3, 8, 1).await?;
        let mut blast = None;
        let mut losses = vec![];
        for b in &mut clients {
            let m = b.mob().await?;
            assert_eq!(m.kind, 50);
            let seen = b.blast().await?;
            if let Some(first) = &blast {
                assert_eq!(first, &seen);
            } else {
                blast = Some(seen);
            }
            b.status(b.entity, 2).await?;
            b.fence().await?;
            losses.push(20 - b.vitals.unwrap().0);
        }
        assert_eq!(losses[0], losses[2], "{losses:?}");
        assert!(losses[1] < losses[0], "{losses:?}");
        game.stop().await?;
        let w = World::open(dir.path())?;
        for (name, _) in &group {
            assert!(
                w.player(&name.to_ascii_lowercase())?.unwrap().1.slots[6]
                    .as_ref()
                    .unwrap()
                    .damage
                    > 0
            );
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn fire_protection_reduces_a_swords_afterburn_while_both_players_keep_burning() -> Result<()>
{
    timeout(Duration::from_secs(23), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            stage(
                &w,
                "Fencer",
                [8.5, 4., 6.5],
                vec![(36, tool(268, &[(20, 2)])?)],
            )?;
            stage(
                &w,
                "Guard",
                [7.5, 4., 8.5],
                vec![(6, tool(311, &[(4, 4)])?)],
            )?;
            stage(
                &w,
                "Smith",
                [9.5, 4., 8.5],
                vec![(6, tool(311, &[(1, 4)])?)],
            )?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Fencer").await?;
        let mut b = Peer::join(game.addr, "Guard").await?;
        let mut c = Peer::join(game.addr, "Smith").await?;
        tokio::time::sleep(Duration::from_millis(3110)).await;
        for p in [&mut b, &mut c] {
            a.attack(p.entity).await?;
            assert_eq!(p.health().await?.0, 18);
            a.field(p.entity, 0, 1).await?;
        }
        tokio::time::sleep(Duration::from_secs(4)).await;
        for p in [&mut b, &mut c] {
            p.fence().await?;
            assert_eq!(p.fields[&p.entity][&0] & 1, 1);
        }
        for p in [&mut b, &mut c] {
            a.field(p.entity, 0, 0).await?;
            p.fence().await?;
            let (_, bag, _) = p.click(0, 9, 1, None, false).await?;
            assert_eq!(bag[6], Some((311, 1, 1)));
        }
        assert!(
            c.vitals.unwrap().0 > b.vitals.unwrap().0,
            "ordinary {:?} warded {:?}",
            b.vitals,
            c.vitals
        );
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn both_fire_and_projectile_protection_reduce_a_dispenser_fireball() -> Result<()> {
    timeout(Duration::from_secs(30), async {
        let dir = tempfile::tempdir()?;
        let targets = [
            ("Plain", vec![], vec![], 16..=16),
            ("Blast", vec![(3, 4)], vec![(3, 4)], 16..=16),
            ("Ember", vec![(1, 4)], vec![(1, 4)], 18..=19),
            ("Arrow", vec![(4, 4)], vec![(4, 4)], 18..=19),
            ("Mixed", vec![(1, 4)], vec![(4, 4)], 18..=19),
        ];
        let count = targets.len() as i8;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            environment::supplies(
                &w,
                "setter",
                [8.5, 4., 7.5],
                &[(23, 1, 0), (69, 1, 0), (385, count, 0)],
            )?;
            for (i, (name, cap, boots, _)) in targets.iter().enumerate() {
                stage(
                    &w,
                    name,
                    [12.5, 4., 8.5 - i as f64],
                    vec![(5, tool(298, cap)?), (8, tool(301, boots)?)],
                )?;
            }
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Setter").await?;
        let mut players = vec![];
        for (name, ..) in &targets {
            players.push(Peer::join(game.addr, name).await?);
        }
        redstone::face(&mut a, 90.).await?;
        a.use_face(9, 3, 9, 1).await?;
        a.expect_change([9, 4, 9], 23, 5).await?;
        environment::held(&mut a, 1, 69, 0).await?;
        a.use_face(9, 3, 10, 1).await?;
        let initial = a.change_at([9, 4, 10], 69).await?;
        a.hotbar = -1;
        let (window, _) = a.open_container([9, 4, 9], 3, 9).await?;
        assert!(
            a.click(window, 38, 1, Some((385, count, 0)), false)
                .await?
                .0
        );
        assert!(a.click(window, 4, 2, None, false).await?.0);
        a.socket.write_all(&[101, window]).await?;
        tokio::time::sleep(Duration::from_millis(3150)).await;
        for ((name, _, _, expected), b) in targets.iter().zip(players.iter_mut()) {
            b.travel([12.5, 4., 9.5], false).await?;
            b.fence().await?;
            a.use_face(9, 4, 10, 1).await?;
            a.expect_change([9, 4, 10], 69, initial | 8).await?;
            let shot = a.object_at(64, [332, 144, 304]).await?;
            assert_eq!(b.object_at(64, [332, 144, 304]).await?, shot);
            let hp = b.health().await?.0;
            assert!(expected.contains(&hp), "{name} at {hp}");
            a.status(b.entity, 2).await?;
            a.field_matches(b.entity, 0, |v| v & 1 != 0).await?;
            let (_, bag, _) = b.click(0, 9, 1, None, false).await?;
            for slot in [5, 8] {
                assert_eq!(bag[slot].unwrap().2, 1);
            }
            b.travel([12.5, 4., 12.5], false).await?;
            b.fence().await?;
            a.use_face(9, 4, 10, 1).await?;
            a.expect_change([9, 4, 10], 69, initial).await?;
        }
        game.stop().await
    })
    .await?
}
