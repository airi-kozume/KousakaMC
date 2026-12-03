//! A wet farm spans a plains field, snowy ground, and a desert.
use super::{
    enchanted_tools::{equip, tool},
    environment::p,
    *,
};
use crate::{config::Mode, world::World};

fn rainy_farm(dir: &Path) -> Result<()> {
    drop(World::open_mode(dir, Some(Mode::Survival))?);
    weather::prepare(dir, false, 6000)?;
    let mut w = World::open(dir)?;
    for (cx, biome) in [
        (0, 1),
        (1, 12),
        (2, 2),
        (3, 5),
        (4, 19),
        (5, 10),
        (6, 11),
        (7, 13),
        (8, 17),
        (9, 21),
        (10, 3),
    ] {
        w.fixture_biome((cx, 0), biome)?;
    }
    let mut blocks = Vec::new();
    for x in 11..=14 {
        for z in 7..=10 {
            blocks.push((p(x, 7, z), 20, 0));
        }
    }
    w.fixture_blocks(&blocks)?;
    equip(
        &w,
        "firebrand",
        [10.5, 4., 8.5],
        vec![tool(267, &[(20, 2)])?],
    )?;
    environment::supplies(&w, "walker", [12.5, 4., 8.5], &[])?;
    environment::supplies(&w, "witness", [13.5, 4., 11.5], &[])?;
    Ok(())
}

