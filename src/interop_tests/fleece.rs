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
