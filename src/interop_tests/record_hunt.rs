//! A Survival player draws a skeleton's fire through a creeper enclosure.
use super::{
    encounters::{native_mob, seed_entities},
    environment::{held, p, supplies},
    *,
};
use crate::{config::Mode, world::World};
use fastnbt::Value;

fn alley(dir: &Path, with_skeleton: bool) -> Result<()> {
    let mob = |name, z, hp| {
        native_mob(
            name,
            [8.5, 4., z],
            &[
                ("Health", Value::Short(hp)),
                ("Motion", Value::List(vec![Value::Double(0.); 3])),
                ("Rotation", Value::List(vec![Value::Float(0.); 2])),
                ("OnGround", Value::Byte(1)),
                ("Air", Value::Short(300)),
            ],
        )
    };
    let mut mobs = vec![mob("Creeper", 7.5, 1)];
    if with_skeleton {
        mobs.push(mob("Skeleton", 4.5, 20));
    }
    seed_entities(dir, mobs)?;
    let mut world = World::open_mode(dir, Some(Mode::Survival))?;
    let mut structure = vec![(p(11, 4, 9), 84, 0)];
    for z in 3..=9 {
        for x in 7..=9 {
            structure.push((p(x, 6, z), 1, 0));
        }
        for y in [4, 5] {
            for x in [7, 9] {
                structure.push((p(x, y, z), if z == 7 { 20 } else { 1 }, 0));
            }
        }
    }
    for z in [3, 5, 6, 8] {
        structure.push((p(8, 4, z), 20, 0));
    }
    world.fixture_blocks(&structure)?;
    world.save_time(15500)?;
    supplies(&world, "runner", [8.5, 4., 12.5], &[])?;
    supplies(&world, "friend", [20.5, 4., 18.5], &[])?;
    if with_skeleton && let Some(dest) = std::env::var_os("KOUSAKA_QA_RECORD_ALLEY") {
        export_region_fixture(dir, Path::new(&dest))?;
    }
    Ok(())
}

#[tokio::test]
async fn a_runner_lures_a_skeleton_into_shooting_a_creeper_and_the_observer_recovers_its_record()
-> Result<()> {
    timeout(Duration::from_secs(24), async {
        let dir = tempfile::tempdir()?;
        alley(dir.path(), true)?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut b = Peer::join(game.addr, "Friend").await?;
        let mut a = Peer::join(game.addr, "Runner").await?;
        let one = a.mob().await?;
        let two = a.mob().await?;
        let (skel, creeper) = if one.kind == 51 {
            (one.id, two.id)
        } else {
            (two.id, one.id)
        };
        let shot = a.object(60, skel).await?;
        assert_eq!(b.object(60, skel).await?, shot);
        for peer in [&mut a, &mut b] {
            peer.status(creeper, 3).await?;
        }
        let (disc, stack) = b.drop_in_range(2256..=2266).await?;
        assert_eq!(a.drop_in_range(2256..=2266).await?, (disc, stack));
        assert!((2256..=2265).contains(&stack.0));
        assert_eq!((stack.1, stack.2), (1, 0));
        assert_eq!(a.drop_velocity[&disc], b.drop_velocity[&disc]);
        assert_eq!(a.drop_velocity[&disc][1], 25);
        a.step([4.5, 4., 14.5], true).await?;
        b.step([10.5, 4., 7.5], true).await?;
        for y in [4, 5] {
            b.dig(9, y, 7).await?;
            tokio::time::sleep(Duration::from_millis(600)).await;
            b.dig_status(9, y, 7, 2).await?;
            b.expect_change([9, i32::from(y), 7], 0, 0).await?;
        }
        b.step([8.5, 4., 7.5], true).await?;
        a.collected(disc, b.entity).await?;
        b.collected(disc, b.entity).await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut b = Peer::join(game.addr, "Friend").await?;
        let mut a = Peer::join(game.addr, "Runner").await?;
        let slot = b.initial_inventory[36..45]
            .iter()
            .position(|s| *s == Some(stack))
            .unwrap();
        held(&mut b, slot as u8, stack.0, 0).await?;
        b.step([10.5, 4., 9.5], true).await?;
        b.use_face(11, 4, 9, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.world_effect(1005, stack.0.into(), Some([11, 4, 9]))
                .await?;
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_player_arrow_finishes_the_same_creeper_without_a_music_disc() -> Result<()> {
    timeout(Duration::from_secs(16), async {
        let dir = tempfile::tempdir()?;
        alley(dir.path(), false)?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            supplies(&w, "archer", [8.5, 4., 4.5], &[(261, 1, 0), (262, 1, 0)])?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Archer").await?;
        let mut b = Peer::join(game.addr, "Friend").await?;
        let creeper = a.mob().await?;
        assert_eq!(creeper.kind, 50);
        archery::draw(&mut a, 5., 800).await?;
        let shot = a.object(60, a.entity).await?;
        assert_eq!(b.object(60, a.entity).await?, shot);
        for peer in [&mut a, &mut b] {
            peer.status(creeper.id, 3).await?;
            peer.wait_destroyed(creeper.id).await?;
            peer.fence().await?;
            assert!((2256..=2266).all(|id| !peer.saw_drop(id)));
        }
        game.stop().await
    })
    .await?
}
