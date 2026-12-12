//! Direct player strikes against one-health native entities.
use super::*;
use crate::world::World;
use fastnbt::Value;

async fn punch(kind: u8, name: &str, armed: bool) -> Result<()> {
    let dir = tempfile::tempdir()?;
    encounters::seed_entities(
        dir.path(),
        vec![encounters::native_mob(
            name,
            [7.5, 4., 6.5],
            &[("Health", Value::Short(1))],
        )],
    )?;
    {
        let mut w = World::open(dir.path())?;
        w.save_time(18000)?;
        environment::supplies(&w, "tester", [7.5, 4., 8.5], &[])?;
        environment::supplies(&w, "witness", [7.5, 4., 10.5], &[])?;
    }
    let game = Running::start(dir.path()).await?;
    let mut a = Peer::join(game.addr, "Tester").await?;
    let mut b = Peer::join(game.addr, "Witness").await?;
    let mob = a.mob().await?;
    assert_eq!((mob.kind, mob.id), (kind, b.mob().await?.id));
    if armed {
        a.select(276, 0).await?;
    }
    a.attack(mob.id).await?;
    for peer in [&mut a, &mut b] {
        if !armed && matches!(kind, 54 | 57) {
            // One point became an armor remainder. No death or second hurt.
            peer.status(mob.id, 2).await?;
            peer.fence().await?;
            assert!(peer.statuses.is_empty(), "{name}: {:?}", peer.statuses);
        } else {
            peer.status(mob.id, 3).await?;
            assert_eq!(peer.statuses, [(mob.id, 2)], "{name}");
        }
    }
    game.stop().await
}

#[tokio::test]
async fn both_peers_see_hurt_before_death_on_direct_mob_kills() -> Result<()> {
    for (kind, name) in [
        (50, "Creeper"),
        (51, "Skeleton"),
        (52, "Spider"),
        (54, "Zombie"),
        (55, "Slime"),
        (56, "Ghast"),
        (57, "PigZombie"),
        (58, "Enderman"),
        (59, "CaveSpider"),
        (60, "Silverfish"),
        (61, "Blaze"),
        (62, "LavaSlime"),
        (90, "Pig"),
        (91, "Sheep"),
        (92, "Cow"),
        (93, "Chicken"),
        (94, "Squid"),
        (95, "Wolf"),
        (96, "MushroomCow"),
        (97, "SnowMan"),
        (98, "Ozelot"),
        (99, "VillagerGolem"),
        (120, "Villager"),
    ] {
        eprintln!("Direct melee against {name}");
        timeout(
            Duration::from_secs(9),
            punch(kind, name, !matches!(kind, 91..=93 | 120)),
        )
        .await??;
    }
    Ok(())
}
#[tokio::test]
async fn a_one_point_punch_cannot_be_counted_as_lethal_before_armor() -> Result<()> {
    for (kind, name) in [(54, "Zombie"), (57, "PigZombie")] {
        timeout(Duration::from_secs(9), punch(kind, name, false)).await??;
    }
    Ok(())
}
