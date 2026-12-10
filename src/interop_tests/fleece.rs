//! Two players try to take the same fleece and return to the shorn flock.
use super::*;
use crate::{config::Mode, world::World};
use environment::{held, supplies};
use fastnbt::Value;

async fn flock(peer: &mut Peer) -> Result<[PeerMob; 2]> {
    Ok([peer.mob().await?, peer.mob().await?])
}

fn sheep(pos: [f64; 3], age: i32, color: i8) -> Value {
    encounters::native_mob(
        "Sheep",
        pos,
        &[
            ("Age", Value::Int(age)),
            ("Color", Value::Byte(color)),
            ("Health", Value::Short(8)),
            ("Motion", Value::List(vec![Value::Double(0.); 3])),
            ("Rotation", Value::List(vec![Value::Float(0.); 2])),
        ],
    )
}

async fn fleece(mode: Mode) -> Result<()> {
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    encounters::seed_entities(
        dir,
        vec![
            sheep([12.5, 4., 8.5], 0, 9),
            sheep([13.5, 4., 9.5], -24000, 0),
        ],
    )?;
    {
        let mut w = World::open(dir)?;
        let floor = (9..=15)
            .flat_map(|x| (5..=12).map(move |z| (environment::p(x, 3, z), 1, 0)))
            .collect::<Vec<_>>();
        w.fixture_blocks(&floor)?;
        for (player, z) in [("dyer", 6.), ("weaver", 11.5)] {
            supplies(
                &w,
                player,
                [10.5, 4., z],
                &[(351, 3, 1), (359, 1, 0), (351, 2, 2)],
            )?;
        }
    }
    let g = Running::configured(dir, &[], Some(mode)).await?;
    let mut a = Peer::join(g.addr, "Dyer").await?;
    let mut b = Peer::join(g.addr, "Weaver").await?;
    let adult = flock(&mut a)
        .await?
        .into_iter()
        .find(|m| m.meta[&12] == 0)
        .unwrap();
    let lamb = flock(&mut b)
        .await?
        .into_iter()
        .find(|m| m.meta[&12] < 0)
        .unwrap();
    assert_eq!(adult.meta[&16], 9);
    a.use_entity(adult.id).await?;
    for peer in [&mut a, &mut b] {
        peer.field(adult.id, 16, 14).await?;
    }
    a.use_entity(adult.id).await?;
    for peer in [&mut a, &mut b] {
        held(peer, 1, 359, 0).await?;
    }
    b.use_entity(lamb.id).await?;
    b.fence().await?;
    assert!(b.observed_drops(35).await?.is_empty());
    let (first, second) = tokio::join!(a.use_entity(adult.id), b.use_entity(adult.id));
    first?;
    second?;
    for peer in [&mut a, &mut b] {
        peer.field(adult.id, 16, 30).await?;
    }
    let drops = a.observed_drops(35).await?;
    assert!((1..=3).contains(&drops.len()));
    assert_eq!(b.observed_drops(35).await?, drops);
    let expected: std::collections::BTreeSet<_> = drops.iter().map(|(id, _, _)| *id).collect();
    for peer in [&mut a, &mut b] {
        let mut observed = std::collections::BTreeSet::new();
        for _ in &drops {
            observed.insert(peer.spawned_item((35, 1, 14)).await?.0);
        }
        assert_eq!(observed, expected);
    }
    held(&mut a, 2, 351, 2).await?;
    a.use_entity(adult.id).await?;
    a.fence().await?;
    held(&mut b, 2, 351, 2).await?;
    b.use_entity(lamb.id).await?;
    for peer in [&mut a, &mut b] {
        peer.field(lamb.id, 16, 13).await?;
    }
    for &(id, _, spawn) in &drops {
        let [x, _, z] = spawn.map(|n| f64::from(n) / 32.);
        a.step([x, 4., z], true).await?;
        a.collected(id, a.entity).await?;
        b.collected(id, a.entity).await?;
    }
    let mut visitor = Peer::join(g.addr, "Visitor").await?;
    let adult = flock(&mut visitor)
        .await?
        .into_iter()
        .find(|m| m.meta[&12] == 0)
        .unwrap();
    assert_eq!(adult.meta[&16], 30);
    g.stop().await?;
    if matches!(mode, Mode::Survival)
        && let Some(dest) = std::env::var_os("KOUSAKA_QA_FLEECE_EXPORT")
    {
        export_region_fixture(dir, Path::new(&dest))?;
    }

    let g = Running::configured(dir, &[], Some(mode)).await?;
    let mut a = Peer::join(g.addr, "Dyer").await?;
    let mut b = Peer::join(g.addr, "Weaver").await?;
    assert_eq!(a.initial_inventory[36], Some((351, 2, 1)));
    assert_eq!(a.initial_inventory[38], Some((351, 2, 2)));
    assert_eq!(b.initial_inventory[38], Some((351, 1, 2)));
    assert!(
        a.initial_inventory
            .contains(&Some((35, drops.len() as i8, 14)))
    );
    let mut wear = [
        a.initial_inventory[37].unwrap().2,
        b.initial_inventory[37].unwrap().2,
    ];
    wear.sort();
    assert_eq!(wear, [0, 1]);
    for peer in [&mut a, &mut b] {
        let flock = flock(peer).await?;
        assert_eq!(
            flock.iter().find(|m| m.meta[&12] == 0).unwrap().meta[&16],
            30
        );
        assert_eq!(
            flock.iter().find(|m| m.meta[&12] < 0).unwrap().meta[&16],
            13
        );
    }
    g.stop().await
}

