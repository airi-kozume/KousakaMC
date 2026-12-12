//! Survival players test group provocation and inspect the stopped Anvil save.
use super::*;
use crate::{config::Mode, world::World};
use fastnbt::Value;

const CELLS: [(i32, u8, i32); 6] = [
    (510, 4, 8),
    (514, 4, 8),
    (542, 4, 40),
    (514, 37, 24),
    (542, 38, 24),
    (543, 4, 8),
];

fn cage(x: i32, y: u8, z: i32) -> Vec<(crate::world::BlockPos, u8, u8)> {
    let mut blocks = vec![(environment::p(x, y - 1, z), 1, 0)];
    for (dx, dz) in [(0, 1), (-1, 0), (1, 0), (0, -1)] {
        blocks.push((environment::p(x + dx, y, z + dz), 1, 0));
        if dz != -1 {
            blocks.push((environment::p(x + dx, y + 1, z + dz), 1, 0));
        }
    }
    blocks.push((environment::p(x, y + 2, z), 1, 0));
    blocks
}

fn cell(dir: &Path, x: i32, y: u8, z: i32, place: bool) -> Result<i16> {
    let path = dir.join(format!("region/r.{}.0.mca", x / 512));
    let mut region = fastanvil::Region::from_stream(
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)?,
    )?;
    let (cx, cz) = ((x as usize / 16) % 32, z as usize / 16);
    let mut root: Value = fastnbt::from_bytes(&region.read_chunk(cx, cz)?.unwrap())?;
    let Value::Compound(ref mut r) = root else {
        unreachable!()
    };
    let Some(Value::Compound(level)) = r.get_mut("Level") else {
        unreachable!()
    };
    if place {
        level.insert(
            "Entities".into(),
            Value::List(vec![encounters::native_mob(
                "PigZombie",
                [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5],
                &[],
            )]),
        );
        region.write_chunk(cx, cz, &fastnbt::to_bytes(&root)?)?;
        return Ok(0);
    }
    let Value::List(records) = &level["Entities"] else {
        unreachable!()
    };
    let Value::Compound(member) = &records[0] else {
        unreachable!()
    };
    assert_eq!(member["id"], Value::String("PigZombie".into()));
    if x != 510 {
        assert!(!member.contains_key("KousakaPlayerHitTicks"));
        assert!(!member.contains_key("HurtTime") || member["HurtTime"] == Value::Short(0));
    }
    Ok(member.get("Anger").and_then(Value::as_i64).unwrap_or(0) as i16)
}

#[tokio::test]
async fn a_snowball_alerts_only_the_pigmen_in_the_box_across_two_regions() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            let walls = CELLS
                .into_iter()
                .flat_map(|(x, y, z)| cage(x, y, z))
                .collect::<Vec<_>>();
            w.fixture_blocks(&walls)?;
            environment::supplies(&w, "pitcher", [510.5, 4., 6.5], &[(332, 1, 0)])?;
            environment::supplies(&w, "witness", [508.5, 4., 6.5], &[])?;
        }
        for (x, y, z) in CELLS {
            cell(dir.path(), x, y, z, true)?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Pitcher").await?;
        let mut b = Peer::join(game.addr, "Witness").await?;
        let mut attacked = 0;
        for _ in CELLS {
            let mob = a.mob().await?;
            assert_eq!(mob.kind, 57);
            if mob.pos[0] / 32 == 510 {
                attacked = mob.id;
            }
            assert_eq!(b.mob().await?.kind, 57);
        }
        assert!(attacked > 0);
        environment::held(&mut a, 0, 332, 0).await?;
        a.use_face(-1, 255, -1, 255).await?;
        assert_eq!(a.object(61, 0).await?, b.object(61, 0).await?);
        for p in [&mut a, &mut b] {
            p.status(attacked, 2).await?;
            p.fence().await?;
            assert!(p.statuses.is_empty());
        }
        game.stop().await?;
        let before = CELLS.map(|(x, y, z)| cell(dir.path(), x, y, z, false).unwrap());
        assert!(
            before[..4].iter().all(|&v| (400..800).contains(&v)),
            "{before:?}"
        );
        assert_eq!(before[4..], [0, 0]);
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Pitcher").await?;
        let mut b = Peer::join(game.addr, "Witness").await?;
        for _ in CELLS {
            assert_eq!(a.mob().await?.kind, 57);
            assert_eq!(b.mob().await?.kind, 57);
        }
        tokio::time::sleep(Duration::from_millis(400)).await;
        game.stop().await?;
        for (i, (x, y, z)) in CELLS.into_iter().enumerate() {
            let now = cell(dir.path(), x, y, z, false)?;
            assert_eq!(now, before[i]);
        }
        Ok::<_, anyhow::Error>(())
    })
    .await?
}

