//! Two field observers inspect seasonal ground and ponds on both sides of a biome boundary.
use super::{environment::p, *};
use crate::world::World;
use anyhow::Context;

fn winter_fields(dir: &Path, wet: bool) -> Result<()> {
    if wet {
        weather::prepare(dir, false, 12000)?;
    }
    let mut w = World::open(dir)?;
    let mut blocks = Vec::new();
    for (cx, biome) in [(0, 12), (1, 5), (2, 1), (3, 2)] {
        for cz in 0..=1 {
            w.fixture_biome((cx, cz), biome)?;
        }
        let base = cx * 16;
        for x in 1..=14 {
            for z in 8..=14 {
                blocks.push((p(base + x, 3, z), 9, 0));
                if x >= 9 {
                    blocks.push((p(base + x, 6, z), 20, 0));
                }
            }
            // Strips of period materials expose how precipitation chooses its support.
            for (z, block, meta) in [
                (17, 1, 0),
                (18, 20, 0),
                (19, 44, 0),
                (20, 44, 8),
                (21, 18, 4),
                (22, 79, 0),
                (23, 53, 0),
            ] {
                blocks.push((p(base + x, 3, z), block, meta));
            }
            blocks.push((p(base + x, 3, 31), 89, 0));
            blocks.push((p(base + x, 3, 25), 9, 0));
        }
    }
    w.fixture_blocks(&blocks)?;
    for (name, x) in [("ranger", 15.5), ("lookout", 17.5)] {
        environment::supplies(&w, name, [x, 4., 6.5], &[])?;
    }
    Ok(())
}

fn water(peer: &Peer, x: i32, z: i32) -> bool {
    let cell = peer.at(x, 3, z);
    matches!(cell.id, 8 | 9) && cell.meta == 0
}

fn survey(peer: &Peer, wet: bool) -> Result<()> {
    for base in [0, 16, 32, 48] {
        let frigid = base < 32;
        let mut grass = 0;
        let mut ice = 0;
        for x in base + 1..=base + 14 {
            for z in 1..=6 {
                let cell = peer.at(x, 4, z);
                ensure!(matches!(cell.id, 0 | 78) && cell.meta == 0);
                grass += usize::from(cell.id == 78);
            }
            for z in 8..=14 {
                if x - base >= 9 || !frigid {
                    ensure!(water(peer, x, z), "covered or warm water at {x},3,{z}");
                } else if peer.at(x, 3, z).id == 79 {
                    ice += 1;
                }
                ensure!(peer.at(x, 4, z).id == 0 && peer.at(x, 7, z).id == 0);
            }
            for z in [18, 19, 20, 22, 23, 27, 28, 29, 30, 31] {
                ensure!(peer.at(x, 4, z).id == 0, "unexpected snow at {x},4,{z}");
            }
        }
        ensure!(
            (grass > 0) == (frigid && wet),
            "snow in biome at {base}: {grass}"
        );
        ensure!((ice > 0) == frigid, "ice in biome at {base}: {ice}");
        for z in [17, 21, 26] {
            let snowy = (base + 1..=base + 14).any(|x| peer.at(x, 4, z).id == 78);
            ensure!(
                snowy == (wet && frigid),
                "material/light strip {base},4,{z}"
            );
        }
    }
    Ok(())
}

async fn ponds(wet: bool) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let native = std::env::var_os(if wet {
        "KOUSAKA_QA_NATIVE_SNOW"
    } else {
        "KOUSAKA_QA_NATIVE_ICE"
    });
    let world = dir.path().join("ponds");
    if let Some(native) = &native {
        export_region_fixture(Path::new(native), &world)?;
        let w = World::open(&world)?;
        for (name, x) in [("ranger", 15.5), ("lookout", 17.5)] {
            environment::supplies(&w, name, [x, 4., 6.5], &[])?;
        }
    } else {
        winter_fields(&world, wet)?;
    }
    if wet && let Some(dest) = std::env::var_os("KOUSAKA_QA_WINTER_FIELDS") {
        export_region_fixture(&world, Path::new(&dest))?;
    }
    let g = Running::settings(&world, &[], None, 3, false).await?;
    let mut a = Peer::join(g.addr, "Ranger").await?;
    let mut b = Peer::join(g.addr, "Lookout").await?;
    for c in [&a, &b] {
        ensure!(water(c, 10, 8), "initial roofed pond");
        if native.is_some() {
            survey(c, wet)?;
        }
    }
    g.state.upgrade().unwrap().replay_winter(6200, 0x125c01d)?;
    for c in [&mut a, &mut b] {
        c.fence().await?;
        survey(c, wet)?;
    }
    let ice = (1..=8)
        .find(|&x| [&a, &b].iter().all(|c| c.at(x, 3, 8).id == 79))
        .context("observed shoreline ice")?;
    let snow = (1..=14).find(|&x| [&a, &b].iter().all(|c| c.at(x, 4, 5).id == 78));
    ensure!(snow.is_some() == wet);
    // Uncover a shoreline source and watch a hole in the greenhouse roof freeze.
    a.travel([10.5, 7., 7.5], true).await?;
    a.dig(10, 6, 8).await?;
    for c in [&mut a, &mut b] {
        c.expect_change([10, 6, 8], 0, 0).await?;
    }
    for n in 0..96 {
        g.state
            .upgrade()
            .unwrap()
            .replay_winter(1024, 0xf2057 + n)?;
        a.fence().await?;
        if a.at(10, 3, 8).id == 79 {
            break;
        }
    }
    b.fence().await?;
    for c in [&a, &b] {
        ensure!(c.at(10, 3, 8).id == 79 && water(c, 11, 8), "roof opening");
    }
    drop(b);
    let back = Peer::join(g.addr, "Visitor").await?;
    ensure!(back.at(ice, 3, 8).id == 79 && back.at(10, 3, 8).id == 79);
    drop((back, a));
    g.stop().await?;
    let g = Running::settings(&world, &[], None, 3, false).await?;
    for name in ["Ranger", "Lookout"] {
        let c = Peer::join(g.addr, name).await?;
        ensure!(c.at(ice, 3, 8).id == 79 && c.at(10, 3, 8).id == 79 && water(&c, 11, 8));
        if let Some(x) = snow {
            ensure!(c.at(x, 4, 5).id == 78 && c.at(x, 4, 5).meta == 0);
        }
    }
    g.stop().await?;
    if wet && let Some(dest) = std::env::var_os("KOUSAKA_QA_SETTLED_POND") {
        let dest = Path::new(&dest);
        export_region_fixture(&world, dest)?;
        World::open(dest)?.save_player(
            "houseprobe",
            &crate::play::Pose {
                pos: [7.5, 4., 2.5],
                look: [-12., 14.],
            },
            &crate::inventory::PlayerState::empty(),
        )?;
    }
    Ok(())
}

#[tokio::test]
async fn field_observers_watch_a_cold_pond_freeze_and_snow_cover_the_bank() -> Result<()> {
    timeout(Duration::from_secs(75), ponds(true)).await?
}

#[tokio::test]
async fn clear_skies_allow_shoreline_ice_and_leave_the_cold_bank_bare() -> Result<()> {
    timeout(Duration::from_secs(75), ponds(false)).await?
}
