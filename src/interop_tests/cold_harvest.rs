//! Survival friends shovel a snowbank, craft their harvest and try Silk Touch on the ice.
use super::{
    enchanted_tools::{equip, mine, tool},
    environment::p,
    *,
};
use crate::{config::Mode, world::World};

#[tokio::test]
async fn shovel_a_snow_block_craft_another_and_recover_it_with_silk_touch() -> Result<()> {
    timeout(Duration::from_secs(30), async {
        let tmp = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(tmp.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[
                (p(12, 4, 8), 80, 0),
                (p(12, 4, 9), 78, 0),
                (p(12, 4, 10), 78, 0),
            ])?;
            equip(
                &w,
                "digger",
                [8.5, 4., 8.5],
                vec![tool(277, &[])?, tool(277, &[(33, 1)])?],
            )?;
            environment::supplies(&w, "packer", [17.5, 4., 9.5], &[])?;
        }
        let g = Running::configured(tmp.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(g.addr, "Digger").await?;
        let mut b = Peer::join(g.addr, "Packer").await?;
        // The bare hand removes one thin layer without a snowball.
        a.socket.write_all(&[16, 0, 2]).await?;
        mine(&mut a, [12, 4, 10]).await?;
        for c in [&mut a, &mut b] {
            c.expect_change([12, 4, 10], 0, 0).await?;
            ensure!(c.observed_drops(332).await?.is_empty());
        }
        a.socket.write_all(&[16, 0, 0]).await?;
        mine(&mut a, [12, 4, 8]).await?;
        for c in [&mut a, &mut b] {
            c.expect_change([12, 4, 8], 0, 0).await?;
        }
        let mut drops = Vec::new();
        for _ in 0..4 {
            let (id, _) = a.spawned_item((332, 1, 0)).await?;
            ensure!(b.spawned_item((332, 1, 0)).await?.0 == id);
            drops.push(id);
        }
        b.travel([12.5, 4., 8.5], false).await?;
        let collector = b.entity;
        for id in drops {
            for c in [&mut a, &mut b] {
                c.collected(id, collector).await?;
            }
        }
        ensure!(b.click(0, 36, 1, Some((332, 4, 0)), false).await?.0);
        for i in 1..=4 {
            ensure!(b.click(0, i, i + 1, None, true).await?.0);
        }
        ensure!(b.click(0, 0, 6, Some((80, 1, 0)), false).await?.0);
        ensure!(b.click(0, 36, 7, None, false).await?.0);
        b.travel([13.5, 4., 8.5], false).await?;
        b.hotbar = 80;
        b.use_face(12, 3, 8, 1).await?;
        for c in [&mut a, &mut b] {
            c.expect_change([12, 4, 8], 80, 0).await?;
        }
        a.socket.write_all(&[16, 0, 1]).await?;
        mine(&mut a, [12, 4, 8]).await?;
        let (id, _) = a.spawned_item((80, 1, 0)).await?;
        ensure!(b.spawned_item((80, 1, 0)).await?.0 == id);
        mine(&mut a, [12, 4, 9]).await?;
        let (ball, _) = a.spawned_item((332, 1, 0)).await?;
        ensure!(b.spawned_item((332, 1, 0)).await?.0 == ball);
        b.travel([12.5, 4., 9.], false).await?;
        for eid in [id, ball] {
            for c in [&mut a, &mut b] {
                c.collected(eid, collector).await?;
            }
        }
        g.stop().await?;
        let g = Running::configured(tmp.path(), &[], Some(Mode::Survival)).await?;
        let b = Peer::join(g.addr, "Packer").await?;
        for expected in [(80, 1, 0), (332, 1, 0)] {
            ensure!(b.initial_inventory.contains(&Some(expected)));
        }
        g.stop().await
    })
    .await?
}

#[tokio::test]
async fn ice_breaks_to_water_over_ground_and_to_air_above_a_gap_even_with_silk_touch() -> Result<()>
{
    timeout(Duration::from_secs(23), async {
        let tmp = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(tmp.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[(p(11, 4, 8), 79, 0), (p(11, 6, 9), 79, 0)])?;
            equip(&w, "miner", [8.5, 4., 8.5], vec![tool(278, &[(33, 1)])?])?;
        }
        let g = Running::start(tmp.path()).await?;
        let mut a = Peer::join(g.addr, "Miner").await?;
        let mut b = Peer::join(g.addr, "Watcher").await?;
        mine(&mut a, [11, 6, 9]).await?;
        for c in [&mut a, &mut b] {
            c.expect_change([11, 6, 9], 0, 0).await?;
        }
        mine(&mut a, [11, 4, 8]).await?;
        for c in [&mut a, &mut b] {
            c.change_at([11, 4, 8], 8).await?;
            ensure!(c.observed_drops(79).await?.is_empty());
        }
        g.stop().await?;
        let g = Running::start(tmp.path()).await?;
        let c = Peer::join(g.addr, "Watcher").await?;
        ensure!(
            c.at(11, 6, 9).id == 0
                && matches!(c.at(11, 4, 8).id, 8 | 9)
                && c.at(11, 4, 8).meta == 0
        );
        g.stop().await
    })
    .await?
}