#[tokio::test]
async fn killing_one_pigman_calls_an_unhurt_neighbor_to_the_striker_not_the_witness() -> Result<()>
{
    timeout(Duration::from_secs(16), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&cage(14, 4, 8))?;
            environment::supplies(&w, "striker", [14.5, 4., 6.5], &[(383, 1, 57), (276, 1, 0)])?;
            environment::supplies(&w, "witness", [18.5, 4., 6.5], &[])?;
        }
        encounters::seed_entities(
            dir.path(),
            vec![encounters::native_mob(
                "PigZombie",
                [14.5, 4., 8.5],
                &[("Health", Value::Short(1))],
            )],
        )?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Striker").await?;
        let mut b = Peer::join(game.addr, "Witness").await?;
        let primary = a.mob().await?;
        assert_eq!(primary.id, b.mob().await?.id);
        tokio::time::sleep(Duration::from_millis(3100)).await;
        environment::held(&mut a, 0, 383, 57).await?;
        a.use_face(17, 3, 6, 1).await?;
        let ally = a.mob().await?;
        assert_eq!((ally.kind, ally.id), (57, b.mob().await?.id));
        tokio::time::sleep(Duration::from_millis(500)).await;
        for p in [&mut a, &mut b] {
            p.fence().await?;
            assert_eq!(p.vitals.unwrap().0, 20);
        }
        environment::held(&mut a, 1, 276, 0).await?;
        a.attack(primary.id).await?;
        for p in [&mut a, &mut b] {
            p.status(primary.id, 3).await?;
            p.mob_position(ally.id, |pos| pos[0] < 16 * 32).await?;
            assert!(!p.statuses.contains(&(ally.id, 2)));
        }
        b.status(a.entity, 2).await?;
        a.fence().await?;
        assert_eq!(a.vitals.unwrap().0, 17);
        assert_eq!(b.vitals.unwrap().0, 20);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_native_low_anger_value_still_drives_pursuit_after_spawn_protection() -> Result<()> {
    for (difficulty, damage) in [(1, 3), (2, 5), (3, 7)] {
        timeout(Duration::from_secs(15), async {
            let dir = tempfile::tempdir()?;
            {
                let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
                environment::supplies(&w, "runner", [7.5, 4., 5.5], &[])?;
                environment::supplies(&w, "witness", [14.5, 4., 5.5], &[])?;
            }
            encounters::seed_entities(
                dir.path(),
                vec![encounters::native_mob(
                    "PigZombie",
                    [7.5, 4., 8.5],
                    &[("Anger", Value::Short(5))],
                )],
            )?;
            let mut cfg: Config = toml::from_str(include_str!("../../server.example.toml"))?;
            cfg.world = dir.path().to_owned();
            cfg.game_mode = Some(Mode::Survival);
            cfg.difficulty = difficulty;
            cfg.view_distance = 2;
            cfg.spawn_animals = false;
            cfg.spawn_monsters = false;
            let game = Running::listen(cfg).await?;
            let mut a = Peer::join(game.addr, "Runner").await?;
            let mut b = Peer::join(game.addr, "Witness").await?;
            assert_eq!(a.mob().await?.id, b.mob().await?.id);
            for n in 1..=2 {
                assert_eq!(a.health().await?.0, 20 - n * damage);
                b.status(a.entity, 2).await?;
            }
            game.stop().await?;
            assert_eq!(cell(dir.path(), 7, 4, 8, false)?, 5);
            Ok::<_, anyhow::Error>(())
        })
        .await??;
    }
    Ok(())
}
