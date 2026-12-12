use super::{
    environment::{p, supplies},
    *,
};
use crate::{config::Mode, world::World};

#[tokio::test]
async fn peaceful_jungle_census_sees_families_on_grass_and_keeps_both_kittens() -> Result<()> {
    let dir = tempfile::tempdir()?;
    {
        let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
        let mut blocks = Vec::new();
        for x in -48_i32..64 {
            for z in -48_i32..64 {
                let floor = match (x + 48) / 16 {
                    0 | 1 => 18,
                    5 => 3,
                    6 => 1,
                    _ => 2,
                };
                let h = match (z + 48) / 16 {
                    0 => 61,
                    1 => 62,
                    2 => 63,
                    _ => 64,
                };
                blocks.push((p(x, h, z), floor, if floor == 18 { 4 } else { 0 }));
            }
        }
        w.fixture_blocks(&blocks)?;
        for x in -3..=3 {
            for z in -3..=3 {
                w.fixture_biome(
                    (x, z),
                    match z {
                        3 => 4,
                        -1 | 1 => 22,
                        _ => 21,
                    },
                )?;
            }
        }
        w.save_time(6000)?;
        for name in ["scout", "witness"] {
            supplies(&w, name, [8.5, 65., 8.5], &[])?;
        }
    }
    if let Some(dest) = std::env::var_os("KOUSAKA_QA_CAT_GROUNDS") {
        export_region_fixture(dir.path(), Path::new(&dest))?;
    }
    let center = [8.5, 65., 8.5];
    {
        let tmp = tempfile::tempdir()?;
        let controls = tmp.path().join("controls");
        export_region_fixture(dir.path(), &controls)?;
        let mut w = World::open(&controls)?;
        w.difficulty = 0;
        w.view(1, (0, 0), 4, &Default::default())?;
        let players = [crate::world::MobPlayer {
            id: 1,
            pos: center,
            look: [0.; 2],
            held: 0,
            name: "Scout".into(),
        }];
        // Same monster pass, but animals disabled. Then exercise the
        // administrator switch for disabling the entire monster pass.
        w.frequent_group(&players, 6000, false, 29)?;
        for clock in (0..400).step_by(20) {
            w.populate(&players, 6000, clock, true, false)?;
        }
        assert!(w.loaded_mobs().all(|m| m.kind != 98));
    }
    timeout(Duration::from_secs(45), async {
        for join in 0..2 {
            let mut cfg: Config = toml::from_str(include_str!("../../server.example.toml"))?;
            cfg.world = dir.path().to_owned();
            cfg.difficulty = 0;
            cfg.spawn_monsters = false;
            cfg.spawn_animals = false;
            cfg.view_distance = 4;
            let game = Running::listen(cfg).await?;
            let mut a = Peer::join(game.addr, "Scout").await?;
            let mut b = Peer::join(game.addr, "Witness").await?;
            if join == 0 {
                for seed in [29, 150] {
                    game.state.upgrade().unwrap().replay_hostile_spawns(seed)?;
                }
            }
            let mut census = Vec::new();
            for peer in [&mut a, &mut b] {
                let mut seen = std::collections::BTreeMap::new();
                while seen.len() < 6 {
                    let m = peer.mob().await?;
                    assert_eq!(m.kind, 98);
                    let age = m.meta[&12];
                    assert_eq!(m.meta[&16], 0);
                    assert_eq!(m.meta[&18], 0);
                    assert!(age == 0 || (-24000..-22000).contains(&age));
                    let pos = m.pos.map(|v| v.div_euclid(32));
                    if join == 0 {
                        assert!(matches!(pos, [6, 63, -21] | [26, 65, 24]), "{pos:?}");
                        assert_eq!(peer.at(pos[0], pos[1] as u8 - 1, pos[2]).id, 2);
                    }
                    seen.insert(m.id, (pos, age < 0));
                }
                assert_eq!(seen.values().filter(|v| v.1).count(), 4);
                if join == 0 {
                    for pos in [[6, 63, -21], [26, 65, 24]] {
                        assert_eq!(seen.values().filter(|v| v.0 == pos && v.1).count(), 2);
                        assert_eq!(seen.values().filter(|v| v.0 == pos && !v.1).count(), 1);
                    }
                }
                census.push(seen);
            }
            let ids = |i: usize| {
                census[i]
                    .iter()
                    .map(|(id, x)| (*id, x.1))
                    .collect::<Vec<_>>()
            };
            assert_eq!(ids(0), ids(1));
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}
