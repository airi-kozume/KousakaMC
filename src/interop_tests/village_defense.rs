//! Two players in reach. Only the one hurting the resident should be attacked.
use super::{
    encounters::{native_mob, seed_entities},
    environment::{p, supplies},
    *,
};
use crate::{config::Mode, world::World};
use fastnbt::Value;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Plot {
    Wild,
    Lethal,
    Snow,
    Built,
    Empty,
    Iron,
    Creative,
    Unroofed,
}

async fn check(plot: Plot) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mode = if plot == Plot::Creative {
        Mode::Creative
    } else {
        Mode::Survival
    };
    let built = plot == Plot::Built;
    let lethal = plot == Plot::Lethal;
    let defend = matches!(plot, Plot::Wild | Plot::Lethal | Plot::Snow);
    seed_entities(
        dir.path(),
        vec![
            native_mob(
                "Villager",
                [7.5, 4., 4.5],
                &[("Health", Value::Short(if lethal { 1 } else { 20 }))],
            ),
            native_mob(
                "VillagerGolem",
                [7.5, 4., 8.5],
                &[("PlayerCreated", Value::Byte(i8::from(built)))],
            ),
        ],
    )?;
    {
        let mut world = World::open_mode(dir.path(), Some(mode))?;
        let mut walls = vec![];
        for x in 4..=10 {
            for z in 2..=12 {
                if x == 4 || x == 10 || z == 2 || z == 12 {
                    if x == 5 && z == 2 && plot != Plot::Empty {
                        let door = if plot == Plot::Iron { 71 } else { 64 };
                        walls.extend([(p(x, 4, z), door, 1), (p(x, 5, z), door, 8)]);
                    } else {
                        for y in 4..=5 {
                            walls.push((p(x, y, z), 1, 0));
                        }
                    }
                }
            }
        }
        if plot != Plot::Unroofed {
            walls.push((p(5, 6, 1), 1, 0));
        }
        for (x, z) in [(6, 4), (8, 4), (7, 3), (7, 5)] {
            walls.push((p(x, 4, z), 1, 0));
            walls.push((p(x, 6, z), 1, 0));
        }
        walls.push((p(7, 6, 4), 1, 0));
        world.fixture_blocks(&walls)?;
        let supplies_a: &[(i16, i8, i16)] = if plot == Plot::Snow {
            &[(332, 1, 0)]
        } else {
            &[]
        };
        supplies(&world, "striker", [7.5, 4., 6.5], supplies_a)?;
        supplies(&world, "witness", [6.5, 4., 8.5], &[])?;
    }
    let game = Running::configured(dir.path(), &[], Some(mode)).await?;
    let mut a = Peer::join(game.addr, "Striker").await?;
    let mut b = Peer::join(game.addr, "Witness").await?;
    let mut villager = 0;
    let mut guard = 0;
    for _ in 0..2 {
        let mob = a.mob().await?;
        assert_eq!(b.mob().await?.id, mob.id);
        match mob.kind {
            99 => {
                guard = mob.id;
                assert_eq!(mob.meta[&16], i32::from(built));
            }
            120 => villager = mob.id,
            kind => panic!("unexpected mob {kind}"),
        }
    }
    assert!(villager > 0 && guard > 0);
    if defend {
        tokio::time::sleep(Duration::from_millis(3150)).await;
    }
    for peer in [&mut a, &mut b] {
        peer.fence().await?;
        assert!(!peer.statuses.contains(&(guard, 4)));
    }
    game.state.upgrade().unwrap().seed_pasture(31);
    if plot == Plot::Snow {
        environment::held(&mut a, 0, 332, 0).await?;
        let mut look = vec![12];
        look.extend(180f32.to_be_bytes());
        look.extend(0f32.to_be_bytes());
        look.push(1);
        a.socket.write_all(&look).await?;
        a.use_face(-1, 255, -1, 255).await?;
        assert_eq!(a.object(61, 0).await?, b.object(61, 0).await?);
    } else {
        a.attack(villager).await?;
    }
    for peer in [&mut a, &mut b] {
        peer.status(villager, 2).await?;
        if lethal {
            peer.status(villager, 3).await?;
        }
        if defend {
            peer.status(guard, 4).await?;
        }
    }
    if defend {
        b.status(a.entity, 2).await?;
        let v = a.velocity(a.entity).await?;
        assert_eq!(v, b.velocity(a.entity).await?);
        assert_eq!(v[1], 5337);
    } else {
        tokio::time::sleep(Duration::from_millis(1250)).await;
    }
    let witness = b.entity;
    for peer in [&mut a, &mut b] {
        peer.fence().await?;
        assert!(!peer.statuses.contains(&(witness, 2)));
        if !defend {
            assert!(!peer.statuses.contains(&(guard, 4)), "{plot:?}");
        }
    }
    if plot != Plot::Creative {
        assert_eq!(b.vitals.unwrap().0, 20);
        assert_eq!(a.vitals.unwrap().0 < 20, defend);
    }
    game.stop().await
}

async fn trials(plots: &[Plot]) -> Result<()> {
    for &plot in plots {
        timeout(Duration::from_secs(12), check(plot))
            .await
            .unwrap_or_else(|_| panic!("{plot:?} timed out"))?;
    }
    Ok(())
}

#[tokio::test]
async fn natural_guard_identifies_punch_throw_and_lethal_blow() -> Result<()> {
    trials(&[Plot::Wild, Plot::Snow, Plot::Lethal]).await
}

#[tokio::test]
async fn player_created_creative_or_missing_home_do_not_provoke() -> Result<()> {
    trials(&[
        Plot::Built,
        Plot::Creative,
        Plot::Empty,
        Plot::Iron,
        Plot::Unroofed,
    ])
    .await
}
