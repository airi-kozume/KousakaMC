//! A library visit, a walk to the fields and a later visit in one generated village.
use super::*;
use std::collections::BTreeMap;

async fn residents(p: &mut Peer) -> Result<BTreeMap<i32, i32>> {
    population(p, [0, 0, 0, 1, 2, 3, 4]).await
}

async fn population(p: &mut Peer, expected: [i32; 7]) -> Result<BTreeMap<i32, i32>> {
    let mut residents = BTreeMap::new();
    for _ in 0..7 {
        let m = p.mob().await?;
        assert_eq!((m.kind, m.meta[&12]), (120, 0));
        residents.insert(m.id, m.meta[&16]);
    }
    let mut jobs: Vec<_> = residents.values().copied().collect();
    jobs.sort_unstable();
    assert_eq!(jobs, expected);
    Ok(residents)
}

async fn follow_road(p: &mut Peer, x: i32, z: i32) -> Result<()> {
    let mut xx = p.pos[0].floor() as i32;
    let mut zz = p.pos[2].floor() as i32;
    assert!(xx == x || zz == z);
    while (xx, zz) != (x, z) {
        xx += (x - xx).signum();
        zz += (z - zz).signum();
        assert!(
            matches!(p.at(xx, 92, zz).id, 2 | 4 | 13),
            "no road support at {xx} {zz}"
        );
        for y in [93, 94] {
            let b = p.at(xx, y, zz);
            assert!(
                matches!(b.id, 0 | 31) || (b.id == 64 && p.at(xx, 93, zz).meta & 4 != 0),
                "blocked route at {xx} {y} {zz} by {}",
                b.id
            );
        }
        p.step([xx as f64 + 0.5, 93., zz as f64 + 0.5], true)
            .await?;
        tokio::time::sleep(Duration::from_millis(130)).await;
    }
    p.fence().await
}

