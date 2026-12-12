//! Replay independently observed crafting outcomes from the original workbench.
use super::*;

#[tokio::test]
async fn builders_check_workbench_yields_and_show_each_other_the_finished_items() -> Result<()> {
    timeout(Duration::from_secs(55), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Surveyor").await?;
        a.travel([15.5, 4., 7.5], false).await?;
        b.travel([16.5, 4., 7.5], false).await?;
        redstone::place(&mut a, 58, [15, 3, 6], 1).await?;
        b.expect_change([15, 4, 6], 58, 0).await?;
        for row in include_str!("../../tests/bench.txt")
            .lines()
            .filter(|line| !line.starts_with('#') && !line.is_empty())
        {
            let (pattern, meta) = row.split_once('|').unwrap_or((row, "0"));
            let meta = meta.trim().parse::<i16>()?;
            let data = pattern
                .split_whitespace()
                .map(str::parse::<i16>)
                .collect::<Result<Vec<_>, _>>()?;
            let (id, count, damage) = (data[0], i8::try_from(data[1])?, data[2]);
            let cells: Vec<_> = data[3..]
                .iter()
                .copied()
                .enumerate()
                .filter(|&(_, item)| item != 0)
                .collect();
            for (i, &(_, item)) in cells.iter().enumerate() {
                a.set_stack(36 + i as i16, item, 1, meta).await?;
            }
            let (w, _) = a.open_container([15, 4, 6], 1, 9).await?;
            for (i, &(cell, item)) in cells.iter().enumerate() {
                let n = i as i16;
                assert!(
                    a.click(w, 37 + n, n * 2 + 1, Some((item, 1, meta)), false)
                        .await?
                        .0,
                    "{row}"
                );
                assert!(
                    a.click(w, 1 + cell as i16, n * 2 + 2, None, false).await?.0,
                    "{row}"
                );
            }
            assert!(
                a.click(w, 0, 20, Some((id, count, damage)), false).await?.0,
                "{row}"
            );
            assert!(a.click(w, 37, 21, None, false).await?.0);
            a.socket.write_all(&[101, w]).await?;
            a.hotbar = id;
            a.hotbar_damage = damage;
            b.equipped(a.entity, 0, (id, damage)).await?;
            // Pace repeated workbench sessions below the normal session packet limit.
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn masons_recover_both_sandstone_variants_after_a_restart() -> Result<()> {
    use super::environment::{held, supplies};
    use crate::{config::Mode, world::World};
    timeout(Duration::from_secs(25), async {
        let dir = tempfile::tempdir()?;
        {
            let world = World::open_mode(dir.path(), Some(Mode::Survival))?;
            supplies(&world, "mason", [15.5, 4., 8.5], &[(24, 1, 1), (24, 1, 2)])?;
            supplies(&world, "helper", [16.5, 4., 8.5], &[(278, 1, 0)])?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Mason").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        for (x, meta) in [(15, 1), (16, 2)] {
            held(&mut a, meta - 1, 24, meta.into()).await?;
            a.use_face(x, 3, 6, 1).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([x, 4, 6], 24, meta).await?;
            }
        }
        game.stop().await?;
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Mason").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        for (x, meta) in [(15, 1), (16, 2)] {
            for peer in [&a, &b] {
                let cell = peer.at(x, 4, 6);
                assert_eq!((cell.id, cell.meta), (24, meta));
            }
            b.dig(x, 4, 6).await?;
            tokio::time::sleep(Duration::from_millis(350)).await;
            b.dig_status(x, 4, 6, 2).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([x, 4, 6], 0, 0).await?;
            }
            let item = (24, 1, meta.into());
            assert_eq!(a.spawned_item(item).await?, b.spawned_item(item).await?);
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn diamond_pick_mines_masonry_and_both_iron_panels() -> Result<()> {
    masonry(278, [2, 8, 18, 19, 19]).await
}

#[tokio::test]
async fn wooden_pick_mines_masonry_and_both_iron_panels() -> Result<()> {
    masonry(270, [6, 30, 18, 75, 75]).await
}

#[tokio::test]
async fn bare_hands_recover_only_the_sponge_and_the_detached_lower_door() -> Result<()> {
    masonry(0, [40, 200, 18, 500, 500]).await
}

async fn masonry(tool: i16, ticks: [u32; 5]) -> Result<()> {
    use super::environment::{held, p, supplies};
    use crate::{
        config::Mode,
        inventory::Item,
        world::{World, break_ticks},
    };
    timeout(Duration::from_secs(100), async {
        let dir = tempfile::tempdir()?;
        let kit = [(tool, 1, 0)];
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[
                (p(13, 4, 6), 87, 0),
                (p(14, 4, 6), 45, 0),
                (p(15, 4, 6), 19, 0),
                (p(16, 4, 6), 71, 0),
                (p(16, 5, 6), 71, 8),
                (p(17, 4, 6), 71, 0),
                (p(17, 5, 6), 71, 9),
            ])?;
            supplies(
                &w,
                "mason",
                [15.5, 4., 9.5],
                if tool == 0 { &[] } else { &kit },
            )?;
            supplies(&w, "helper", [16.5, 4., 9.5], &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Mason").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        let pick = (tool != 0).then(|| Item::new(tool, 1, 0));
        if tool != 0 {
            held(&mut a, 0, tool, 0).await?;
        }
        for (i, block) in [87, 45, 19, 71, 71].into_iter().enumerate() {
            let x = 13 + i as i32;
            let y = if i == 4 { 5 } else { 4 };
            assert_eq!(break_ticks(block, pick.as_ref()), Some(ticks[i]));
            let started = tokio::time::Instant::now();
            enchanted_tools::mine(&mut a, [x, y, 6]).await?;
            tokio::try_join!(
                a.expect_change([x, y, 6], 0, 0),
                b.expect_change([x, y, 6], 0, 0)
            )?;
            assert!(
                started.elapsed() + Duration::from_millis(120)
                    >= Duration::from_millis(u64::from(ticks[i]) * 50)
            );
            if block == 71 {
                for peer in [&mut a, &mut b] {
                    peer.expect_change([x, 9 - y, 6], 0, 0).await?;
                }
            }
            let id = if block == 71 { 330 } else { block as i16 };
            if tool != 0 || matches!(i, 2 | 4) {
                let item = (id, 1, 0);
                let drop = a.spawned_item(item).await?;
                assert_eq!(drop, b.spawned_item(item).await?);
                assert_eq!(drop.1[1].div_euclid(32), 4);
            } else {
                tokio::time::sleep(Duration::from_millis(200)).await;
                for peer in [&mut a, &mut b] {
                    peer.fence().await?;
                    assert!(!peer.saw_drop(id));
                }
            }
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let b = Peer::join(game.addr, "Helper").await?;
        for x in 13..=17 {
            assert_eq!(b.at(x, 4, 6).id, 0);
            assert_eq!(b.at(x, 5, 6).id, 0);
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn infested_stone_releases_one_shared_silverfish_in_both_modes() -> Result<()> {
    use super::environment::{held, p, supplies};
    use crate::{
        config::Mode,
        inventory::Item,
        world::{World, break_ticks},
    };
    timeout(Duration::from_secs(55), async {
        for (mode, tool, difficulty) in [
            (Mode::Creative, 0, 1),
            (Mode::Survival, 0, 1),
            (Mode::Survival, 278, 1),
            (Mode::Survival, 0, 0),
        ] {
            let dir = tempfile::tempdir()?;
            let mut cfg: Config = toml::from_str(include_str!("../../server.example.toml"))?;
            cfg.world = dir.path().to_owned();
            cfg.spawn_monsters = false;
            cfg.spawn_animals = false;
            cfg.difficulty = difficulty;
            cfg.spawn_protection = 0;
            cfg.view_distance = 2;
            cfg.game_mode = Some(mode);
            {
                let mut w = World::open_mode(dir.path(), Some(mode))?;
                if matches!(mode, Mode::Survival) {
                    w.fixture_blocks(&[(p(15, 4, 6), 97, if tool == 0 { 1 } else { 2 })])?;
                }
                let kit = [(tool, 1, 0)];
                supplies(
                    &w,
                    "miner",
                    [15.5, 4., 10.5],
                    if tool == 0 { &[] } else { &kit },
                )?;
                supplies(&w, "witness", [16.5, 4., 10.5], &[])?;
            }
            let game = Running::listen(cfg).await?;
            let mut a = Peer::join(game.addr, "Miner").await?;
            let mut b = Peer::join(game.addr, "Witness").await?;
            if matches!(mode, Mode::Creative) {
                a.select(97, 2).await?;
                a.use_face(15, 3, 6, 1).await?;
                for peer in [&mut a, &mut b] {
                    peer.expect_change([15, 4, 6], 97, 0).await?;
                }
                a.dig(15, 4, 6).await?;
            } else {
                if tool != 0 {
                    held(&mut a, 0, tool, 0).await?;
                }
                let pick = (tool != 0).then(|| Item::new(tool, 1, 0));
                assert_eq!(break_ticks(97, pick.as_ref()), Some(23));
                enchanted_tools::mine(&mut a, [15, 4, 6]).await?;
            }
            for peer in [&mut a, &mut b] {
                peer.expect_change([15, 4, 6], 0, 0).await?;
            }
            let (one, two) = tokio::try_join!(a.mob(), b.mob())?;
            assert_eq!(one.id, two.id);
            for m in [&one, &two] {
                assert_eq!((m.kind, m.pos), (60, [496, 128, 208]));
            }
            for peer in [&mut a, &mut b] {
                if difficulty == 0 {
                    peer.wait_destroyed(one.id).await?;
                }
                for id in [1, 4, 97, 98] {
                    assert!(!peer.saw_drop(id));
                }
            }
            game.stop().await?;
            if difficulty != 0 {
                let game = Running::start(dir.path()).await?;
                let mut c = Peer::join(game.addr, "Witness").await?;
                assert_eq!(c.mob().await?.kind, 60);
                game.stop().await?;
            }
        }
        Ok(())
    })
    .await?
}