#[tokio::test]
async fn a_burning_player_leaves_a_glass_shelter_and_cools_in_the_rain() -> Result<()> {
    timeout(Duration::from_secs(24), async {
        let tmp = tempfile::tempdir()?;
        rainy_farm(tmp.path())?;
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_RAINY_FARM") {
            export_region_fixture(tmp.path(), Path::new(&dest))?;
        }
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_WET_SHELTER_CLIENT") {
            let dir = Path::new(&dest);
            export_region_fixture(tmp.path(), dir)?;
            let w = World::open(dir)?;
            let mut inv = crate::inventory::PlayerState::empty();
            inv.life.fire = 320;
            w.save_player(
                "houseprobe",
                &crate::play::Pose {
                    pos: [12.5, 4., 8.5],
                    look: [0., -12.],
                },
                &inv,
            )?;
        }
        let game = Running::configured(tmp.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Firebrand").await?;
        let mut b = Peer::join(game.addr, "Walker").await?;
        let mut c = Peer::join(game.addr, "Witness").await?;
        let id = b.entity;
        tokio::time::sleep(Duration::from_millis(3100)).await;
        a.attack(id).await?;
        b.field_matches(id, 0, |f| f & 1 != 0).await?;
        c.field_matches(id, 0, |f| f & 1 != 0).await?;
        let mut hp = b.vitals.unwrap().0;
        while hp > 13 {
            hp = b.health().await?.0;
        }
        b.step([12.5, 4., 11.5], true).await?;
        for p in [&mut b, &mut c] {
            p.field(id, 0, 0).await?;
        }
        tokio::time::sleep(Duration::from_millis(1200)).await;
        b.fence().await?;
        assert_eq!(b.vitals.unwrap().0, hp);
        game.stop().await?;
        let w = World::open(tmp.path())?;
        let (_, state) = w.player("walker")?.unwrap();
        assert!(state.life.fire <= 0);
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn farmers_sow_across_three_biomes_and_cut_a_skylight_into_the_dry_greenhouse() -> Result<()>
{
    timeout(Duration::from_secs(36), async {
        let tmp = tempfile::tempdir()?;
        rainy_farm(tmp.path())?;
        {
            let w = World::open(tmp.path())?;
            environment::supplies(&w, "farmer", [8.5, 4., 6.5], &[(292, 1, 0), (295, 12, 0)])?;
            environment::supplies(&w, "neighbor", [18.5, 4., 6.5], &[])?;
        }
        let game = Running::start(tmp.path()).await?;
        let mut a = Peer::join(game.addr, "Farmer").await?;
        let mut b = Peer::join(game.addr, "Neighbor").await?;
        for (i, x) in [6, 12, 22, 38].into_iter().enumerate() {
            a.step([f64::from(x) + 0.5, 4., 6.5], true).await?;
            environment::held(&mut a, 0, 292, i as i16).await?;
            a.use_face(x, 3, 8, 1).await?;
            b.expect_change([x, 3, 8], 60, 0).await?;
            environment::held(&mut a, 1, 295, 0).await?;
            a.use_face(x, 3, 8, 1).await?;
            b.expect_change([x, 4, 8], 59, 0).await?;
        }
        for seed in 0..300 {
            game.state
                .upgrade()
                .unwrap()
                .replay_plant_ticks(12529 + seed)?;
        }
        b.expect_change([6, 3, 8], 60, 7).await?;
        let late = Peer::join(game.addr, "Auditor").await?;
        {
            for (x, wet) in [(6, 7), (12, 0), (22, 0), (38, 0)] {
                let tile = late.at(x, 3, 8);
                assert_eq!((tile.id, tile.meta), (60, wet));
            }
        }
        b.step([12.5, 4., 8.5], true).await?;
        b.dig(12, 7, 8).await?;
        tokio::time::sleep(Duration::from_millis(660)).await;
        b.dig_status(12, 7, 8, 2).await?;
        b.expect_change([12, 7, 8], 0, 0).await?;
        for seed in 0..300 {
            game.state
                .upgrade()
                .unwrap()
                .replay_plant_ticks(13529 + seed)?;
        }
        b.expect_change([12, 3, 8], 60, 7).await?;
        game.stop().await?;
        let game = Running::start(tmp.path()).await?;
        let b = Peer::join(game.addr, "Neighbor").await?;
        assert_eq!(b.at(12, 3, 8).meta, 7);
        assert_eq!(b.at(22, 3, 8).meta, 0);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn noon_rain_extinguishes_one_zombie_while_a_glass_canopy_and_dry_biomes_leave_three_burning()
-> Result<()> {
    timeout(Duration::from_secs(27), async {
        let tmp = tempfile::tempdir()?;
        rainy_farm(tmp.path())?;
        let sites = [6, 13, 22, 38];
        {
            let mut w = World::open(tmp.path())?;
            let mut cages = vec![(p(13, 7, 12), 20, 0)];
            for x in sites {
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    for y in 4..=5 {
                        cages.push((p(x + dx, y, 12 + dz), 20, 0));
                    }
                }
            }
            w.fixture_blocks(&cages)?;
            environment::supplies(&w, "keeper", [7.5, 4., 14.5], &[(383, 4, 54)])?;
            environment::supplies(&w, "scout", [18.5, 4., 15.5], &[])?;
            if let Some(dest) = std::env::var_os("KOUSAKA_QA_RAIN_PENS") {
                export_region_fixture(tmp.path(), Path::new(&dest))?;
            }
        }
        let game = Running::configured(tmp.path(), &["Keeper"], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Keeper").await?;
        let mut b = Peer::join(game.addr, "Scout").await?;
        let mut ids = Vec::new();
        for x in sites {
            a.step([f64::from(x) + 0.5, 4., 14.5], true).await?;
            a.fence().await?;
            a.use_face(x, 3, 12, 1).await?;
            let mob = b.mob().await?;
            assert_eq!(mob.kind, 54);
            ids.push(mob.id);
        }
        for &id in &ids[1..] {
            b.field_matches(id, 0, |f| f & 1 != 0).await?;
        }
        b.fence().await?;
        assert_eq!(b.fields[&ids[0]][&0] & 1, 0);
        a.step([18.5, 4., 15.5], true).await?;
        a.chat("/toggledownfall").await?;
        b.field_matches(ids[0], 0, |f| f & 1 != 0).await?;
        a.chat("/toggledownfall").await?;
        b.field_matches(ids[0], 0, |f| f & 1 == 0).await?;
        let mut c = Peer::join(game.addr, "Visitor").await?;
        let mut flags = std::collections::HashMap::new();
        for _ in &sites {
            let mob = c.mob().await?;
            flags.insert(mob.id, mob.meta[&0] & 1);
        }
        assert_eq!(
            ids.iter().map(|i| flags[i]).collect::<Vec<_>>(),
            [0, 1, 1, 1]
        );
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn an_archer_on_a_lower_slab_keeps_burning_until_stepping_onto_wet_grass() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let tmp = tempfile::tempdir()?;
        rainy_farm(tmp.path())?;
        {
            let mut w = World::open(tmp.path())?;
            w.fixture_blocks(&[(p(6, 4, 8), 44, 0)])?;
            equip(&w, "fencer", [4.5, 4., 8.5], vec![tool(267, &[(20, 2)])?])?;
            environment::supplies(&w, "archer", [6.5, 4.5, 8.5], &[(261, 1, 0)])?;
        }
        let game = Running::start(tmp.path()).await?;
        let mut a = Peer::join(game.addr, "Fencer").await?;
        let mut b = Peer::join(game.addr, "Archer").await?;
        let id = b.entity;
        assert_eq!(b.entry_y, 4.5);
        tokio::time::sleep(Duration::from_millis(3100)).await;
        a.attack(id).await?;
        a.field_matches(id, 0, |f| f & 1 != 0).await?;
        let mut hp = b.health().await?.0;
        while hp > 13 {
            hp = b.health().await?.0;
        }
        b.step([6.5, 4., 9.5], true).await?;
        a.field_matches(id, 0, |f| f & 1 == 0).await?;
        game.stop().await?;
        assert!(
            World::open(tmp.path())?
                .player("archer")?
                .unwrap()
                .1
                .life
                .fire
                <= 0
        );
        Ok(())
    })
    .await?
}
