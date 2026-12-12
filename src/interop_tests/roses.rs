//! Rose signals on the same guardians are visible to both players.
use super::{
    encounters::{native_mob, seed_entities},
    environment::{p, supplies},
    *,
};
use crate::world::World;
use fastnbt::Value;

async fn display(child: bool) -> Result<()> {
    let dir = tempfile::tempdir()?;
    seed_entities(
        dir.path(),
        vec![
            native_mob(
                "VillagerGolem",
                [6.5, 4., 8.5],
                &[("PlayerCreated", Value::Byte(i8::from(child)))],
            ),
            native_mob(
                "Villager",
                [9.5, 4., 8.5],
                &[("Age", Value::Int(if child { -24000 } else { 0 }))],
            ),
        ],
    )?;
    {
        let mut w = World::open(dir.path())?;
        let mut walls = vec![];
        for x in 4..=11 {
            for z in 6..=10 {
                if x == 4 || x == 11 || z == 6 || z == 10 {
                    for y in 4..=6 {
                        walls.push((p(x, y, z), 20, 0));
                    }
                }
            }
        }
        w.fixture_blocks(&walls)?;
        supplies(&w, "florist", [7.5, 4., 5.5], &[])?;
        supplies(&w, "watcher", [7.5, 4., 11.5], &[])?;
        w.save_time(18000)?;
    }
    let game = Running::with_operators(dir.path(), &["Florist"]).await?;
    let mut a = Peer::join(game.addr, "Florist").await?;
    let mut b = Peer::join(game.addr, "Watcher").await?;
    let mut guard = 0;
    let mut villager = 0;
    for _ in 0..2 {
        let mob = a.mob().await?;
        assert_eq!(b.mob().await?.id, mob.id);
        if mob.kind == 99 {
            assert_eq!(mob.meta[&16], i32::from(child));
            guard = mob.id;
        } else {
            assert_eq!(mob.kind, 120);
            assert_eq!(mob.meta[&12] < 0, child);
            villager = mob.id;
        }
    }
    assert!(guard != 0 && villager != 0);
    // First draw is an offer, second draw schedules the approach 101 ticks later.
    game.state.upgrade().unwrap().seed_roses(34799);
    tokio::time::sleep(Duration::from_millis(500)).await;
    for p in [&mut a, &mut b] {
        p.fence().await?;
        assert!(!p.statuses.contains(&(guard, 11)));
    }
    a.chat("/time set 6000").await?;
    tokio::try_join!(a.status(guard, 11), b.status(guard, 11))?;
    let start = std::time::Instant::now();
    if child {
        tokio::try_join!(a.status(guard, 11), b.status(guard, 11))?;
        // Mob position snapshots can arrive just after the status event.
        for p in [&mut a, &mut b] {
            let [x, _, z] = p.movement[&guard];
            p.mob_position(villager, |[u, _, v]| {
                (u - x).pow(2) + (v - z).pow(2) <= 66 * 66
            })
            .await?;
        }
        assert!((4.0..15.).contains(&start.elapsed().as_secs_f64()));
    }
    tokio::try_join!(a.status(guard, 11), b.status(guard, 11))?;
    assert!((18.0..28.).contains(&start.elapsed().as_secs_f64()));
    game.stop().await
}

#[tokio::test]
async fn wild_guard_displays_a_rose_to_an_adult_for_twenty_seconds() -> Result<()> {
    timeout(Duration::from_secs(35), display(false)).await?
}

#[tokio::test]
async fn a_child_approaches_a_built_guard_and_both_players_see_three_signals() -> Result<()> {
    timeout(Duration::from_secs(35), display(true)).await?
}