#[tokio::test]
async fn two_survival_shepherds_share_one_fleece_and_reopen_the_pen() -> Result<()> {
    timeout(Duration::from_secs(15), fleece(Mode::Survival)).await?
}
#[tokio::test]
async fn creative_shepherds_also_spend_dye_and_wear_one_pair_of_shears() -> Result<()> {
    timeout(Duration::from_secs(15), fleece(Mode::Creative)).await?
}

async fn pasture(tall: bool, interrupt: bool) -> Result<()> {
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    let (x, z) = (12, 8);
    let base = [x, 3, z];
    let tuft = [x, 4, z];
    encounters::seed_entities(dir, vec![sheep([12.5, 4., 8.5], 0, 9)])?;
    {
        let mut world = World::open(dir)?;
        let mut pen = vec![(environment::p(x, 3, z), 2, 0)];
        if tall {
            pen.push((environment::p(x, 4, z), 31, 1));
        }
        for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            for y in 3..=5 {
                pen.push((environment::p(x + dx, y, z + dz), 1, 0));
            }
        }
        world.fixture_blocks(&pen)?;
        supplies(&world, "dyer", [10.5, 4., 8.5], &[(359, 1, 0)])?;
        supplies(&world, "weaver", [14.5, 4., 8.5], &[])?;
    }
    let mode = if interrupt {
        Mode::Creative
    } else {
        Mode::Survival
    };
    let g = Running::configured(dir, &[], Some(mode)).await?;
    // These seeds postpone grazing until both players shear, then select the next eligible tick.
    g.state.upgrade().unwrap().seed_pasture(0);
    let mut a = Peer::join(g.addr, "Dyer").await?;
    let mut b = Peer::join(g.addr, "Weaver").await?;
    let id = a.mob().await?.id;
    assert_eq!(b.mob().await?.id, id);
    held(&mut a, 0, 359, 0).await?;
    a.use_entity(id).await?;
    for peer in [&mut a, &mut b] {
        peer.field(id, 16, 25).await?;
    }
    g.state.upgrade().unwrap().seed_pasture(29);
    for peer in [&mut a, &mut b] {
        peer.status(id, 10).await?;
    }
    if interrupt {
        a.dig(x, 3, z).await?;
        b.expect_change(base, 0, 0).await?;
        tokio::time::sleep(Duration::from_millis(2400)).await;
    } else {
        for peer in [&mut a, &mut b] {
            if tall {
                peer.expect_change(tuft, 0, 0).await?;
            } else {
                peer.expect_change(base, 3, 0).await?;
            }
            peer.world_effect(
                2001,
                if tall { 4127 } else { 2 },
                Some(if tall { tuft } else { base }),
            )
            .await?;
            peer.field(id, 16, 9).await?;
        }
    }
    g.stop().await?;
    let mode = if interrupt {
        Mode::Creative
    } else {
        Mode::Survival
    };
    let g = Running::configured(dir, &[], Some(mode)).await?;
    g.state.upgrade().unwrap().seed_pasture(0);
    let mut a = Peer::join(g.addr, "Dyer").await?;
    let mut b = Peer::join(g.addr, "Weaver").await?;
    let mut flock = Vec::new();
    for p in [&mut a, &mut b] {
        let mob = p.mob().await?;
        assert_eq!(mob.meta[&16], if interrupt { 25 } else { 9 });
        flock.push(mob.id);
        assert_eq!(
            p.at(x, 3, z).id,
            if interrupt {
                0
            } else if tall {
                2
            } else {
                3
            }
        );
        assert_eq!(p.at(x, 4, z).id, 0);
    }
    assert_eq!(flock[0], flock[1]);
    if !interrupt {
        let old = b.observed_drops(35).await?.len();
        a.use_entity(flock[0]).await?;
        for peer in [&mut a, &mut b] {
            peer.field(flock[0], 16, 25).await?;
            peer.spawned_item((35, 1, 9)).await?;
        }
        assert!(b.observed_drops(35).await?.len() >= old);
    }
    g.stop().await?;
    let world = World::open(dir)?;
    assert_eq!(
        world.player("dyer")?.unwrap().1.slots[36]
            .as_ref()
            .unwrap()
            .damage,
        if interrupt { 1 } else { 2 }
    );
    Ok(())
}

