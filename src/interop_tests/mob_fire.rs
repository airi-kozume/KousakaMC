//! Keepers light and extinguish a fire inside a cattle pen.
use super::*;

async fn pen(roof: bool) -> Result<()> {
    timeout(Duration::from_secs(27), async {
        let tmp = tempfile::tempdir()?;
        weather::prepare(tmp.path(), false, 12000)?;
        {
            let mut w = crate::world::World::open(tmp.path())?;
            let mut walls = Vec::new();
            for (x, z) in [(10, 8), (12, 8), (11, 7), (11, 9)] {
                for y in [4, 5] {
                    walls.push((environment::p(x, y, z), 20, 0));
                }
            }
            if roof {
                walls.push((environment::p(11, 6, 8), 20, 0));
            }
            w.fixture_blocks(&walls)?;
            environment::supplies(&w, "keeper", [9.5, 4., 8.5], &[])?;
            environment::supplies(&w, "witness", [7.5, 4., 8.5], &[])?;
        }
        let g = Running::start(tmp.path()).await?;
        let mut a = Peer::join(g.addr, "Keeper").await?;
        let mut b = Peer::join(g.addr, "Witness").await?;
        a.select(383, 92).await?;
        a.use_face(11, 3, 8, 1).await?;
        let cow = b.mob().await?.id;
        assert_eq!(a.mob().await?.id, cow);
        a.select(259, 0).await?;
        a.use_face(11, 3, 8, 1).await?;
        for p in [&mut a, &mut b] {
            p.expect_change([11, 4, 8], 51, 0).await?;
        }
        if roof {
            b.field_matches(cow, 0, |flags| flags & 1 != 0).await?;
        }
        for _ in 0..3 {
            b.status(cow, 2).await?;
        }
        a.dig_status(11, 3, 8, 0).await?;
        for p in [&mut a, &mut b] {
            p.expect_change([11, 4, 8], 0, 0).await?;
        }
        g.stop().await?;
        let saved = splash::saved_creatures(tmp.path(), (0, 0))?;
        assert_eq!(saved["Cow"].0, 7);
        let g = Running::start(tmp.path()).await?;
        let mut b = Peer::join(g.addr, "Witness").await?;
        let mut c = Peer::join(g.addr, "Visitor").await?;
        let mob = b.mob().await?;
        assert_eq!(mob.id, c.mob().await?.id);
        assert_eq!(mob.meta[&0] & 1, i32::from(roof));
        if roof {
            for p in [&mut b, &mut c] {
                p.status(mob.id, 3).await?;
            }
            assert_eq!(b.drop_of_kind(364).await?.0, c.drop_of_kind(364).await?.0);
        } else {
            tokio::time::sleep(Duration::from_millis(1600)).await;
            b.fence().await?;
            c.fence().await?;
        }
        g.stop().await?;
        if !roof {
            assert_eq!(splash::saved_creatures(tmp.path(), (0, 0))?["Cow"].0, 7);
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn rain_extinguishes_a_cow_but_each_half_second_on_fire_hurts() -> Result<()> {
    pen(false).await
}

#[tokio::test]
async fn a_sheltered_cow_continues_burning_after_the_keeper_puts_out_the_fire() -> Result<()> {
    pen(true).await
}

#[tokio::test]
async fn keepers_recover_cooked_beef_from_a_native_burning_cow() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path().join("farm");
        if let Some(source) = std::env::var_os("KOUSAKA_QA_NATIVE_BURN") {
            export_region_fixture(Path::new(&source), &dir)?;
        } else {
            weather::prepare(&dir, false, 6000)?;
            let mut w = crate::world::World::open(&dir)?;
            let mut roof = vec![(environment::p(11, 6, 8), 20, 0)];
            for (x, z) in [(10, 8), (12, 8), (11, 7), (11, 9)] {
                for y in [4, 5] {
                    roof.push((environment::p(x, y, z), 20, 0));
                }
            }
            w.fixture_blocks(&roof)?;
            drop(w);
            encounters::seed_entities(
                &dir,
                vec![encounters::native_mob(
                    "Cow",
                    [11.5, 4., 8.5],
                    &[
                        ("Health", fastnbt::Value::Short(1)),
                        ("Fire", fastnbt::Value::Short(32)),
                    ],
                )],
            )?;
        }
        {
            let w = crate::world::World::open(&dir)?;
            for (name, x) in [("keeper", 7.5), ("witness", 8.5)] {
                environment::supplies(&w, name, [x, 4., 8.5], &[])?;
            }
        }
        let g = Running::start(&dir).await?;
        let mut a = Peer::join(g.addr, "Keeper").await?;
        let mut b = Peer::join(g.addr, "Witness").await?;
        let cow = a.mob().await?;
        assert_eq!((cow.kind, cow.meta[&0] & 1), (92, 1));
        assert_eq!(b.mob().await?.id, cow.id);
        for p in [&mut a, &mut b] {
            p.status(cow.id, 3).await?;
        }
        let (id, _) = a.drop_of_kind(364).await?;
        assert_eq!(b.drop_of_kind(364).await?.0, id);
        b.travel([11.5, 4., 8.5], false).await?;
        let recipient = b.entity;
        for p in [&mut a, &mut b] {
            p.collected(id, recipient).await?;
        }
        g.stop().await
    })
    .await?
}

async fn wet_pen(kind: i16, roof: bool) -> Result<()> {
    timeout(Duration::from_secs(30), async {
        let tmp = tempfile::tempdir()?;
        weather::prepare(tmp.path(), false, 12000)?;
        {
            let mut w = crate::world::World::open(tmp.path())?;
            let mut walls = Vec::new();
            for (x, z) in [(10, 8), (12, 8), (11, 7), (11, 9)] {
                for y in 4..=6 {
                    walls.push((environment::p(x, y, z), 20, 0));
                }
            }
            if roof {
                walls.push((environment::p(11, 7, 8), 20, 0));
            }
            w.fixture_blocks(&walls)?;
            environment::supplies(&w, "keeper", [9.5, 4., 8.5], &[])?;
            environment::supplies(&w, "witness", [7.5, 4., 8.5], &[])?;
        }
        let g = Running::start(tmp.path()).await?;
        let mut a = Peer::join(g.addr, "Keeper").await?;
        let mut b = Peer::join(g.addr, "Witness").await?;
        if kind == 97 {
            a.select(80, 0).await?;
            for y in [3, 4] {
                a.use_face(11, y, 8, 1).await?;
                a.expect_change([11, i32::from(y) + 1, 8], 80, 0).await?;
            }
            a.select(86, 0).await?;
            a.use_face(11, 5, 8, 1).await?;
        } else {
            a.select(383, kind).await?;
            a.use_face(11, 3, 8, 1).await?;
        }
        let mob = b.mob().await?;
        assert_eq!(kind, i16::from(mob.kind));
        let id = mob.id;
        assert_eq!(id, a.mob().await?.id);
        if roof {
            tokio::time::sleep(Duration::from_millis(1100)).await;
            for p in [&mut a, &mut b] {
                p.fence().await?;
                assert!(!p.statuses.contains(&(id, 2)));
            }
            a.select(9, 0).await?;
            a.use_face(11, 3, 8, 1).await?;
            for p in [&mut a, &mut b] {
                p.expect_change([11, 4, 8], 9, 0).await?;
            }
        }

        if kind == 58 {
            for p in [&mut a, &mut b] {
                p.status(id, 2).await?;
                p.mob_position(id, |pos| pos[0].abs_diff(368) + pos[2].abs_diff(272) > 80)
                    .await?;
            }
            return g.stop().await;
        }

        let hp = if kind == 61 { 20 } else { 4 };
        for p in [&mut a, &mut b] {
            for _ in 0..2 {
                p.status(id, 2).await?;
            }
        }
        g.stop().await?;
        let species = if kind == 61 { "Blaze" } else { "SnowMan" };
        let saved = splash::saved_creatures(tmp.path(), (0, 0))?;
        assert_eq!(saved[species].0, hp - 2);

        let g = Running::start(tmp.path()).await?;
        let mut b = Peer::join(g.addr, "Witness").await?;
        let mut c = Peer::join(g.addr, "Visitor").await?;
        let id = b.mob().await?.id;
        assert_eq!(id, c.mob().await?.id);
        let start = std::time::Instant::now();
        for p in [&mut b, &mut c] {
            for _ in 0..hp - 2 {
                p.status(id, 2).await?;
            }
            p.status(id, 3).await?;
        }
        if kind == 61 {
            assert!(start.elapsed() >= Duration::from_secs(7));
        }
        g.stop().await
    })
    .await?
}

#[tokio::test]
async fn rain_hurts_blazes_and_snow_golems_and_chases_endermen_out_of_the_pen() -> Result<()> {
    for kind in [58, 97, 61] {
        wet_pen(kind, false).await?;
    }
    Ok(())
}

#[tokio::test]
async fn a_glass_roof_keeps_mobs_dry_until_the_keeper_floods_the_pen() -> Result<()> {
    for kind in [58, 97, 61] {
        wet_pen(kind, true).await?;
    }
    Ok(())
}

#[tokio::test]
async fn two_builders_harvest_forest_snow_beside_a_hot_desert_pen() -> Result<()> {
    timeout(Duration::from_secs(25), async {
        let tmp = tempfile::tempdir()?;
        {
            let mut w = crate::world::World::open(tmp.path())?;
            w.fixture_biome((0, 0), 4)?;
            w.fixture_biome((1, 0), 2)?;
            let mut walls = Vec::new();
            for x in [14, 17] {
                for (dx, dz) in [(0, 1), (0, -1), (-1, 0), (1, 0)] {
                    for y in [4, 5] {
                        walls.push((environment::p(x + dx, y, 8 + dz), 20, 0));
                    }
                }
                walls.push((environment::p(x, 7, 8), 20, 0));
            }
            w.fixture_blocks(&walls)?;
            environment::supplies(&w, "keeper", [15.5, 4., 6.5], &[])?;
            environment::supplies(&w, "witness", [16.5, 4., 6.5], &[])?;
        }
        let g = Running::start(tmp.path()).await?;
        let mut a = Peer::join(g.addr, "Keeper").await?;
        let mut b = Peer::join(g.addr, "Witness").await?;
        for x in [14, 17] {
            a.select(80, 0).await?;
            for y in [3, 4] {
                a.use_face(x, y, 8, 1).await?;
                a.expect_change([x, i32::from(y) + 1, 8], 80, 0).await?;
            }
            b.select(86, 0).await?;
            b.use_face(x, 5, 8, 1).await?;
            let m = a.mob().await?;
            assert_eq!((m.kind, m.id), (97, b.mob().await?.id));
            if x == 14 {
                for p in [&mut a, &mut b] {
                    p.expect_change([14, 4, 8], 78, 0).await?;
                }
                a.dig(14, 4, 8).await?;
                for p in [&mut a, &mut b] {
                    p.expect_change([14, 4, 8], 78, 0).await?;
                    assert!(!p.statuses.contains(&(m.id, 2)));
                }
            } else {
                for p in [&mut a, &mut b] {
                    for _ in 0..4 {
                        p.status(m.id, 2).await?;
                    }
                    p.status(m.id, 3).await?;
                    assert!(!p.queued_change([17, 4, 8], 78));
                }
            }
        }
        g.stop().await?;
        assert_eq!(splash::saved_creatures(tmp.path(), (0, 0))?["SnowMan"].0, 4);
        let g = Running::start(tmp.path()).await?;
        for name in ["Witness", "Visitor"] {
            let mut p = Peer::join(g.addr, name).await?;
            assert_eq!(p.mob().await?.kind, 97);
            for (x, biome, block) in [(14, 4, 78), (17, 2, 0)] {
                assert_eq!(p.biome(x, 8), biome);
                let tile = p.at(x, 4, 8);
                assert_eq!((tile.id, tile.meta, tile.sky), (block, 0, 15));
            }
        }
        g.stop().await
    })
    .await?
}
