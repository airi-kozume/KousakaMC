//! Observe stationary and moving water from the bank and in a channel.
use super::*;
use crate::world::World;
use anyhow::Context;
use environment::{p, supplies};
use fastnbt::Value;

fn course(dir: &Path, shape: &str) -> Result<()> {
    let mut w = World::open(dir)?;
    let mut terrain = Vec::new();
    let mut fleet = Vec::new();
    let stationary = [
        ("Motion", Value::List(vec![Value::Double(0.); 3])),
        ("Rotation", Value::List(vec![Value::Float(0.); 2])),
    ];
    if shape == "diagonal" {
        for x in 1..=8 {
            for z in 1..=8 {
                if x + z <= 9 {
                    terrain.push((p(x, 3, z), 9, (x + z - 2) as u8));
                }
            }
        }
        fleet.push(encounters::native_mob("Boat", [3.5, 3.6, 3.5], &stationary));
    } else {
        for (lane, direction) in [(2, 1), (6, -1), (10, 0), (14, 1)] {
            for x in 1..=8 {
                let depth = match direction {
                    1 => x - 1,
                    -1 => 8 - x,
                    _ => 0,
                };
                for side in lane - 1..=lane + 1 {
                    let pos = if shape == "south" {
                        p(side, 3, x)
                    } else {
                        p(x, 3, side)
                    };
                    terrain.push((pos, 9, depth as u8));
                }
            }
            if lane == 14 {
                continue;
            }
            let (x, z) = if shape == "south" {
                (f64::from(lane) + 0.5, 4.5)
            } else {
                (4.5, f64::from(lane) + 0.5)
            };
            let pos = if shape == "shallow" {
                [if lane == 2 { 6.8 } else { 2.2 }, 3.88, z]
            } else {
                [x, 4.15, z]
            };
            fleet.push(encounters::native_mob("Boat", pos, &stationary));
        }
    }
    w.fixture_blocks(&terrain)?;
    supplies(&w, "sailor", [4.5, 4., 12.5], &[])?;
    supplies(&w, "mate", [2.5, 4., 12.5], &[])?;
    drop(w);
    encounters::seed_entities(dir, fleet)?;
    if let Some(out) = std::env::var_os("KOUSAKA_QA_CURRENTS") {
        export_region_fixture(dir, &Path::new(&out).join(shape))?;
    }
    Ok(())
}

async fn flow(shape: &str) -> Result<()> {
    let dir = tempfile::tempdir()?;
    course(dir.path(), shape)?;
    let game = Running::start(dir.path()).await?;
    let (mut a, mut b) = tokio::try_join!(
        Peer::join(game.addr, "Sailor"),
        Peer::join(game.addr, "Mate")
    )?;
    let axis = if shape == "east" { 0 } else { 2 };
    if axis == 0 {
        a.step([4.5, 3., 14.5], true).await?;
    } else {
        // Board one hull and let the flow carry it without paddling.
        a.step([4.5, 4., 8.5], true).await?;
        a.step([4.5, 4., 4.5], true).await?;
        a.fence().await?;
        let boat = a
            .objects
            .iter()
            .find(|o| o.kind == 1 && o.pos[0] == 80)
            .context("missing southbound hull")?
            .id;
        a.use_entity(boat).await?;
        a.mounted(boat).await?;
        b.field(a.entity, 0, 4).await?;
    }
    for peer in [&mut a, &mut b] {
        while peer.observed_drops(280).await?.len() < 4 {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        peer.fence().await?;
        let mut lanes = 0;
        for o in peer.objects.iter().filter(|o| o.kind == 1) {
            let lane = (o.pos[2 - axis] - 80) / 128;
            lanes |= 1 << lane;
            let v: Vec<_> = peer
                .velocities
                .iter()
                .filter(|(id, _)| *id == o.id)
                .map(|(_, v)| v[axis])
                .collect();
            assert_eq!(
                peer.removed.contains(&o.id),
                lane != 2,
                "lane {lane} velocity {v:?}"
            );
            match lane {
                0 => assert!(v.iter().any(|u| *u >= 1600) && v.iter().all(|u| *u >= 0)),
                1 => assert!(v.iter().any(|u| *u <= -1600) && v.iter().all(|u| *u <= 0)),
                2 => assert!(v.iter().all(|u| *u == 0)),
                _ => unreachable!(),
            }
        }
        assert_eq!(lanes, 7);
        assert_eq!(peer.observed_drops(5).await?.len(), 6);
        assert_eq!(peer.observed_drops(280).await?.len(), 4);
    }
    if axis == 0 {
        assert_eq!(b.movement[&a.entity], [144, 96, 464]);
    } else {
        a.mounted(-1).await?;
    }
    game.stop().await
}

#[tokio::test]
async fn parallel_channels_move_hulls_in_opposite_directions_and_leave_a_still_control()
-> Result<()> {
    for direction in ["east", "south"] {
        timeout(Duration::from_secs(12), flow(direction)).await??;
    }
    Ok(())
}

#[tokio::test]
async fn diagonal_flow_accelerates_both_axes_equally_before_the_bend() -> Result<()> {
    timeout(Duration::from_secs(9), async {
        let dir = tempfile::tempdir()?;
        course(dir.path(), "diagonal")?;
        let game = Running::start(dir.path()).await?;
        let (mut a, mut b) = tokio::try_join!(
            Peer::join(game.addr, "Sailor"),
            Peer::join(game.addr, "Mate")
        )?;
        tokio::time::sleep(Duration::from_millis(850)).await;
        for peer in [&mut a, &mut b] {
            let hull = peer.object(1, 0).await?;
            peer.fence().await?;
            let samples: Vec<_> = peer
                .velocities
                .iter()
                .filter_map(|(id, [x, _, z])| (*id == hull.id && *x == *z && *x > 0).then_some(*x))
                .collect();
            assert!(
                samples.len() >= 2 && samples.iter().any(|&x| (500..=850).contains(&x)),
                "{samples:?}"
            );
            assert!(!peer.removed.contains(&hull.id));
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn shallow_channels_start_pushing_before_the_hull_gets_any_lift() -> Result<()> {
    timeout(Duration::from_secs(10), async {
        let dir = tempfile::tempdir()?;
        course(dir.path(), "shallow")?;
        let game = Running::start(dir.path()).await?;
        let (mut a, mut b) = tokio::try_join!(
            Peer::join(game.addr, "Sailor"),
            Peer::join(game.addr, "Mate")
        )?;
        tokio::time::sleep(Duration::from_millis(1000)).await;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            let mut lanes = 0;
            for boat in peer.objects.iter().filter(|o| o.kind == 1) {
                let lane = (boat.pos[2] - 80) / 128;
                lanes |= 1 << lane;
                let initial = peer
                    .velocities
                    .iter()
                    .filter(|(id, [_, vy, _])| *id == boat.id && *vy < 0)
                    .map(|(_, v)| v[0])
                    .next();
                match lane {
                    0 => assert!(
                        matches!(initial, Some(110 | 220 | 329 | 436 | 543)),
                        "{initial:?}"
                    ),
                    1 => assert!(
                        matches!(initial, Some(-110 | -220 | -329 | -436 | -543)),
                        "{initial:?}"
                    ),
                    2 => assert!(initial.is_none() || initial == Some(0)),
                    _ => unreachable!(),
                }
                assert!(!peer.removed.contains(&boat.id));
            }
            assert_eq!(lanes, 7);
        }
        game.stop().await
    })
    .await?
}