#[tokio::test]
async fn two_neighbors_leave_the_library_harvest_and_revisit_all_five_professions() -> Result<()> {
    timeout(Duration::from_secs(75), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(12),
            )?;
            environment::supplies(&w, "reader", [109.5, 93., 161.5], &[])?;
            environment::supplies(&w, "grower", [109.5, 93., 164.5], &[(295, 2, 0)])?;
            environment::supplies(&w, "visitor", [112.5, 93., 178.5], &[])?;
        }
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_VILLAGE_WALK") {
            let mut w = World::open(dir.path())?;
            w.view(1, (6, 10), 3, &Default::default())?;
            drop(w);
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let mut cfg: Config = toml::from_str(include_str!("../../../server.overworld.toml"))?;
        cfg.world = dir.path().to_owned();
        cfg.view_distance = 3;
        cfg.spawn_animals = false;
        cfg.spawn_monsters = false;
        cfg.operators = vec!["Reader".into()];
        let game = Running::listen(cfg).await?;
        let mut a = join(&game, "Reader").await?;
        let mut b = join(&game, "Grower").await?;
        let first = residents(&mut a).await?;
        assert_eq!(first, residents(&mut b).await?);
        a.use_face(109, 93, 162, 1).await?;
        for p in [&mut a, &mut b] {
            p.expect_change([109, 93, 162], 64, 5).await?;
        }
        follow_road(&mut a, 109, 163).await?;
        b.use_face(109, 94, 162, 1).await?;
        for p in [&mut a, &mut b] {
            p.expect_change([109, 93, 162], 64, 1).await?;
        }
        follow_road(&mut a, 107, 163).await?;
        follow_road(&mut b, 109, 163).await?;
        for (x, z) in [(101, 163), (101, 174), (111, 174), (111, 178)] {
            tokio::try_join!(follow_road(&mut a, x, z), follow_road(&mut b, x, z))?;
        }
        follow_road(&mut b, 112, 178).await?;
        for p in [&a, &b] {
            assert_eq!(p.at(105, 82, 178).id, 4);
            for y in 83..=93 {
                assert_eq!(p.at(105, y, 178).id, 9);
                assert_eq!(p.at(104, y, 178).id, 4);
            }
            assert_eq!(p.at(113, 93, 180).id, 9);
            assert_eq!(p.at(111, 93, 179).id, 17);
            assert_eq!((p.at(111, 94, 180).id, p.at(111, 94, 180).meta), (59, 7));
        }
        a.dig(111, 94, 180).await?;
        for p in [&mut a, &mut b] {
            p.expect_change([111, 94, 180], 0, 0).await?;
        }
        assert_eq!(
            a.spawned_item((296, 1, 0)).await?.0,
            b.spawned_item((296, 1, 0)).await?.0
        );
        environment::held(&mut b, 0, 295, 0).await?;
        b.use_face(111, 93, 180, 1).await?;
        for p in [&mut a, &mut b] {
            p.expect_change([111, 94, 180], 59, 0).await?;
        }
        a.chat("/time set 12700").await?;
        a.fence().await?;
        let mut c = join(&game, "Visitor").await?;
        assert!(
            (12700..13500).contains(&c.initial_time.rem_euclid(24000)),
            "dusk {}",
            c.initial_time
        );
        assert_eq!(first, residents(&mut c).await?);
        assert_eq!(c.at(111, 94, 180).id, 59);
        game.stop().await?;
        let game = start(dir.path()).await?;
        let mut a = join(&game, "Reader").await?;
        let mut b = join(&game, "Grower").await?;
        assert_eq!(residents(&mut a).await?, residents(&mut b).await?);
        for p in [&a, &b] {
            assert!((12700..13500).contains(&p.initial_time.rem_euclid(24000)));
            assert_eq!(p.at(111, 94, 180).id, 59);
            assert!(p.at(111, 94, 180).meta < 7);
            assert_eq!(p.at(109, 94, 162).id, 64);
            assert_eq!(p.at(109, 93, 162).id, 64);
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn two_neighbors_climb_a_gravel_approach_across_a_generation_cell() -> Result<()> {
    timeout(Duration::from_secs(50), async {
        let dir = tempfile::tempdir()?;
        {
            let world = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(12),
            )?;
            environment::supplies(&world, "hiker", [122.5, 93., 173.5], &[])?;
            environment::supplies(&world, "guide", [122.5, 93., 175.5], &[])?;
        }
        for returning in [false, true] {
            let game = start(dir.path()).await?;
            let mut a = join(&game, "Hiker").await?;
            let mut b = join(&game, "Guide").await?;
            for p in [&a, &b] {
                assert_eq!(p.pos[0], if returning { 129.5 } else { 122.5 });
                assert_eq!(p.pos[1], if returning { 94. } else { 93. });
                for x in 122..=129 {
                    let y = if x == 129 { 93 } else { 92 };
                    for z in 173..=175 {
                        assert_eq!(p.at(x, y, z).id, 13);
                        assert!(matches!(p.at(x, y - 1, z).id, 1 | 3 | 12 | 24));
                        assert_eq!(p.at(x, y + 1, z).id, 0);
                        assert_eq!(p.at(x, y + 2, z).id, 0);
                    }
                }
            }
            for step in 1..=7 {
                let x = if returning { 129 - step } else { 122 + step };
                for p in [&mut a, &mut b] {
                    let z = p.pos[2];
                    // Rise before crossing the step uphill, leave the ledge before descending.
                    if x == 129 || (returning && step == 1) {
                        p.step([128.5, 94., z], false).await?;
                    }
                    let y = if x == 129 { 94. } else { 93. };
                    p.step([x as f64 + 0.5, y, z], true).await?;
                }
                tokio::time::sleep(Duration::from_millis(150)).await;
            }
            for p in [&mut a, &mut b] {
                p.fence().await?;
                assert_eq!(p.corrections, 0);
            }
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn two_librarians_work_on_opposite_sides_of_a_mirrored_village_after_restart() -> Result<()> {
    timeout(Duration::from_secs(45), async {
        let dir = tempfile::tempdir()?;
        {
            let world = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(31),
            )?;
            environment::supplies(&world, "north", [200.5, 76., 204.5], &[])?;
            environment::supplies(&world, "south", [208.5, 76., 235.5], &[])?;
        }
        let jobs = [0, 0, 0, 1, 1, 2, 4];
        for restored in [false, true] {
            let game = start(dir.path()).await?;
            let mut a = join(&game, "North").await?;
            let mut b = join(&game, "South").await?;
            assert_eq!(
                population(&mut a, jobs).await?,
                population(&mut b, jobs).await?
            );
            for peer in [&a, &b] {
                assert_eq!(peer.at(202, 78, 201).id, 47);
                assert_eq!(peer.at(203, 77, 235).id, 47);
                assert_eq!(peer.at(205, 77, 237).id, 72);
                assert_eq!(peer.at(208, 75, 235).id, 13);
                assert_eq!(peer.at(207, 76, 235).meta, if restored { 6 } else { 2 });
            }
            if !restored {
                b.use_face(207, 76, 235, 1).await?;
                for peer in [&mut a, &mut b] {
                    peer.expect_change([207, 76, 235], 64, 6).await?;
                }
                for x in [207, 206, 205] {
                    b.step([x as f64 + 0.5, 76., 235.5], true).await?;
                    tokio::time::sleep(Duration::from_millis(150)).await;
                }
                b.fence().await?;
                assert_eq!(b.corrections, 0);
            }
            for (p, pos) in [(&mut a, [199, 76, 204]), (&mut b, [203, 76, 233])] {
                let (id, slots) = p.open_container(pos, 1, 9).await?;
                assert_eq!(slots[..10], [None; 10]);
                p.socket.write_all(&[0x65, id]).await?;
            }
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn long_lane_neighbors_walk_past_a_second_field_and_two_more_homes() -> Result<()> {
    timeout(Duration::from_secs(50), async {
        let dir = tempfile::tempdir()?;
        {
            let world = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(7261),
            )?;
            environment::supplies(&world, "east", [175.5, 91., 119.5], &[])?;
            environment::supplies(&world, "west", [173.5, 91., 119.5], &[])?;
        }
        let jobs = [0, 0, 0, 0, 1, 1, 3];
        for returning in [false, true] {
            // At Z 128 the northern cottages are three columns away.
            let game = Running::settings(dir.path(), &[], Some(Mode::Survival), 3, false).await?;
            let mut a = join(&game, "East").await?;
            let mut b = join(&game, "West").await?;
            assert_eq!(
                population(&mut a, jobs).await?,
                population(&mut b, jobs).await?
            );
            for peer in [&a, &b] {
                for x in 156..=174 {
                    assert_eq!(peer.at(x, 90, 121).id, 13);
                }
                for z in 123..=129 {
                    for x in [156, 162] {
                        // Neighboring farmland can wake a source before the next fluid tick.
                        let water = peer.at(x, 91, z);
                        assert!(matches!(water.id, 8 | 9));
                        assert_eq!(water.meta, 0);
                        assert_eq!(peer.at(x + 1, 91, z).id, 60);
                        assert_eq!(peer.at(x + 1, 92, z).id, 59);
                    }
                }
                for z in 118..=136 {
                    for x in 173..=175 {
                        assert_eq!(peer.at(x, 90, z).id, 13);
                        assert_eq!(peer.at(x, 91, z).id, 0);
                        assert_eq!(peer.at(x, 92, z).id, 0);
                    }
                }
                assert_eq!(peer.at(181, 91, 128).id, 47);
                assert_eq!(peer.at(167, 91, 125).id, 58);
                assert_eq!(peer.at(177, 91, 127).meta, if returning { 4 } else { 0 });
                assert_eq!(peer.at(171, 91, 127).meta, if returning { 6 } else { 2 });
            }
            if !returning {
                for z in 120..=128 {
                    a.step([175.5, 91., z as f64 + 0.5], true).await?;
                    b.step([173.5, 91., z as f64 + 0.5], true).await?;
                    tokio::time::sleep(Duration::from_millis(150)).await;
                }
                a.use_face(177, 91, 127, 1).await?;
                b.use_face(171, 91, 127, 1).await?;
                for peer in [&mut a, &mut b] {
                    peer.expect_change([177, 91, 127], 64, 4).await?;
                    peer.expect_change([171, 91, 127], 64, 6).await?;
                    peer.fence().await?;
                    assert_eq!(peer.corrections, 0);
                }
            }
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}
