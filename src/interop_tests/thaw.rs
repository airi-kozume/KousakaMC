//! Heat controls at equal distances from glowstone beside ice and thin snow.
use super::{environment::p, *};
use crate::world::World;

fn heat_field(dir: &Path) -> Result<()> {
    let mut w = World::open(dir)?;
    let mut blocks = Vec::new();
    for x in 3..=28 {
        blocks.push((p(x, 4, 4), 89, 0));
        blocks.push((p(x, 4, 20), 89, 0));
        for dist in 1..=7 {
            blocks.push((p(x, 4, 4 + dist), 79, 0));
            blocks.push((p(x, 4, 20 + dist), 78, 0));
        }
    }
    w.fixture_blocks(&blocks)?;
    for (name, x) in [("mason", 15.5), ("keeper", 17.5)] {
        environment::supplies(&w, name, [x, 4., 14.5], &[])?;
    }
    Ok(())
}

fn thawed(peer: &Peer, x: i32, z: i32) -> bool {
    let ice = peer.at(x, 4, z);
    matches!(ice.id, 8 | 9) && ice.meta == 0
}

#[tokio::test]
async fn builders_heat_a_snowbank_and_an_ice_shelf_then_reopen_the_meltwater() -> Result<()> {
    timeout(Duration::from_secs(50), async {
        let tmp = tempfile::tempdir()?;
        let world = tmp.path().join("shelf");
        if let Some(src) = std::env::var_os("KOUSAKA_QA_THAWED_NATIVE") {
            export_region_fixture(Path::new(&src), &world)?;
            let w = World::open(&world)?;
            for (name, x) in [("mason", 15.5), ("keeper", 17.5)] {
                environment::supplies(&w, name, [x, 4., 14.5], &[])?;
            }
        } else {
            heat_field(&world)?;
        }
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_HEAT_FIELD") {
            export_region_fixture(&world, Path::new(&dest))?;
        }
        let game = Running::start(&world).await?;
        let mut a = Peer::join(game.addr, "Mason").await?;
        let mut b = Peer::join(game.addr, "Keeper").await?;
        for c in [&a, &b] {
            ensure!(c.at(15, 4, 7).light == 8 && c.at(15, 4, 24).light == 11);
        }
        for n in 0..39 {
            game.state
                .upgrade()
                .unwrap()
                .replay_plant_ticks(0xbeef00 + n)?;
            if n % 5 == 0 {
                a.fence().await?;
                b.fence().await?;
            }
        }
        for c in [&mut a, &mut b] {
            c.fence().await?;
            for x in 8..=23 {
                ensure!(
                    c.at(x, 4, 7).id == 79 && c.at(x, 4, 24).id == 78,
                    "cold controls at {x}"
                );
            }
            ensure!((8..=23).filter(|&x| thawed(c, x, 6)).count() >= 10);
            ensure!((8..=23).filter(|&x| c.at(x, 4, 23).id == 0).count() >= 10);
            ensure!(c.at(15, 4, 27).id == 78 && c.at(17, 4, 11).id == 79);
        }
        a.travel([15.5, 4., 29.5], false).await?;
        b.travel([17.5, 4., 13.5], false).await?;
        a.select(89, 0).await?;
        a.use_face(15, 3, 28, 1).await?;
        b.select(89, 0).await?;
        b.use_face(17, 3, 12, 1).await?;
        for c in [&mut a, &mut b] {
            c.expect_change([15, 4, 28], 89, 0).await?;
            c.expect_change([17, 4, 12], 89, 0).await?;
        }
        for n in 0..96 {
            game.state
                .upgrade()
                .unwrap()
                .replay_plant_ticks(0xbeefbc + n)?;
            a.fence().await?;
            b.fence().await?;
            if a.at(15, 4, 27).id == 0 && thawed(&a, 17, 11) {
                break;
            }
        }
        for c in [&mut a, &mut b] {
            c.fence().await?;
            ensure!(c.at(15, 4, 27).id == 0 && thawed(c, 17, 11));
            ensure!(c.observed_drops(332).await?.is_empty());
        }
        game.stop().await?;
        let game = Running::start(&world).await?;
        for name in ["Mason", "Keeper"] {
            let c = Peer::join(game.addr, name).await?;
            ensure!(c.at(15, 4, 27).id == 0 && thawed(&c, 17, 11));
            ensure!(c.at(25, 4, 27).id == 78 && c.at(25, 4, 11).id == 79);
        }
        game.stop().await
    })
    .await?
}