#[tokio::test]
async fn two_shepherds_watch_a_sheep_eat_grass_and_regrow_its_cyan_fleece() -> Result<()> {
    timeout(Duration::from_secs(15), pasture(false, false)).await?
}

#[tokio::test]
async fn two_shepherds_watch_tall_grass_disappear_above_an_untouched_grass_block() -> Result<()> {
    timeout(Duration::from_secs(15), pasture(true, false)).await?
}

#[tokio::test]
async fn removing_pasture_mid_chew_leaves_the_sheep_shorn_after_restart() -> Result<()> {
    timeout(Duration::from_secs(15), pasture(false, true)).await?
}

#[tokio::test]
async fn a_lamb_grows_up_after_restart_and_both_shepherds_can_harvest_its_fleece() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let dir = tempfile::tempdir()?;
        encounters::seed_entities(dir.path(), vec![sheep([12.5, 4., 8.5], -100, 13)])?;
        {
            let mut world = World::open_mode(dir.path(), Some(Mode::Survival))?;
            let floor = (5..=20)
                .flat_map(|x| (1..=16).map(move |z| (environment::p(x, 3, z), 1, 0)))
                .collect::<Vec<_>>();
            world.fixture_blocks(&floor)?;
            for (name, z) in [("dyer", 6.), ("weaver", 11.)] {
                supplies(&world, name, [10.5, 4., z], &[(359, 1, 0)])?;
            }
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Dyer").await?;
        let mut b = Peer::join(game.addr, "Weaver").await?;
        let lamb = a.mob().await?;
        assert!(lamb.meta[&12] < 0);
        assert_eq!(b.mob().await?.id, lamb.id);
        a.use_entity(lamb.id).await?;
        a.fence().await?;
        assert!(a.observed_drops(35).await?.is_empty());
        tokio::time::sleep(Duration::from_millis(250)).await;
        game.stop().await?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Dyer").await?;
        let mut b = Peer::join(game.addr, "Weaver").await?;
        let grown = a.mob().await?;
        assert!(grown.meta[&12] < 0 && grown.meta[&12] > lamb.meta[&12]);
        assert_eq!(b.mob().await?.id, grown.id);
        for peer in [&mut a, &mut b] {
            peer.field(grown.id, 12, 0).await?;
        }
        let pos = a.movement[&grown.id].map(|n| f64::from(n) / 32.);
        eprintln!("Shepherd at {:?} follows grown sheep at {pos:?}", a.pos);
        a.travel([pos[0] - 1.5, pos[1], pos[2]], false).await?;
        a.use_entity(grown.id).await?;
        for peer in [&mut a, &mut b] {
            peer.field(grown.id, 16, 29).await?;
            peer.spawned_item((35, 1, 13)).await?;
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn grazing_matures_one_lamb_while_its_penned_neighbor_stays_young() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        encounters::seed_entities(
            dir.path(),
            vec![
                sheep([10.5, 4., 8.5], -800, 9),
                sheep([14.5, 4., 8.5], -800, 13),
            ],
        )?;
        {
            let mut w = World::open(dir.path())?;
            let mut blocks = vec![
                (environment::p(10, 3, 8), 2, 0),
                (environment::p(14, 3, 8), 1, 0),
            ];
            for x in [10, 14] {
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    for y in 4..=5 {
                        blocks.push((environment::p(x + dx, y, 8 + dz), 1, 0));
                    }
                }
            }
            w.fixture_blocks(&blocks)?;
            for name in ["dyer", "weaver"] {
                supplies(&w, name, [12.5, 4., 6.5], &[(359, 1, 0)])?;
            }
        }
        let g = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        g.state.upgrade().unwrap().seed_pasture(0);
        let mut a = Peer::join(g.addr, "Dyer").await?;
        let mut b = Peer::join(g.addr, "Weaver").await?;
        let first = flock(&mut a).await?;
        flock(&mut b).await?;
        let cyan = first.iter().find(|m| m.meta[&16] == 9).unwrap().id;
        g.state.upgrade().unwrap().seed_pasture(29);
        for peer in [&mut a, &mut b] {
            peer.status(cyan, 10).await?;
            peer.expect_change([10, 3, 8], 3, 0).await?;
            peer.field(cyan, 12, 0).await?;
        }
        g.stop().await?;
        let g = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(g.addr, "Dyer").await?;
        let mut b = Peer::join(g.addr, "Weaver").await?;
        let mut adult = 0;
        for peer in [&mut a, &mut b] {
            let flock = flock(peer).await?;
            let cyan = flock.iter().find(|m| m.meta[&16] == 9).unwrap();
            assert_eq!(cyan.meta[&12], 0);
            assert!(flock.iter().find(|m| m.meta[&16] == 13).unwrap().meta[&12] < -600);
            adult = cyan.id;
        }
        a.use_entity(adult).await?;
        for peer in [&mut a, &mut b] {
            peer.field(adult, 16, 25).await?;
            peer.spawned_item((35, 1, 9)).await?;
        }
        g.stop().await
    })
    .await?
}
