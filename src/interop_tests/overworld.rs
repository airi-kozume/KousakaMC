//! Protocol-29 players exploring the public Overworld seed in disposable native saves.
use super::*;
use crate::{
    config::{Generator, Mode},
    inventory::{Item, PlayerState},
    play::Pose,
    world::{BlockPos, World},
};

mod access;
mod habitat;
mod irrigation;
mod settlement;
const SEED: i64 = 12613;
async fn start(dir: &Path) -> Result<Running> {
    let mut cfg: Config = toml::from_str(include_str!("../../server.overworld.toml"))?;
    cfg.world = dir.to_owned();
    cfg.view_distance = 2;
    cfg.spawn_animals = false;
    cfg.spawn_monsters = false;
    Running::listen(cfg).await
}
async fn join(game: &Running, name: &str) -> Result<Peer> {
    Peer::join_world(game.addr, name, "default").await
}
fn surface(peer: &Peer, x: i32, z: i32) -> i32 {
    (1..=180)
        .rev()
        .find(|&y| {
            matches!(
                peer.at(x, y, z).id,
                1..=5 | 12 | 13 | 17 | 18 | 24 | 53 | 60 | 79
            )
        })
        .expect("surface") as i32
}
async fn hike(peer: &mut Peer, dest: (i32, i32)) -> Result<()> {
    let (mut x, mut z) = (peer.pos[0].floor() as i32, peer.pos[2].floor() as i32);
    while (x, z) != dest {
        let old = (x.div_euclid(16), z.div_euclid(16));
        if z != dest.1 {
            z += (dest.1 - z).signum();
        } else {
            x += (dest.0 - x).signum();
        }
        let y = surface(peer, x, z) + 1;
        peer.step([x as f64 + 0.5, y as f64, z as f64 + 0.5], true)
            .await?;
        if old != (x.div_euclid(16), z.div_euclid(16)) {
            peer.fence().await?;
        }
    }
    peer.fence().await
}
#[tokio::test]
async fn hike_to_village_open_door_return_and_restart() -> Result<()> {
    timeout(Duration::from_secs(100), async {
        let dir = tempfile::tempdir()?;
        let game = start(dir.path()).await?;
        let mut a = join(&game, "Walker").await?;
        let mut b = join(&game, "Surveyor").await?;
        let (x, z) = (a.pos[0].floor() as i32, a.pos[2].floor() as i32);
        let h = surface(&a, x, z);
        assert_eq!(a.mode, 0);
        assert_eq!(a.at(x, h as u8 + 1, z).sky, 15);
        assert_eq!(a.at(x, 0, z).id, 7);
        assert_eq!(a.at(x, 2, z).sky, 0);
        assert_eq!(surface(&b, x, z), h);
        let door = [66, 72, 34];
        let stop = (66, 36);
        for p in [&mut a, &mut b] {
            hike(p, stop).await?;
            assert!(!p.loaded((-2, 0)));
            assert_eq!(p.at(66, 72, 34).id, 64);
            assert_eq!(p.at(66, 73, 34).meta, 8);
            assert_eq!(p.at(76, 71, 38).id, 13);
            assert_eq!(p.at(72, 61, 42).id, 4);
            for y in 62..=72 {
                assert_eq!(p.at(72, y, 42).id, 9);
                assert_eq!(p.at(73, y, 42).id, 4);
            }
            for x in [58, 64] {
                assert_eq!(p.at(x, 72, 45).id, 9);
            }
            for x in [55, 61, 67] {
                assert_eq!(p.at(x, 72, 45).id, 17);
            }
            assert_eq!(p.at(67, 72, 43).id, 17);
            assert_eq!(p.at(73, 73, 41).id, 4);
            assert_eq!(p.at(72, 73, 42).id, 0);
            assert!(h - surface(p, stop.0, stop.1) > 20);
        }
        let opened = b.at(66, 72, 34).meta ^ 4;
        a.use_face(66, 72, 34, 1).await?;
        for p in [&mut a, &mut b] {
            p.expect_change(door, 64, opened).await?;
        }
        hike(&mut a, (x, z)).await?;
        assert!(!a.loaded((4, 2)));
        let mut late = join(&game, "Visitor").await?;
        hike(&mut late, stop).await?;
        assert_eq!(late.at(66, 72, 34).meta, opened);
        game.stop().await?;
        let file = dir.path().join("region/r.0.0.mca");
        let mut region = fastanvil::Region::from_stream(std::fs::File::open(file)?)?;
        assert!(
            region.read_chunk(5, 2)?.is_some(),
            "unedited explored chunk saved"
        );
        // Release the QA reader before the restarted server replaces this region on Windows.
        drop(region);
        // Reopen with the ordinary flat defaults and a different creation seed.
        // The on-disk generator and player locations must win.
        let mut cfg: Config = toml::from_str(include_str!("../../server.example.toml"))?;
        cfg.spawn_protection = 0;
        cfg.world = dir.path().to_owned();
        cfg.view_distance = 2;
        cfg.world_seed = Some(-1);
        cfg.spawn_monsters = false;
        cfg.spawn_animals = false;
        let game = Running::listen(cfg).await?;
        let mut a = join(&game, "Walker").await?;
        let b = join(&game, "Surveyor").await?;
        assert_eq!(surface(&a, x, z), h);
        assert_eq!(b.at(66, 72, 34).meta, opened);
        hike(&mut a, stop).await?;
        assert_eq!(a.at(66, 72, 34).meta, opened);
        assert_eq!(a.at(66, 73, 34).meta, 8);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn mine_existing_ore_in_an_abandoned_shaft() -> Result<()> {
    timeout(Duration::from_secs(65), async {
        let dir = tempfile::tempdir()?;
        let (x, z) = (147, 71);
        let y;
        {
            let mut world = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            world.load((x / 16, z / 16))?;
            // Stage players in a naturally generated corridor without changing any blocks.
            y = (14u8..40)
                .find(|&y| {
                    (-2..=2).any(|dx| {
                        (-2..=2).any(|dz| {
                            world
                                .block(BlockPos {
                                    x: x + dx,
                                    y,
                                    z: z + dz,
                                })
                                .0
                                == 66
                        })
                    })
                })
                .expect("rails at mine crossing");
            for (name, offset) in [("miner", 0), ("witness", 1)] {
                let mut inv = PlayerState::empty();
                if name == "miner" {
                    inv.slots[36] = Some(Item::new(257, 1, 0));
                }
                world.save_player(
                    name,
                    &Pose {
                        pos: [(x + offset) as f64 + 0.5, y as f64, z as f64 + 0.5],
                        look: [0.; 2],
                    },
                    &inv,
                )?;
            }
        }
        let game = start(dir.path()).await?;
        let mut a = join(&game, "Miner").await?;
        let mut b = join(&game, "Witness").await?;
        assert_eq!(a.hotbar, 257);
        let mut ores = Vec::new();
        let mut rails = 0;
        for dz in -24i32..=24 {
            for dx in -24i32..=24 {
                let (xx, zz) = (x + dx, z + dz);
                let foot = a.at(xx, y, zz);
                if foot.id == 66 {
                    rails += 1;
                }
                if foot.id != 66 {
                    continue;
                }
                for (sx, dy, sz) in [(2, 1, 0), (-2, 1, 0), (0, 1, 2), (0, 1, -2), (0, -1, 0)] {
                    let (px, py, pz) = (xx + sx, (y as i32 + dy) as u8, zz + sz);
                    let id = a.at(px, py, pz).id;
                    if matches!(id, 15 | 16 | 14 | 56) {
                        ores.push((dx.abs() + dz.abs(), xx, zz, px, py, pz, id));
                    }
                }
            }
        }
        assert!(
            rails > 10,
            "seed {SEED} expected rail corridor at {x},{y},{z}"
        );
        ores.sort_unstable();
        let &(_, xx, zz, px, py, pz, id) = ores.first().expect("reachable ore vein along rails");
        eprintln!(
            "seed {SEED}, shaft floor {y}, ore {id} at {px},{py},{pz}, standing on rail {xx},{zz}"
        );
        for p in [&mut b, &mut a] {
            let (mut tx, mut tz) = (x, z);
            while (tx, tz) != (xx, zz) {
                if tx != xx {
                    tx += (xx - tx).signum();
                } else {
                    tz += (zz - tz).signum();
                }
                assert!(
                    matches!(p.at(tx, y, tz).id, 0 | 66 | 50),
                    "obstructed mine walk at {tx},{y},{tz}"
                );
                assert_eq!(p.at(tx, y + 1, tz).id, 0);
                p.step([tx as f64 + 0.5, y as f64, tz as f64 + 0.5], true)
                    .await?;
            }
            p.fence().await?;
            assert_eq!(p.at(px, py, pz).id, id);
            assert_eq!(p.at(xx, y, zz).sky, 0);
        }
        b.step([xx as f64 + 0.5, y as f64, zz as f64 + 3.5], true)
            .await?;
        b.fence().await?;
        a.dig(px, py, pz).await?;
        tokio::time::sleep(Duration::from_millis(900)).await;
        a.dig_status(px, py, pz, 2).await?;
        let stack = (
            match id {
                16 => 263,
                56 => 264,
                i => i as i16,
            },
            1,
            0,
        );
        for p in [&mut a, &mut b] {
            p.expect_change([px, i32::from(py), pz], 0, 0).await?;
        }
        let drop = a.spawned_item(stack).await?.0;
        assert_eq!(b.spawned_item(stack).await?.0, drop);
        a.step([px as f64 + 0.5, py as f64 + 0.5, pz as f64 + 0.5], true)
            .await?;
        let miner = a.entity;
        for p in [&mut a, &mut b] {
            p.collected(drop, miner).await?;
        }
        game.stop().await?;
        let game = start(dir.path()).await?;
        let mut a = join(&game, "Miner").await?;
        let b = join(&game, "Witness").await?;
        assert_eq!(a.hotbar_damage, 1);
        assert_eq!(a.click(0, 37, 1, Some(stack), false).await?.2, Some(stack));
        assert_eq!((a.at(px, py, pz).id, b.at(px, py, pz).id), (0, 0));
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn shaft_loot_is_shared_and_stays_taken_after_restart() -> Result<()> {
    timeout(Duration::from_secs(35), async {
        let dir = tempfile::tempdir()?;
        let chest = [146, 33, 78];
        {
            let world = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            for (name, z) in [("scout", 78.), ("porter", 79.)] {
                world.save_player(
                    name,
                    &Pose {
                        pos: [147.5, 33., z + 0.5],
                        look: [0.; 2],
                    },
                    &PlayerState::empty(),
                )?;
            }
        }
        let game = start(dir.path()).await?;
        let mut a = join(&game, "Scout").await?;
        let mut b = join(&game, "Porter").await?;
        let (wa, items) = a.open_container(chest, 0, 27).await?;
        let (wb, seen) = b.open_container(chest, 0, 27).await?;
        assert_eq!(items[..27], seen[..27]);
        assert!((3..=5).contains(&items[..27].iter().flatten().count()));
        let slot = items[..27].iter().position(Option::is_some).unwrap();
        let stack = items[slot];
        assert_eq!(a.click(wa, slot as i16, 1, stack, false).await?.2, stack);
        assert!(a.click(wa, 54, 2, None, false).await?.0);
        loop {
            b.packet(0x68).await?;
            if b.contents(wb).await?[slot].is_none() {
                break;
            }
        }
        a.socket.write_all(&[0x65, wa]).await?;
        b.socket.write_all(&[0x65, wb]).await?;
        game.stop().await?;
        let game = start(dir.path()).await?;
        let mut a = join(&game, "Scout").await?;
        let mut b = join(&game, "Porter").await?;
        assert_eq!(a.hotbar, stack.unwrap().0);
        let (_, remaining) = b.open_container(chest, 0, 27).await?;
        for i in 0..27 {
            assert_eq!(remaining[i], if i == slot { None } else { items[i] });
        }
        assert_eq!(a.click(0, 36, 1, stack, false).await?.2, stack);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn survival_miners_harvest_all_six_naturally_exposed_ores() -> Result<()> {
    timeout(Duration::from_secs(90), async {
        use std::collections::BTreeMap;
        let dir = tempfile::tempdir()?;
        let mut sites = BTreeMap::new();
        {
            let mut world = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            // Find a vein accessible on foot from a cave. Only initial player
            // positions and their iron picks are staged; the terrain stays intact.
            'survey: for radius in 0i32..=10 {
                for cz in -radius..=radius {
                    for cx in -radius..=radius {
                        if cx.abs().max(cz.abs()) != radius {
                            continue;
                        }
                        world.load((cx, cz))?;
                        for z in cz * 16 + 1..cz * 16 + 15 {
                            for x in cx * 16 + 1..cx * 16 + 15 {
                                let block = |x, y, z| world.block(BlockPos { x, y, z }).0;
                                for y in 4..70u8 {
                                    let ore = block(x, y, z);
                                    if !matches!(ore, 14 | 15 | 16 | 21 | 56 | 73)
                                        || sites.contains_key(&ore)
                                    {
                                        continue;
                                    }
                                    let mut feet = None;
                                    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                                        let (sx, sz) = (x + dx, z + dz);
                                        for sy in [y, y - 1] {
                                            if block(sx, sy, sz) == 0
                                                && block(sx, sy + 1, sz) == 0
                                                && matches!(
                                                    block(sx, sy - 1, sz),
                                                    1 | 3 | 13..=16 | 21 | 56 | 73
                                                )
                                            {
                                                feet = Some([
                                                    sx as f64 + 0.5,
                                                    sy as f64,
                                                    sz as f64 + 0.5,
                                                ]);
                                            }
                                        }
                                    }
                                    if let Some(feet) = feet {
                                        sites.insert(ore, (BlockPos { x, y, z }, feet));
                                    }
                                    if sites.len() == 6 {
                                        break 'survey;
                                    }
                                }
                            }
                        }
                    }
                }
            }
            assert_eq!(sites.len(), 6, "accessible ore IDs: {:?}", sites.keys());
            for (&ore, &(_, pos)) in &sites {
                let mut inv = PlayerState::empty();
                inv.slots[36] = Some(Item::new(257, 1, 0));
                world.save_player(&format!("miner{ore}"), &Pose { pos, look: [0.; 2] }, &inv)?;
            }
        }
        let game = start(dir.path()).await?;
        for (ore, (p, _)) in sites {
            let mut peer = join(&game, &format!("Miner{ore}")).await?;
            assert_eq!(peer.at(p.x, p.y, p.z).id, ore);
            peer.dig(p.x, p.y, p.z).await?;
            tokio::time::sleep(Duration::from_millis(900)).await;
            peer.dig_status(p.x, p.y, p.z, 2).await?;
            peer.expect_change([p.x, p.y.into(), p.z], 0, 0).await?;
            let (expected, range, meta) = match ore {
                16 => (263, 1..=1, 0),
                56 => (264, 1..=1, 0),
                21 => (351, 4..=8, 4),
                73 => (331, 4..=5, 0),
                n => (n as i16, 1..=1, 0),
            };
            let (entity, stack) = peer.drop_of_kind(expected).await?;
            assert_eq!(stack, (expected, 1, meta));
            let other = peer.observed_drops(expected).await?;
            assert!(other.iter().all(|(_, n, _)| *n == 1));
            let count = 1 + other.len() as i8;
            assert!(range.contains(&count), "ore {ore} dropped {count} units");
            peer.step([p.x as f64 + 0.5, p.y as f64, p.z as f64 + 0.5], true)
                .await?;
            peer.collected(entity, peer.entity).await?;
            eprintln!("seed {SEED}, ore {ore} at {p:?} yielded {count} of {stack:?}");
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn loot_a_generated_dungeon_and_dismantle_its_active_spawner() -> Result<()> {
    timeout(Duration::from_secs(65), async {
        let dir = tempfile::tempdir()?;
        let cage = [-11, 29, -281];
        let chest = [-10, 29, -279];
        {
            let mut world = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            for (name, z) in [("delver", -280.5), ("witness", -279.5)] {
                let mut inventory = PlayerState::empty();
                inventory.slots[36] = Some(Item::new(257, 1, 0));
                world.save_player(
                    name,
                    &Pose {
                        pos: [8.5, 29., z],
                        look: [0.; 2],
                    },
                    &inventory,
                )?;
            }
            // Save the normally generated, lit room before the players alter it.
            if let Some(dest) = std::env::var_os("KOUSAKA_QA_DUNGEON_FIXTURE") {
                world.view(1, (-1, -18), 2, &Default::default())?;
                export_region_fixture(dir.path(), Path::new(&dest))?;
            }
            // Both players enter together after subscribing beyond the cage's activation radius.
            let mut gallery = Vec::new();
            for x in -7..=9 {
                for z in -281..=-280 {
                    gallery.push((BlockPos { x, y: 28, z }, 1, 0));
                    for y in 29..=30 {
                        gallery.push((BlockPos { x, y, z }, 0, 0));
                    }
                }
            }
            world.fixture_blocks(&gallery)?;
        }
        let mut cfg: Config = toml::from_str(include_str!("../../server.overworld.toml"))?;
        cfg.world = dir.path().into();
        cfg.view_distance = 2;
        cfg.spawn_animals = false;
        let game = Running::listen(cfg).await?;
        let mut a = join(&game, "Delver").await?;
        let mut b = join(&game, "Witness").await?;
        for p in [&a, &b] {
            assert_eq!(p.at(cage[0], 29, cage[2]).id, 52);
            assert_eq!(p.cages.get(&cage), Some(&54));
            assert_eq!(p.at(chest[0], 29, chest[2]).id, 54);
        }
        for x in (-9..=8).rev() {
            for (peer, z) in [(&mut a, -280.5), (&mut b, -279.5)] {
                peer.step([f64::from(x) + 0.5, 29., z], true).await?;
            }
        }
        a.fence().await?;
        b.fence().await?;
        let (wa, items) = a.open_container(chest, 0, 27).await?;
        let (wb, seen) = b.open_container(chest, 0, 27).await?;
        assert_eq!(&items[..27], &seen[..27]);
        let slot = items[..27].iter().position(Option::is_some).unwrap();
        let loot = items[slot].unwrap();
        assert!(a.click(wa, slot as i16, 1, Some(loot), false).await?.0);
        assert!(a.click(wa, 55, 2, None, false).await?.0);
        loop {
            b.packet(0x68).await?;
            if b.contents(wb).await?[slot].is_none() {
                break;
            }
        }
        a.socket.write_all(&[0x65, wa]).await?;
        b.socket.write_all(&[0x65, wb]).await?;
        let mut observed = vec![];
        for peer in [&mut a, &mut b] {
            let mut ids = std::collections::BTreeSet::new();
            loop {
                let m = peer.mob().await?;
                if m.kind == 54
                    && (m.pos[0] / 32 - cage[0]).abs() < 6
                    && (m.pos[2] / 32 - cage[2]).abs() < 6
                {
                    ids.insert(m.id);
                    if observed.is_empty() || observed.contains(&m.id) {
                        break;
                    }
                }
            }
            observed.extend(ids);
            peer.world_effect(2004, 0, Some(cage)).await?;
        }
        a.dig(cage[0], 29, cage[2]).await?;
        tokio::time::sleep(Duration::from_millis(1400)).await;
        a.dig_status(cage[0], 29, cage[2], 2).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change(cage, 0, 0).await?;
        }
        game.stop().await?;
        let game = start(dir.path()).await?;
        let mut a = join(&game, "Delver").await?;
        let mut b = join(&game, "Witness").await?;
        assert!(a.click(0, 37, 1, Some(loot), false).await?.0);
        assert_eq!(b.at(cage[0], 29, cage[2]).id, 0);
        assert!(!b.cages.contains_key(&cage));
        let (_, items) = b.open_container(chest, 0, 27).await?;
        assert!(items[slot].is_none());
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn traverse_a_ravine_light_its_floor_and_return_after_restart() -> Result<()> {
    use std::collections::{BTreeMap, VecDeque};
    timeout(Duration::from_secs(65), async {
        let dir = tempfile::tempdir()?;
        let mut start_pos = None;
        {
            let mut w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            for z in 302..339 {
                let x = -205;
                w.load((x >> 4, z >> 4))?;
                let block = |y| w.block(BlockPos { x, y, z }).0;
                if block(30) != 0 {
                    continue;
                }
                let lo = (5..30).rev().find(|&y| block(y) != 0).unwrap_or(0);
                let hi = (31..100).find(|&y| block(y) != 0).unwrap_or(100);
                if hi - lo > 24 && matches!(block(lo), 1 | 3 | 13..=16 | 21 | 56 | 73) {
                    start_pos = Some((x, lo + 1, z));
                    break;
                }
            }
            let (x, y, z) = start_pos.expect("ravine floor in survey");
            let pos = [x as f64 + 0.5, y as f64, z as f64 + 0.5];
            eprintln!("Initial ravine spot {x} {y} {z}");
            for name in ["guide", "climber"] {
                let mut inv = PlayerState::empty();
                inv.slots[36] = Some(Item::new(50, 1, 0));
                w.save_player(name, &Pose { pos, look: [0.; 2] }, &inv)?;
            }
            if let Some(dest) = std::env::var_os("KOUSAKA_QA_RAVINE_FIXTURE") {
                w.view(1, (x >> 4, z >> 4), 3, &Default::default())?;
                export_region_fixture(dir.path(), Path::new(&dest))?;
            }
        }
        let game = start(dir.path()).await?;
        let mut a = join(&game, "Guide").await?;
        let mut b = join(&game, "Climber").await?;
        let start_pos = start_pos.unwrap();
        let (sx, _, sz) = start_pos;
        let mut visited = BTreeMap::from([(start_pos, start_pos)]);
        let mut queue = VecDeque::from([start_pos]);
        let mut end = None;
        while let Some((x, y, z)) = queue.pop_front() {
            if x >= -181 {
                end = Some((x, y, z));
                break;
            }
            for (xx, zz) in [(x + 1, z), (x, z + 1), (x, z - 1), (x - 1, z)] {
                if !(sx - 3..=sx + 25).contains(&xx) || (zz - sz).abs() > 16 {
                    continue;
                }
                let floor = (y.saturating_sub(2)..=y)
                    .rev()
                    .find(|&h| matches!(a.at(xx, h, zz).id, 1 | 3 | 13..=16 | 21 | 56 | 73));
                if let Some(f) = floor {
                    let next = (xx, f + 1, zz);
                    if (f + 1..=f + 15).all(|h| a.at(xx, h, zz).id == 0)
                        && !visited.contains_key(&next)
                    {
                        visited.insert(next, (x, y, z));
                        queue.push_back(next);
                    }
                }
            }
        }
        let end = end.expect("continuous ravine floor across seam");
        let mut route = vec![end];
        while *route.last().unwrap() != start_pos {
            route.push(visited[route.last().unwrap()]);
        }
        for &(x, y, z) in route.iter().rev() {
            let pos = [x as f64 + 0.5, y as f64, z as f64 + 0.5];
            for p in [&mut a, &mut b] {
                assert_eq!(p.at(x, y + 14, z).id, 0);
                p.step(pos, true).await?;
            }
        }
        let (x, y, z) = end;
        a.fence().await?;
        b.fence().await?;
        a.use_face(x, y - 1, z, 1).await?;
        for p in [&mut a, &mut b] {
            p.expect_change([x, i32::from(y), z], 50, 5).await?;
        }
        eprintln!(
            "Walked {} positions to ravine marker {x} {y} {z}",
            route.len()
        );
        game.stop().await?;
        let game = start(dir.path()).await?;
        let mut b = join(&game, "Climber").await?;
        assert_eq!(b.at(x, y, z).id, 50);
        assert!(b.at(x, y + 1, z).light >= 13);
        for &(x, y, z) in &route {
            b.step([x as f64 + 0.5, y as f64, z as f64 + 0.5], true)
                .await?;
        }
        b.fence().await?;
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn stronghold_library_to_twelve_eyes_and_a_persisted_end_portal() -> Result<()> {
    timeout(Duration::from_secs(85), async {
        let dir = tempfile::tempdir()?;
        // The first independently seeded site is close to both an X and a Z chunk edge.
        let (x, y, z) = (447_i32, 27_u8, -449_i32);
        {
            let mut w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            for (name, dx) in [("seeker", -1.5), ("scribe", 1.5)] {
                let mut inv = PlayerState::empty();
                inv.slots[36] = Some(Item::new(381, 12, 0));
                if name == "seeker" {
                    inv.slots[36] = Some(Item::new(381, 11, 0));
                    inv.slots[38] = Some(Item::new(369, 1, 0));
                    inv.slots[39] = Some(Item::new(368, 1, 0));
                }
                w.save_player(
                    name,
                    &Pose {
                        pos: [f64::from(x) + dx, f64::from(y), f64::from(z) + 28.5],
                        look: [0.; 2],
                    },
                    &inv,
                )?;
            }
            if let Some(dest) = std::env::var_os("KOUSAKA_QA_STRONGHOLD_FIXTURE") {
                w.view(
                    1,
                    (x.div_euclid(16), z.div_euclid(16)),
                    2,
                    &Default::default(),
                )?;
                export_region_fixture(dir.path(), Path::new(&dest))?;
            }
        }
        let game = start(dir.path()).await?;
        let mut a = join(&game, "Seeker").await?;
        let mut b = join(&game, "Scribe").await?;
        // Craft blaze powder and combine it with a pearl in the player's own grid.
        for (seq, (slot, predicted, right)) in [
            (38, Some((369, 1, 0)), false),
            (1, None, false),
            (0, Some((377, 2, 0)), false),
            (4, None, true),
            (40, None, false),
            (39, Some((368, 1, 0)), false),
            (1, None, false),
            (0, Some((381, 1, 0)), false),
            (36, Some((381, 11, 0)), false),
        ]
        .into_iter()
        .enumerate()
        {
            assert!(
                a.click(0, slot, (seq + 1) as i16, predicted, right)
                    .await?
                    .0
            );
        }
        let chest = [x, y.into(), z + 31];
        let (wa, shelf) = a.open_container(chest, 0, 27).await?;
        let (wb, seen) = b.open_container(chest, 0, 27).await?;
        assert_eq!(&shelf[..27], &seen[..27]);
        let book = shelf[..27]
            .iter()
            .position(|i| i.is_some_and(|s| s.0 == 340))
            .unwrap();
        let loot = shelf[book].unwrap();
        assert!(a.click(wa, book as i16, 1, Some(loot), false).await?.0);
        assert!(a.click(wa, 55, 2, None, false).await?.0);
        loop {
            b.packet(0x68).await?;
            if b.contents(wb).await?[book].is_none() {
                break;
            }
        }
        a.socket.write_all(&[0x65, wa]).await?;
        b.socket.write_all(&[0x65, wb]).await?;
        for dz in (3..=28).rev() {
            for (peer, dx) in [(&mut a, -0.5), (&mut b, 0.5)] {
                let xx = f64::from(x) + dx;
                assert_eq!(peer.at(xx.floor() as i32, y, z + dz).id, 0);
                peer.step([xx, f64::from(y), f64::from(z + dz) + 0.5], true)
                    .await?;
            }
        }
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            assert_eq!(peer.cages.get(&[x + 4, y.into(), z + 3]), Some(&60));
            assert_eq!(peer.at(x, y - 1, z).id, 11);
            peer.hotbar = 381;
        }
        let frames: Vec<_> = (-1..=1)
            .flat_map(|d| {
                [
                    (x + d, z - 2, 0),
                    (x + 2, z + d, 1),
                    (x + d, z + 2, 2),
                    (x - 2, z + d, 3),
                ]
            })
            .collect();
        let mut inserted = 0;
        for (i, &(fx, fz, facing)) in frames.iter().enumerate() {
            let old = a.at(fx, y, fz);
            assert_eq!((old.id, old.meta & 3), (120, facing));
            if old.meta & 4 != 0 {
                continue;
            }
            let actor = if i % 2 == 0 { &mut a } else { &mut b };
            actor
                .step(
                    [f64::from(fx) + 0.5, f64::from(y) + 1., f64::from(fz) + 0.5],
                    true,
                )
                .await?;
            actor.use_face(fx, y, fz, 1).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([fx, y.into(), fz], 120, facing | 4)
                    .await?;
            }
            inserted += 1;
        }
        assert!(inserted > 0);
        for peer in [&mut a, &mut b] {
            for dx in -1..=1 {
                for dz in -1..=1 {
                    peer.expect_change([x + dx, y.into(), z + dz], 119, 0)
                        .await?;
                }
            }
        }
        game.stop().await?;
        let game = start(dir.path()).await?;
        let mut a = join(&game, "Seeker").await?;
        let mut b = join(&game, "Scribe").await?;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            for dx in -1..=1 {
                for dz in -1..=1 {
                    assert_eq!(peer.at(x + dx, y, z + dz).id, 119);
                }
            }
        }
        game.stop().await?;
        let w = World::open(dir.path())?;
        let remaining: i16 = ["seeker", "scribe"]
            .into_iter()
            .map(|name| {
                w.player(name).unwrap().unwrap().1.slots[36]
                    .as_ref()
                    .map_or(0, |i| i16::from(i.count))
            })
            .sum();
        assert_eq!(remaining + inserted, 24);
        assert_eq!(
            w.player("seeker")?.unwrap().1.slots[37],
            Some(Item::new(340, loot.1, 0))
        );
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn builders_correct_a_reversed_frame_before_the_portal_opens() -> Result<()> {
    timeout(Duration::from_secs(37), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Mason").await?;
        let mut b = Peer::join(game.addr, "Witness").await?;
        let (x, z) = (10, 8);
        a.select(120, 0).await?;
        for (yaw, side, dx, dz) in [
            (180_f32, 0, 0, -2),
            (270., 1, 2, 0),
            (0., 2, 0, 2),
            (90., 3, -2, 0),
        ] {
            for i in -1..=1 {
                let (fx, fz) = (
                    x + dx + if dx == 0 { i } else { 0 },
                    z + dz + if dz == 0 { i } else { 0 },
                );
                let wrong = dx == -2 && i == 0;
                let mut look = vec![0x0c];
                look.extend((if wrong { yaw + 180. } else { yaw }).to_be_bytes());
                look.extend(60_f32.to_be_bytes());
                look.push(1);
                a.socket.write_all(&look).await?;
                a.use_face(fx, 3, fz, 1).await?;
                b.expect_change([fx, 4, fz], 120, if wrong { (side + 2) % 4 } else { side })
                    .await?;
            }
        }
        a.select(381, 0).await?;
        for (side, dx, dz) in [(0, 0, -2), (1, 2, 0), (2, 0, 2), (3, -2, 0)] {
            for i in -1..=1 {
                let (fx, fz) = (
                    x + dx + if dx == 0 { i } else { 0 },
                    z + dz + if dz == 0 { i } else { 0 },
                );
                a.use_face(fx, 4, fz, 1).await?;
                b.expect_change(
                    [fx, 4, fz],
                    120,
                    4 | if dx == -2 && i == 0 { 1 } else { side },
                )
                .await?;
            }
        }
        let mut c = Peer::join(game.addr, "Reader").await?;
        for dx in -1..=1 {
            for dz in -1..=1 {
                assert_eq!(c.at(x + dx, 4, z + dz).id, 0);
            }
        }
        b.dig(x - 2, 4, z).await?;
        a.expect_change([x - 2, 4, z], 0, 0).await?;
        b.select(120, 0).await?;
        let mut look = vec![0x0c];
        look.extend(90_f32.to_be_bytes());
        look.extend(60_f32.to_be_bytes());
        look.push(1);
        b.socket.write_all(&look).await?;
        b.use_face(x - 2, 3, z, 1).await?;
        c.expect_change([x - 2, 4, z], 120, 3).await?;
        a.use_face(x - 2, 4, z, 1).await?;
        for peer in [&mut a, &mut b, &mut c] {
            for dx in -1..=1 {
                for dz in -1..=1 {
                    peer.expect_change([x + dx, 4, z + dz], 119, 0).await?;
                }
            }
        }
        game.stop().await?;
        let w = World::open(dir.path())?;
        assert_eq!(
            w.player("mason")?.unwrap().1.slots[36],
            Some(Item::new(381, 1, 0))
        );
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn both_delvers_see_the_silverfish_cage_activate_in_a_generated_portal_room() -> Result<()> {
    timeout(Duration::from_secs(36), async {
        let dir = tempfile::tempdir()?;
        let cage = [451, 27, -446];
        {
            let w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            for (name, x) in [("delver", 446.5), ("scribe", 447.5)] {
                w.save_player(
                    name,
                    &Pose {
                        pos: [x, 27., -424.5],
                        look: [0.; 2],
                    },
                    &PlayerState::empty(),
                )?;
            }
        }
        let mut cfg: Config = toml::from_str(include_str!("../../server.overworld.toml"))?;
        cfg.world = dir.path().into();
        cfg.view_distance = 2;
        cfg.spawn_animals = false;
        cfg.spawn_monsters = true;
        let game = Running::listen(cfg).await?;
        let mut a = join(&game, "Delver").await?;
        let mut b = join(&game, "Scribe").await?;
        for dz in (4..=24).rev() {
            for (peer, x) in [(&mut a, 446.5), (&mut b, 447.5)] {
                peer.step([x, 27., -448.5 + f64::from(dz)], true).await?;
            }
        }
        let mut seen = None;
        for peer in [&mut a, &mut b] {
            assert_eq!(peer.cages.get(&cage), Some(&60));
            loop {
                let mob = peer.mob().await?;
                if mob.kind == 60
                    && (mob.pos[0] / 32 - cage[0]).abs() < 6
                    && (mob.pos[2] / 32 - cage[2]).abs() < 6
                    && seen.is_none_or(|id| mob.id == id)
                {
                    seen = Some(mob.id);
                    break;
                }
            }
            peer.world_effect(2004, 0, Some(cage)).await?;
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn surveyors_follow_an_eye_over_a_chunk_edge_restart_and_throw_above_the_room() -> Result<()>
{
    timeout(Duration::from_secs(45), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            // A survey platform over the room allows both players to follow the same line.
            let floor: Vec<_> = (413..=450)
                .flat_map(|x| (-450..=-447).map(move |z| (BlockPos { x, y: 109, z }, 1, 0)))
                .collect();
            w.fixture_blocks(&floor)?;
            if let Some(dest) = std::env::var_os("KOUSAKA_QA_EYE_FIXTURE") {
                w.view(
                    1,
                    (415_i32.div_euclid(16), (-449_i32).div_euclid(16)),
                    2,
                    &Default::default(),
                )?;
                export_region_fixture(dir.path(), Path::new(&dest))?;
            }
            for (name, x) in [("seeker", 415.5), ("scribe", 414.5)] {
                let mut inv = PlayerState::empty();
                if name == "seeker" {
                    inv.slots[36] = Some(Item::new(381, 2, 0));
                }
                w.save_player(
                    name,
                    &Pose {
                        pos: [x, 110., -448.5],
                        look: [0.; 2],
                    },
                    &inv,
                )?;
            }
        }
        let game = start(dir.path()).await?;
        let mut a = join(&game, "Seeker").await?;
        let mut b = join(&game, "Scribe").await?;
        a.use_face(-1, 255, -1, 255).await?;
        let launch = a.object(72, 0).await?;
        let watched = b.object(72, 0).await?;
        assert_eq!(launch, watched);
        assert_eq!(
            (launch.pos[0], launch.pos[2]),
            (415 * 32 + 16, -449 * 32 + 16)
        );
        assert_eq!(launch.motion, None);
        for p in [&mut a, &mut b] {
            let pos = p.mob_position(launch.id, |v| v[0] >= 416 * 32).await?;
            assert!(pos[1] > launch.pos[1] && pos[2] == launch.pos[2]);
        }
        game.stop().await?;
        let game = start(dir.path()).await?;
        let mut a = join(&game, "Seeker").await?;
        let mut b = join(&game, "Scribe").await?;
        let eye = a.object(72, 0).await?;
        let seen = b.object(72, 0).await?;
        assert_eq!(eye.id, seen.id);
        assert!(eye.pos[0] > launch.pos[0]);
        for p in [&mut a, &mut b] {
            let end = p.mob_position(eye.id, |v| v[0] >= 427 * 32 + 15).await?;
            assert!(end[1] >= launch.pos[1] + 7 * 32 && end[2] == launch.pos[2]);
            p.wait_destroyed(eye.id).await?;
        }
        // Both see the same terminal event, whether this particular eye breaks or drops.
        for p in [&mut a, &mut b] {
            p.fence().await?;
        }
        let shattered = a.effects.iter().any(|(kind, _, _)| *kind == 2003);
        assert_eq!(
            shattered,
            b.effects.iter().any(|(kind, _, _)| *kind == 2003)
        );
        if !shattered {
            let (item, stack) = a.drop_of_kind(381).await?;
            assert_eq!(stack, (381, 1, 0));
            assert_eq!(b.drop_of_kind(381).await?.0, item);
        }
        for x in 416..=445 {
            a.step([f64::from(x) + 0.5, 110., -448.5], true).await?;
            b.step([f64::from(x) - 0.5, 110., -447.5], true).await?;
        }
        for p in [&mut a, &mut b] {
            p.fence().await?;
            p.objects.clear();
            assert_eq!(p.at(447, 27, -451).id, 120);
        }
        a.use_face(-1, 255, -1, 255).await?;
        let next = a.object(72, 0).await?;
        assert_eq!(b.object(72, 0).await?.id, next.id);
        for p in [&mut a, &mut b] {
            let lower = p
                .mob_position(next.id, |v| v[1] <= next.pos[1] - 7 * 32)
                .await?;
            assert!((lower[0] - 447 * 32 - 16).abs() < 8);
            p.wait_destroyed(next.id).await?;
        }
        game.stop().await?;
        let w = World::open(dir.path())?;
        let (_, state) = w.player("seeker")?.unwrap();
        // Walking under a returned Eye may collect it on the way to the second throw.
        let remaining: i16 = state
            .slots
            .iter()
            .flatten()
            .filter(|s| s.id == 381)
            .map(|s| i16::from(s.count))
            .sum();
        assert!(remaining <= i16::from(!shattered));
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn two_saved_eyes_finish_once_and_the_returned_item_can_be_collected() -> Result<()> {
    use fastnbt::Value;
    timeout(Duration::from_secs(25), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            // Materialize the flat chunk, then supply two reproducible in-flight Anvil records.
            w.fixture_blocks(&[(BlockPos { x: 11, y: 3, z: 8 }, 1, 0)])?;
            super::environment::supplies(&w, "watcher", [8.5, 4., 8.5], &[])?;
            super::environment::supplies(&w, "catcher", [9.5, 4., 8.5], &[])?;
        }
        let path = dir.path().join("region/r.0.0.mca");
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)?;
        let mut region = fastanvil::Region::from_stream(file)?;
        let mut chunk: Value = fastnbt::from_bytes(&region.read_chunk(0, 0)?.unwrap())?;
        let Value::Compound(root) = &mut chunk else {
            unreachable!()
        };
        let Some(Value::Compound(level)) = root.get_mut("Level") else {
            unreachable!()
        };
        let Value::List(entities) = level
            .entry("Entities".to_owned())
            .or_insert(Value::List(vec![]))
        else {
            unreachable!()
        };
        for (key, x, returns) in [(91, 12.5, 1), (92, 6.5, 0)] {
            let pos = Value::List([x, 5.5, 8.5].map(Value::Double).to_vec());
            entities.push(Value::Compound(std::collections::HashMap::from([
                ("id".into(), Value::String("EyeOfEnderSignal".into())),
                ("Pos".into(), pos.clone()),
                ("KousakaOrigin".into(), pos.clone()),
                ("KousakaTarget".into(), pos),
                ("KousakaEyeKey".into(), Value::Long(key)),
                ("KousakaAge".into(), Value::Short(15)),
                ("KousakaReturn".into(), Value::Byte(returns)),
            ])));
        }
        region.write_chunk(0, 0, &fastnbt::to_bytes(&chunk)?)?;
        drop(region);
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Catcher").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        let mut returned = None;
        for p in [&mut a, &mut b] {
            while p.objects.iter().filter(|o| o.kind == 72).count() < 2 {
                p.packet(0x17).await?;
                p.read_object().await?;
            }
            let ids = p
                .objects
                .iter()
                .filter(|o| o.kind == 72)
                .map(|o| o.id)
                .collect::<Vec<_>>();
            for id in ids {
                p.wait_destroyed(id).await?;
            }
            assert!(p.effects.contains(&(2003, [6, 5, 8], 0)));
            let (id, stack) = p.drop_of_kind(381).await?;
            assert_eq!(stack, (381, 1, 0));
            assert_eq!(*returned.get_or_insert(id), id);
        }
        a.step([12.5, 4., 8.5], true).await?;
        for p in [&mut a, &mut b] {
            p.collected(returned.unwrap(), 1).await?;
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Catcher").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        assert_eq!(a.hotbar, 381);
        for p in [&mut a, &mut b] {
            p.fence().await?;
            assert!(p.objects.is_empty());
            assert!(p.observed_drops(381).await?.is_empty());
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn two_survival_explorers_mark_a_newly_frozen_shore_and_return_from_the_forest() -> Result<()>
{
    timeout(Duration::from_secs(70), async {
        let tmp = tempfile::tempdir()?;
        {
            let w = World::open_generated(
                tmp.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            environment::supplies(&w, "scout", [-215.5, 65., 82.5], &[(4, 3, 0)])?;
            environment::supplies(&w, "guide", [-214.5, 65., 82.5], &[])?;
        }
        let game = start(tmp.path()).await?;
        let mut a = join(&game, "Scout").await?;
        let mut b = join(&game, "Guide").await?;
        for peer in [&mut a, &mut b] {
            ensure!(
                peer.biome(-216, 82) == 4 && peer.biome(-232, 72) == 12,
                "warm bank and ice plains"
            );
            ensure!(
                peer.at(-232, 62, 72).id == 79 && peer.at(-232, 63, 72).id == 0,
                "frozen inlet"
            );
            ensure!(
                (-246..=-234)
                    .any(|x| (79..=87)
                        .any(|z| peer.at(x, (surface(peer, x, z) + 1) as u8, z).id == 78)),
                "snow bank"
            );
            hike(peer, (-233, 72)).await?;
        }
        a.hotbar = 4;
        a.use_face(-232, 62, 72, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([-232, 63, 72], 4, 0).await?;
        }
        for peer in [&mut a, &mut b] {
            hike(peer, (-215, 82)).await?;
        }
        game.stop().await?;
        let game = start(tmp.path()).await?;
        let mut a = join(&game, "Scout").await?;
        let mut b = join(&game, "Guide").await?;
        for peer in [&mut a, &mut b] {
            hike(peer, (-233, 72)).await?;
            ensure!(peer.at(-232, 63, 72).id == 4 && peer.at(-232, 62, 72).id == 79);
        }
        ensure!(a.initial_inventory[36] == Some((4, 2, 0)));
        game.stop().await?;
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_WINTER_COAST") {
            let dest = Path::new(&dest);
            export_region_fixture(tmp.path(), dest)?;
            World::open(dest)?.save_player(
                "houseprobe",
                &Pose {
                    pos: [-239.5, 65., 84.5],
                    look: [-149., 12.],
                },
                &PlayerState::empty(),
            )?;
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn two_climbers_cross_from_snowy_hills_to_ice_plains() -> Result<()> {
    timeout(Duration::from_secs(50), async {
        let tmp = tempfile::tempdir()?;
        {
            let w = World::open_generated(
                tmp.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            for (name, x) in [("climber", 220.5), ("guide", 221.5)] {
                environment::supplies(&w, name, [x, 91., -115.5], &[])?;
            }
        }
        let game = start(tmp.path()).await?;
        let mut a = join(&game, "Climber").await?;
        let mut b = join(&game, "Guide").await?;
        for peer in [&mut a, &mut b] {
            ensure!(peer.biome(220, -116) == 13 && peer.biome(220, -104) == 12);
            let mut snow = 0;
            for z in -117..=-104 {
                let y = (surface(peer, 220, z) + 1) as u8;
                snow += usize::from(peer.at(220, y, z).id == 78);
            }
            ensure!(snow >= 5, "found {snow} snow layers on the ridge");
            hike(peer, (220, -103)).await?;
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn explorers_follow_the_existing_world_frontier_to_an_untouched_frozen_cove() -> Result<()> {
    timeout(Duration::from_secs(60), async {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path().join("frontier");
        if let Some(copy) = std::env::var_os("KOUSAKA_QA_SAVED_FRONTIER") {
            export_region_fixture(Path::new(&copy), &dir)?;
        }
        {
            let w = World::open_generated(
                &dir,
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            for (name, x) in [("hiker", -247.5), ("ranger", -246.5)] {
                environment::supplies(&w, name, [x, 70., -15.5], &[])?;
            }
        }
        let game = start(&dir).await?;
        let mut a = join(&game, "Hiker").await?;
        let mut b = join(&game, "Ranger").await?;
        for peer in [&mut a, &mut b] {
            hike(peer, (-272, -16)).await?;
            ensure!(peer.biome(-272, -16) == 12 && peer.at(-272, 62, -16).id == 79);
            ensure!((-288..=-279).any(|x| {
                (-23..=-15).any(|z| peer.at(x, (surface(peer, x, z) + 1) as u8, z).id == 78)
            }));
        }
        game.stop().await?;
        let game = start(&dir).await?;
        let ranger = join(&game, "Ranger").await?;
        ensure!(ranger.pos[0].floor() as i32 == -272 && ranger.at(-272, 62, -16).id == 79);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn two_foragers_harvest_wild_cane_and_cactus_then_revisit_the_shore() -> Result<()> {
    timeout(Duration::from_secs(40), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            // A desert bank on seed 12613. No block or plant fixture.
            environment::supplies(&w, "grower", [-211.5, 64., -266.5], &[])?;
            environment::supplies(&w, "helper", [-207.5, 63., -259.5], &[])?;
        }
        let game = start(dir.path()).await?;
        let mut a = join(&game, "Grower").await?;
        let mut b = join(&game, "Helper").await?;
        for peer in [&a, &b] {
            assert_eq!(peer.at(-211, 63, -267).id, 12);
            assert_eq!(peer.at(-209, 62, -260).id, 12);
            assert_eq!(peer.at(-209, 62, -259).id, 9);
            for dy in 0..3 {
                assert_eq!(peer.at(-211, 64 + dy, -267).id, 81);
                assert_eq!(peer.at(-209, 63 + dy, -260).id, 83);
            }
        }
        a.dig(-211, 64, -267).await?;
        a.dig_status(-211, 64, -267, 2).await?;
        for (x, y, z, kind) in [(-211, 64, -267, 81), (-209, 63, -260, 338)] {
            if kind == 338 {
                b.dig(x, y, z).await?;
            }
            for peer in [&mut a, &mut b] {
                for dy in 0..3 {
                    peer.expect_change([x, i32::from(y) + dy, z], 0, 0).await?;
                }
            }
            for _ in 0..3 {
                assert_eq!(
                    a.spawned_item((kind, 1, 0)).await?,
                    b.spawned_item((kind, 1, 0)).await?
                );
            }
        }
        game.stop().await?;
        let game = start(dir.path()).await?;
        let a = join(&game, "Grower").await?;
        let b = join(&game, "Helper").await?;
        for peer in [&a, &b] {
            for dy in 0..3 {
                assert_eq!(peer.at(-211, 64 + dy, -267).id, 0);
                assert_eq!(peer.at(-209, 63 + dy, -260).id, 0);
            }
            assert_eq!(peer.at(-209, 62, -259).id, 9);
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn cavers_harvest_dim_brown_and_unlit_red_mushrooms_in_generated_galleries() -> Result<()> {
    timeout(Duration::from_secs(50), async {
        for (id, x, y, z, wx, wy, wz) in [
            (39, -42, 23, 120, -41, 23, 121),
            (40, 79, 27, -53, 80, 28, -50),
        ] {
            let dir = tempfile::tempdir()?;
            {
                let w = World::open_generated(
                    dir.path(),
                    Some(Mode::Survival),
                    Generator::Overworld,
                    Some(SEED),
                )?;
                for (name, px, py, pz) in [("miner", x, y, z), ("scout", wx, wy, wz)] {
                    environment::supplies(
                        &w,
                        name,
                        [f64::from(px) + 0.5, f64::from(py), f64::from(pz) + 0.5],
                        &[],
                    )?;
                }
            }
            let game = start(dir.path()).await?;
            let mut a = join(&game, "Miner").await?;
            let mut b = join(&game, "Scout").await?;
            for peer in [&a, &b] {
                let found = peer.at(x, y, z);
                assert_eq!(
                    (found.id, found.sky, found.light),
                    (id, 0, u8::from(id == 39))
                );
                assert!(matches!(peer.at(x, y - 1, z).id, 1 | 3));
                assert_eq!(peer.at(wx, wy, wz).id, id);
            }
            a.dig(x, y, z).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([x, i32::from(y), z], 0, 0).await?;
            }
            assert_eq!(
                a.spawned_item((id as i16, 1, 0)).await?,
                b.spawned_item((id as i16, 1, 0)).await?
            );
            game.stop().await?;
            let game = start(dir.path()).await?;
            let late = join(&game, "Scout").await?;
            let cleared = late.at(x, y, z);
            assert_eq!((cleared.id, cleared.light), (0, 0));
            assert_eq!(late.at(wx, wy, wz).id, id);
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn potters_mine_a_generated_clay_bed_and_revisit_the_flooded_pit() -> Result<()> {
    timeout(Duration::from_secs(40), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            environment::supplies(&w, "potter", [-89.5, 63., -80.5], &[(277, 1, 0)])?;
            environment::supplies(&w, "helper", [-89.5, 63., -79.5], &[])?;
        }
        let game = start(dir.path()).await?;
        let mut a = join(&game, "Potter").await?;
        let mut b = join(&game, "Helper").await?;
        for peer in [&a, &b] {
            assert_eq!(peer.at(-92, 61, -81).id, 82);
            assert_eq!(peer.at(-92, 62, -81).id, 9);
            assert_eq!(peer.at(-92, 61, -82).id, 82);
        }
        a.dig(-92, 61, -81).await?;
        tokio::time::sleep(Duration::from_millis(220)).await;
        a.dig_status(-92, 61, -81, 2).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([-92, 61, -81], 0, 0).await?;
        }
        let mut ids = std::collections::HashSet::new();
        for _ in 0..4 {
            let drop = a.spawned_item((337, 1, 0)).await?;
            assert_eq!(drop, b.spawned_item((337, 1, 0)).await?);
            assert!(ids.insert(drop.0));
        }
        for peer in [&mut a, &mut b] {
            peer.expect_change([-92, 61, -81], 8, 8).await?;
        }
        game.stop().await?;
        let game = start(dir.path()).await?;
        let a = join(&game, "Potter").await?;
        let b = join(&game, "Helper").await?;
        for peer in [&a, &b] {
            assert!(matches!(peer.at(-92, 61, -81).id, 8 | 9));
            assert_eq!(peer.at(-92, 61, -82).id, 82);
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn pickers_find_a_wild_lily_pad_and_revisit_the_cleared_water() -> Result<()> {
    timeout(Duration::from_secs(40), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            environment::supplies(&w, "picker", [505.5, 63., 240.5], &[])?;
            environment::supplies(&w, "helper", [505.5, 63., 241.5], &[])?;
        }
        for first in [true, false] {
            let game = start(dir.path()).await?;
            let mut a = join(&game, "Picker").await?;
            let mut b = join(&game, "Helper").await?;
            for peer in [&a, &b] {
                assert_eq!(peer.biome(503, 240), 6);
                let water = peer.at(503, 62, 240);
                assert_eq!((water.id, water.meta), (9, 0));
                assert_eq!(peer.at(503, 63, 240).id, if first { 111 } else { 0 });
            }
            if first {
                a.dig(503, 63, 240).await?;
                for peer in [&mut a, &mut b] {
                    peer.expect_change([503, 63, 240], 0, 0).await?;
                    peer.expect_change([503, 62, 240], 9, 0).await?;
                }
                assert_eq!(
                    a.spawned_item((111, 1, 0)).await?,
                    b.spawned_item((111, 1, 0)).await?
                );
            }
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn swamp_foragers_shear_a_wild_vine_and_leave_the_upper_strand() -> Result<()> {
    timeout(Duration::from_secs(36), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            environment::supplies(&w, "picker", [509.5, 65., 245.5], &[(359, 1, 0)])?;
            environment::supplies(&w, "helper", [505.5, 63., 241.5], &[])?;
        }
        for first in [true, false] {
            let game = start(dir.path()).await?;
            let mut a = join(&game, "Picker").await?;
            let mut b = join(&game, "Helper").await?;
            for peer in [&a, &b] {
                assert_eq!(peer.biome(503, 240), 6);
                assert_eq!(peer.at(503, 63, 240).id, 111);
                assert_eq!(peer.at(508, 66, 245).id, 106);
                let cut = peer.at(508, 65, 245);
                assert_eq!((cut.id, cut.meta), if first { (106, 1) } else { (0, 0) });
            }
            if first {
                a.dig(508, 65, 245).await?;
                tokio::time::sleep(Duration::from_millis(410)).await;
                a.dig_status(508, 65, 245, 2).await?;
                for peer in [&mut a, &mut b] {
                    peer.expect_change([508, 65, 245], 0, 0).await?;
                }
                assert_eq!(
                    a.spawned_item((106, 1, 0)).await?,
                    b.spawned_item((106, 1, 0)).await?
                );
            } else {
                assert_eq!(a.initial_inventory[36], Some((359, 1, 1)));
            }
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn foragers_turn_a_wild_pumpkin_into_four_seeds_and_return_to_the_patch() -> Result<()> {
    timeout(Duration::from_secs(36), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            environment::supplies(&w, "picker", [10.5, 95., -179.5], &[(279, 1, 0)])?;
            environment::supplies(&w, "helper", [11.5, 95., -179.5], &[])?;
        }
        let game = start(dir.path()).await?;
        let mut a = join(&game, "Picker").await?;
        let mut b = join(&game, "Helper").await?;
        for peer in [&a, &b] {
            assert_eq!(peer.biome(12, -181), 1);
            let fruit = peer.at(12, 95, -181);
            assert_eq!((fruit.id, fruit.meta), (86, 1));
            assert_eq!(peer.at(12, 94, -181).id, 2);
        }
        a.dig(12, 95, -181).await?;
        tokio::time::sleep(Duration::from_millis(340)).await;
        a.dig_status(12, 95, -181, 2).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([12, 95, -181], 0, 0).await?;
        }
        let drop = a.spawned_item((86, 1, 0)).await?;
        assert_eq!(drop, b.spawned_item((86, 1, 0)).await?);
        b.travel([12.5, 95., -180.5], false).await?;
        let receiver = b.entity;
        for peer in [&mut a, &mut b] {
            peer.collected(drop.0, receiver).await?;
        }
        for (seq, slot, predicted) in [
            (1, 36, Some((86, 1, 0))),
            (2, 1, None),
            (3, 0, Some((361, 4, 0))),
            (4, 36, None),
        ] {
            assert!(b.click(0, slot, seq, predicted, false).await?.0);
        }
        game.stop().await?;
        let game = start(dir.path()).await?;
        let a = join(&game, "Picker").await?;
        let b = join(&game, "Helper").await?;
        assert_eq!(b.initial_inventory[36], Some((361, 4, 0)));
        for peer in [&a, &b] {
            assert_eq!(peer.at(12, 95, -181).id, 0);
            assert_eq!(peer.at(10, 94, -180).id, 86);
            assert_eq!(peer.at(11, 94, -180).id, 86);
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn two_foragers_shear_and_replant_a_wild_desert_bush() -> Result<()> {
    timeout(Duration::from_secs(40), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            environment::supplies(&w, "gardener", [-215.5, 69., -281.5], &[(359, 1, 0)])?;
            environment::supplies(&w, "collector", [-217.5, 70., -282.5], &[])?;
        }
        let game = start(dir.path()).await?;
        let mut a = join(&game, "Gardener").await?;
        let mut b = join(&game, "Collector").await?;
        let patch = [(-216, 69, -282), (-218, 70, -283), (-215, 67, -280)];
        for peer in [&a, &b] {
            for (x, y, z) in patch {
                let plant = peer.at(x, y, z);
                assert_eq!(
                    (peer.at(x, y - 1, z).id, plant.id, plant.meta),
                    (12, 32, 0),
                    "at {x} {y} {z}"
                );
            }
        }
        a.dig(-216, 69, -282).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([-216, 69, -282], 0, 0).await?;
        }
        let drop = a.spawned_item((32, 1, 0)).await?;
        assert_eq!(drop, b.spawned_item((32, 1, 0)).await?);
        let picker = a.entity;
        for peer in [&mut a, &mut b] {
            peer.collected(drop.0, picker).await?;
        }
        environment::held(&mut a, 1, 32, 0).await?;
        a.use_face(-216, 68, -282, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([-216, 69, -282], 32, 0).await?;
        }
        b.dig(-218, 70, -283).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([-218, 70, -283], 0, 0).await?;
        }
        game.stop().await?;
        let game = start(dir.path()).await?;
        let a = join(&game, "Gardener").await?;
        let b = join(&game, "Collector").await?;
        assert_eq!(a.initial_inventory[36], Some((359, 1, 0)));
        assert_eq!(a.initial_inventory[37], None);
        for peer in [&a, &b] {
            assert_eq!(peer.at(-216, 69, -282).id, 32);
            assert_eq!(peer.at(-218, 70, -283).id, 0);
            assert_eq!(peer.at(-215, 67, -280).id, 32);
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn forest_oak_spans_generation_cells_in_either_exploration_order() -> Result<()> {
    timeout(Duration::from_secs(60), async {
        let mut baseline = None;
        for first in [(39, 62), (40, 62)] {
            let tmp = tempfile::tempdir()?;
            {
                let mut w = World::open_generated(
                    tmp.path(),
                    Some(Mode::Survival),
                    Generator::Overworld,
                    Some(SEED),
                )?;
                assert!(w.view(1, first, 0, &Default::default())?.is_some());
                environment::supplies(&w, "logger", [638.5, 77., 997.5], &[(279, 1, 0)])?;
                environment::supplies(&w, "ranger", [641.5, 77., 997.5], &[])?;
            }
            let game = start(tmp.path()).await?;
            let mut a = join(&game, "Logger").await?;
            let mut b = join(&game, "Ranger").await?;
            for peer in [&mut a, &mut b] {
                peer.fence().await?;
                assert_eq!(peer.biome(639, 998), 4);
                let mut tree = vec![];
                for x in 632..=646 {
                    for z in 991..=1005 {
                        for y in 77..=92 {
                            let v = peer.at(x, y, z);
                            if matches!(v.id, 17 | 18) {
                                tree.push((x, y, z, v.id, v.meta & 3));
                            }
                        }
                    }
                }
                assert_eq!(baseline.get_or_insert_with(|| tree.clone()), &tree);
                for y in 77..=88 {
                    assert!(tree.contains(&(639, y, 998, 17, 0)));
                }
                assert!(tree.contains(&(640, 82, 998, 17, 0)));
                for y in 75..=81 {
                    let birch = peer.at(648, y, 1006);
                    assert_eq!((birch.id, birch.meta), (17, 2));
                }
            }
            environment::held(&mut a, 0, 279, 0).await?;
            enchanted_tools::mine(&mut a, [639, 78, 998]).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([639, 78, 998], 0, 0).await?;
            }
            let id = a.spawned_item((17, 1, 0)).await?;
            assert_eq!(id, b.spawned_item((17, 1, 0)).await?);
            game.stop().await?;
            let game = start(tmp.path()).await?;
            let mut reader = join(&game, "Ranger").await?;
            reader.fence().await?;
            assert_eq!(reader.at(639, 78, 998).id, 0);
            assert_eq!(reader.at(640, 82, 998).id, 17);
            assert_eq!(reader.at(648, 81, 1006).meta, 2);
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn snow_returns_to_both_taiga_slopes_and_spruce_tops_stay_white() -> Result<()> {
    timeout(Duration::from_secs(65), async {
        let tmp = tempfile::tempdir()?;
        {
            let w = World::open_generated(
                tmp.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            environment::supplies(&w, "scout", [329.5, 85., -397.5], &[(277, 1, 0)])?;
            environment::supplies(&w, "guide", [330.5, 85., -397.5], &[(277, 1, 0)])?;
        }
        weather::prepare(tmp.path(), false, 32000)?;
        let game = start(tmp.path()).await?;
        let mut a = join(&game, "Scout").await?;
        let mut b = join(&game, "Guide").await?;
        let targets = [[329, 85, -399], [331, 86, -398]];
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            for (i, [x, y, z]) in targets.into_iter().enumerate() {
                assert_eq!(peer.biome(x, z), [5, 19][i]);
                assert_eq!(peer.at(x, y as u8, z).id, 78);
            }
            for (x, y, z, top) in [(321, 81, -399, 91), (335, 87, -393, 96)] {
                let wood = peer.at(x, y, z);
                assert_eq!((wood.id, wood.meta), (17, 1));
                let leaf = peer.at(x, top - 1, z);
                assert_eq!((leaf.id, leaf.meta & 3), (18, 1));
                assert_eq!(peer.at(x, top, z).id, 78);
            }
            environment::held(peer, 0, 277, 0).await?;
        }
        enchanted_tools::mine(&mut a, targets[0]).await?;
        enchanted_tools::mine(&mut b, targets[1]).await?;
        for peer in [&mut a, &mut b] {
            for pos in targets {
                peer.expect_change(pos, 0, 0).await?;
            }
        }
        for n in 0..12 {
            game.state
                .upgrade()
                .unwrap()
                .replay_winter(4096, 0x5a19 + n)?;
            a.fence().await?;
            if targets
                .iter()
                .all(|&[x, y, z]| a.at(x, y as u8, z).id == 78)
            {
                break;
            }
        }
        for peer in [&mut a, &mut b] {
            for pos in targets {
                peer.expect_change(pos, 78, 0).await?;
            }
        }
        game.stop().await?;
        let game = start(tmp.path()).await?;
        let mut back = join(&game, "Guide").await?;
        back.fence().await?;
        for (i, [x, y, z]) in targets.into_iter().enumerate() {
            assert_eq!(back.biome(x, z), [5, 19][i]);
            assert_eq!(back.at(x, y as u8, z).id, 78);
        }
        game.stop().await?;
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn jungle_foragers_shear_ferns_and_recover_oak_leaves_from_a_jungle_wood_shrub() -> Result<()>
{
    timeout(Duration::from_secs(70), async {
        let tmp = tempfile::tempdir()?;
        {
            let w = World::open_generated(
                tmp.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            environment::supplies(&w, "forager", [29.5, 85., 109.5], &[(359, 1, 0)])?;
            environment::supplies(&w, "logger", [30.5, 85., 109.5], &[(279, 1, 0)])?;
        }
        let game = start(tmp.path()).await?;
        let mut a = join(&game, "Forager").await?;
        let mut b = join(&game, "Logger").await?;
        let sites = [[30, 85, 108], [27, 86, 109], [26, 86, 109]];
        let items = [(31, 1, 2), (18, 1, 0), (17, 1, 3)];
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            assert_eq!(peer.biome(30, 108), 21);
            assert_eq!(peer.biome(26, 109), 22);
            for ([x, y, z], (id, _, m)) in sites.into_iter().zip(items) {
                let v = peer.at(x, y as u8, z);
                assert_eq!((v.id, v.meta & 7), (id as u16, m as u8));
            }
            for (x, z, n) in [(27, 111, 15), (28, 111, 14), (27, 112, 14), (28, 112, 14)] {
                for y in 85..85 + n {
                    let v = peer.at(x, y, z);
                    assert_eq!((v.id, v.meta), (17, 3));
                }
                assert_eq!(peer.at(x, 85 + n, z).id, 18);
            }
            let vine = peer.at(29, 86, 111);
            assert_eq!((vine.id, vine.meta), (106, 2));
        }
        environment::held(&mut a, 0, 359, 0).await?;
        environment::held(&mut b, 0, 279, 0).await?;
        for (i, (pos, item)) in sites.into_iter().zip(items).enumerate() {
            if i < 2 {
                a.dig(pos[0], pos[1] as u8, pos[2]).await?;
            } else {
                enchanted_tools::mine(&mut b, pos).await?;
            }
            for peer in [&mut a, &mut b] {
                peer.expect_change(pos, 0, 0).await?;
            }
            let entity = a.spawned_item(item).await?;
            assert_eq!(b.spawned_item(item).await?, entity);
        }
        game.stop().await?;
        let game = start(tmp.path()).await?;
        let mut reader = join(&game, "Logger").await?;
        reader.fence().await?;
        for [x, y, z] in sites {
            assert_eq!(reader.at(x, y as u8, z).id, 0);
        }
        assert_eq!(reader.at(27, 99, 111).id, 17);
        assert_eq!(reader.at(28, 98, 112).id, 17);
        game.stop().await?;
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn explorers_share_natural_ocelot_births_on_generated_jungle_grass() -> Result<()> {
    timeout(Duration::from_secs(60), async {
        let tmp = tempfile::tempdir()?;
        {
            let w = World::open_generated(
                tmp.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            for name in ["forager", "logger"] {
                environment::supplies(&w, name, [29.5, 85., 109.5], &[])?;
            }
        }
        let mut cfg: Config = toml::from_str(include_str!("../../server.overworld.toml"))?;
        cfg.world = tmp.path().to_owned();
        cfg.difficulty = 0;
        cfg.view_distance = 2;
        cfg.spawn_monsters = false;
        cfg.spawn_animals = false;
        let game = Running::listen(cfg).await?;
        let mut a = join(&game, "Forager").await?;
        let mut b = join(&game, "Logger").await?;
        for seed in 0..256 {
            game.state.upgrade().unwrap().replay_hostile_spawns(seed)?;
        }
        let seen = a.mob().await?;
        let other = loop {
            let m = b.mob().await?;
            if m.id == seen.id {
                break m;
            }
        };
        assert_eq!((seen.kind, other.kind), (98, 98));
        assert_eq!((seen.id, seen.pos), (other.id, other.pos));
        let [x, y, z] = seen.pos.map(|v| v.div_euclid(32));
        for peer in [&a, &b] {
            assert!(matches!(peer.biome(x, z), 21 | 22));
            assert!(y >= 63);
            assert_eq!(peer.at(x, y as u8 - 1, z).id, 2);
        }
        game.stop().await
    })
    .await?
}

async fn observe_pack(center: [f64; 3], biome: u8) -> Result<()> {
    let dir = tempfile::tempdir()?;
    {
        let mut w = World::open_generated(
            dir.path(),
            Some(Mode::Survival),
            Generator::Overworld,
            Some(SEED),
        )?;
        w.save_time(6000)?;
        for name in ["scout", "tracker"] {
            environment::supplies(&w, name, center, &[])?;
        }
    }
    let game = start(dir.path()).await?;
    let mut a = join(&game, "Scout").await?;
    let mut b = join(&game, "Tracker").await?;
    game.state.upgrade().unwrap().replay_passive_spawns(19)?;
    let mut first = std::collections::BTreeMap::new();
    let mut second = std::collections::BTreeMap::new();
    for (peer, pack) in [(&mut a, &mut first), (&mut b, &mut second)] {
        let mut snow = false;
        for _ in 0..4 {
            let m = peer.mob().await?;
            let [x, y, z] = m.pos.map(|v| v.div_euclid(32));
            let feet = peer.at(x, y as u8, z).id;
            assert_eq!(m.kind, 95, "seed 19 at {center:?}, birth ({x},{y},{z})");
            assert_eq!(
                (m.meta[&12], m.meta[&16], m.meta[&17], m.meta[&18]),
                (0, 0, 0, 8)
            );
            assert_eq!(biome, peer.biome(x, z));
            assert_eq!(peer.at(x, y as u8 - 1, z).id, 2);
            assert!(matches!(feet, 0 | 31 | 78));
            snow |= feet == 78;
            pack.insert(m.id, [x, y, z]);
        }
        assert_eq!(snow, biome == 19);
    }
    assert_eq!(first, second);
    assert_eq!(first.len(), 4);
    for axis in [0, 1, 2] {
        let values = first.values().map(|p| p[axis]);
        assert!(values.clone().max().unwrap() - values.min().unwrap() <= 8);
    }
    if biome == 19 {
        assert!(first.values().any(|p| p[0] < 352));
        assert!(first.values().any(|p| p[0] >= 352));
    }
    game.stop().await?;
    let saved = pets::native_pets(dir.path(), "Wolf")?;
    assert_eq!(saved.len(), 4);
    let game = start(dir.path()).await?;
    let mut c = join(&game, "Tracker").await?;
    for _ in 0..4 {
        let m = c.mob().await?;
        assert_eq!(
            (m.kind, m.meta[&16], m.meta[&17], m.meta[&18]),
            (95, 0, 0, 8)
        );
    }
    game.stop().await
}

#[tokio::test]
async fn forest_and_taiga_packs_arrive_together_and_stay_wild_on_restart() -> Result<()> {
    timeout(Duration::from_secs(80), async {
        observe_pack([638.5, 77., 997.5], 4).await?;
        observe_pack([512.5, 89., -230.5], 18).await?;
        observe_pack([329.5, 85., -397.5], 19).await
    })
    .await?
}

#[tokio::test]
async fn squid_schools_swim_across_a_generated_ocean_and_survive_restart() -> Result<()> {
    timeout(Duration::from_secs(55), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            w.fixture_blocks(&[(environment::p(8, 63, 392), 5, 0)])?;
            w.save_time(18000)?;
            for name in ["scout", "tracker", "diver"] {
                environment::supplies(&w, name, [8.5, 64., 392.5], &[])?;
            }
        }
        let game = start(dir.path()).await?;
        let mut a = join(&game, "Scout").await?;
        let mut b = join(&game, "Tracker").await?;
        game.state.upgrade().unwrap().replay_aquatic(284)?;
        let mut first = std::collections::BTreeMap::new();
        let mut second = std::collections::BTreeMap::new();
        for (peer, shoal) in [(&mut a, &mut first), (&mut b, &mut second)] {
            for _ in 0..12 {
                let m = peer.mob().await?;
                assert_eq!(m.kind, 94);
                let [x, y, z] = m.pos.map(|v| v.div_euclid(32));
                assert_eq!(peer.at(x, y as u8, z).id, 9);
                assert!((x - 8).pow(2) + (y - 64).pow(2) + (z - 392).pow(2) >= 24 * 24);
                shoal.insert(m.id, m.pos);
            }
        }
        assert_eq!(first, second);
        for y in [46, 51, 62] {
            assert_eq!(first.values().filter(|p| p[1] == y * 32).count(), 4);
        }
        game.state.upgrade().unwrap().replay_aquatic(315)?;
        let (&id, &birth) = first.iter().find(|(_, p)| p[1] == 51 * 32).unwrap();
        for peer in [&mut a, &mut b] {
            let moved = peer
                .mob_position(id, |p| p != birth)
                .await?
                .map(|v| v.div_euclid(32));
            assert_eq!(peer.at(moved[0], moved[1] as u8, moved[2]).id, 9);
        }
        game.stop().await?;
        assert_eq!(pets::native_pets(dir.path(), "Squid")?.len(), 12);
        let game = start(dir.path()).await?;
        let mut c = join(&game, "Diver").await?;
        let m = c.mob().await?;
        assert_eq!(m.kind, 94);
        let [x, y, z] = m.pos.map(|v| v.div_euclid(32));
        assert_eq!(c.at(x, y as u8, z).id, 9);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn three_cottage_residents_respond_to_survival_players_and_resume_after_restart() -> Result<()>
{
    timeout(Duration::from_secs(40), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            environment::supplies(&w, "guest", [66.5, 72., 32.5], &[])?;
            environment::supplies(&w, "witness", [68.5, 72., 32.5], &[])?;
        }
        for visit in 0..2 {
            let game = start(dir.path()).await?;
            let mut a = join(&game, "Guest").await?;
            let mut b = join(&game, "Witness").await?;
            let mut ids = std::collections::BTreeSet::new();
            let mut near = None;
            for _ in 0..3 {
                let v = a.mob().await?;
                assert_eq!((v.kind, v.meta[&16], v.meta[&12]), (120, 0, 0));
                ids.insert(v.id);
                if v.pos[0] < 75 * 32 {
                    near = Some(v.id);
                }
            }
            assert_eq!(ids.len(), 3);
            for _ in 0..3 {
                let v = b.mob().await?;
                assert_eq!((v.kind, v.meta[&16], v.meta[&12]), (120, 0, 0));
                assert!(ids.remove(&v.id));
            }
            if visit == 0 {
                let target = near.expect("nearest cottage");
                // A 1.2.5 villager does not offer a trading window.
                a.use_entity(target).await?;
                for p in [&mut a, &mut b] {
                    p.fence().await?;
                    assert!(p.statuses.is_empty());
                }
                a.attack(target).await?;
                for p in [&mut a, &mut b] {
                    p.status(target, 2).await?;
                }
            }
            game.stop().await?;
            if visit == 0
                && let Some(dest) = std::env::var_os("KOUSAKA_QA_RESIDENT_FIXTURE")
            {
                export_region_fixture(dir.path(), Path::new(&dest))?;
            }
            let mut region = fastanvil::Region::from_stream(std::fs::File::open(
                dir.path().join("region/r.0.0.mca"),
            )?)?;
            let mut health = vec![];
            use fastnbt::Value;
            for x in 2..=6 {
                for z in 0..=4 {
                    let Some(chunk) = region.read_chunk(x, z)? else {
                        continue;
                    };
                    let Value::Compound(root) = fastnbt::from_bytes(&chunk)? else {
                        unreachable!()
                    };
                    let Value::Compound(level) = &root["Level"] else {
                        unreachable!()
                    };
                    assert_eq!(level["KousakaResidents"], Value::Byte(7));
                    let Value::List(entities) = &level["Entities"] else {
                        unreachable!()
                    };
                    for value in entities {
                        if let Value::Compound(m) = value
                            && m["id"] == Value::String("Villager".into())
                        {
                            assert_eq!(m["Profession"], Value::Int(0));
                            health.push(m["Health"].as_i64().unwrap());
                        }
                    }
                }
            }
            health.sort_unstable();
            assert_eq!(health, vec![19, 20, 20]);
        }
        Ok::<_, anyhow::Error>(())
    })
    .await?
}

#[tokio::test]
async fn island_foragers_harvest_below_a_giant_cap_across_chunks() -> Result<()> {
    timeout(Duration::from_secs(60), async {
        let tmp = tempfile::tempdir()?;
        {
            let w = World::open_generated(
                tmp.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            environment::supplies(&w, "scout", [941.5, 65., -26.5], &[])?;
            environment::supplies(&w, "grower", [943.5, 66., -28.5], &[(40, 1, 0)])?;
        }
        for restored in [false, true] {
            let game = start(tmp.path()).await?;
            let mut a = join(&game, "Scout").await?;
            let mut b = join(&game, "Grower").await?;
            for peer in [&mut a, &mut b] {
                peer.fence().await?;
                assert_eq!(peer.biome(943, -27), 14);
                assert_eq!(peer.at(942, 64, -28).id, 3);
                assert_eq!(peer.at(943, 65, -27).id, 110);
                assert_eq!(peer.at(943, 66, -27).id, if restored { 40 } else { 39 });
                let peak = (69..=71).find(|&y| peer.at(942, y, -28).meta == 5).unwrap();
                for y in 65..peak {
                    let stem = peer.at(942, y, -28);
                    assert_eq!((stem.id, stem.meta), (99, 10));
                }
                for (x, m) in [(943, 5), (944, 5), (945, 6)] {
                    let cap = peer.at(x, peak, -28);
                    assert_eq!((cap.id, cap.meta), (99, m));
                }
            }
            if !restored {
                environment::held(&mut b, 0, 40, 0).await?;
                a.dig(943, 66, -27).await?;
                for p in [&mut a, &mut b] {
                    p.expect_change([943, 66, -27], 0, 0).await?;
                }
                assert_eq!(
                    a.spawned_item((39, 1, 0)).await?,
                    b.spawned_item((39, 1, 0)).await?
                );
                b.use_face(943, 65, -27, 1).await?;
                for p in [&mut a, &mut b] {
                    p.expect_change([943, 66, -27], 40, 0).await?;
                }
            }
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn two_smiths_share_supplies_and_smelt_iron_in_a_fresh_village() -> Result<()> {
    timeout(Duration::from_secs(50), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(18),
            )?;
            environment::supplies(&w, "smith", [65.5, 66., 46.5], &[])?;
            environment::supplies(&w, "helper", [64.5, 66., 46.5], &[(15, 1, 0), (263, 1, 0)])?;
        }
        let chest = [65, 66, 45];
        let furnace = [65, 67, 48];
        let game = start(dir.path()).await?;
        let mut a = join(&game, "Smith").await?;
        let mut b = join(&game, "Helper").await?;
        let mut smith = None;
        for peer in [&mut a, &mut b] {
            assert_eq!(peer.at(65, 66, 45).id, 54);
            for x in [67, 68] {
                assert_eq!(peer.at(x, 66, 49).id, 11);
                assert_eq!(peer.at(x, 67, 50).id, 101);
                assert_eq!(peer.at(x, 66, 49).light, 15);
            }
            let mut roles = Vec::new();
            for _ in 0..4 {
                let resident = peer.mob().await?;
                assert_eq!(resident.kind, 120);
                let role = resident.meta[&16];
                roles.push(role);
                if role == 3
                    && let Some(earlier) = smith.replace(resident.id)
                {
                    assert_eq!(resident.id, earlier);
                }
            }
            roles.sort_unstable();
            assert_eq!(roles, [0, 0, 0, 3]);
            let (window, empty) = peer.open_container([65, 68, 48], 2, 3).await?;
            assert_eq!(empty[..3], [None; 3]);
            peer.socket.write_all(&[0x65, window]).await?;
        }
        let (wa, items) = a.open_container(chest, 0, 27).await?;
        let (wb, seen) = b.open_container(chest, 0, 27).await?;
        assert_eq!(items[..27], seen[..27]);
        assert!((3..=8).contains(&items[..27].iter().flatten().count()));
        for &(id, count, damage) in items[..27].iter().flatten() {
            assert!(matches!(id,6|49|257|260|264..=267|297|306..=309));
            assert!(count > 0 && count <= 7 && damage == 0);
        }
        let slot = items[..27].iter().position(Option::is_some).unwrap();
        let taken = items[slot];
        assert_eq!(a.click(wa, slot as i16, 1, taken, false).await?.2, taken);
        assert!(a.click(wa, 54, 2, None, false).await?.0);
        loop {
            b.packet(0x68).await?;
            if b.contents(wb).await?[slot].is_none() {
                break;
            }
        }
        a.socket.write_all(&[0x65, wa]).await?;
        b.socket.write_all(&[0x65, wb]).await?;
        let (wa, _) = a.open_container(furnace, 2, 3).await?;
        let (wb, _) = b.open_container(furnace, 2, 3).await?;
        for (i, item) in [(0, 15), (1, 263)] {
            assert!(
                b.click(wb, 30 + i, 3 + 2 * i, Some((item, 1, 0)), false)
                    .await?
                    .0
            );
            assert!(b.click(wb, i, 4 + 2 * i, None, false).await?.0);
        }
        let ingot = Some((265, 1, 0));
        for (peer, w) in [(&mut a, wa), (&mut b, wb)] {
            peer.expect_change(furnace, 62, 2).await?;
            loop {
                peer.packet(0x68).await?;
                if peer.contents(w).await?[2] == ingot {
                    break;
                }
            }
        }
        game.stop().await?;
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_SMITHY_FIXTURE") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let game = start(dir.path()).await?;
        let mut a = join(&game, "Smith").await?;
        let mut b = join(&game, "Helper").await?;
        assert_eq!(a.hotbar, taken.unwrap().0);
        let (_, after) = a.open_container(chest, 0, 27).await?;
        for i in 0..27 {
            assert_eq!(after[i], if i == slot { None } else { items[i] });
        }
        let (_, output) = b.open_container(furnace, 2, 3).await?;
        assert_eq!(output[..3], [None, None, ingot]);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn island_herds_arrive_with_new_land_and_a_shorn_cow_stays_shorn() -> Result<()> {
    timeout(Duration::from_secs(80), async {
        for enabled in [false, true] {
            let dir = tempfile::tempdir()?;
            {
                let mut w = World::open_generated(
                    dir.path(),
                    Some(Mode::Survival),
                    Generator::Overworld,
                    Some(SEED),
                )?;
                w.save_time(6000)?;
                for name in ["scout", "grower"] {
                    environment::supplies(&w, name, [985.5, 68., -8.5], &[(359, 1, 0)])?;
                }
            }
            let mut cfg: Config = toml::from_str(include_str!("../../server.overworld.toml"))?;
            cfg.world = dir.path().to_owned();
            cfg.view_distance = 2;
            cfg.spawn_monsters = false;
            cfg.spawn_animals = enabled;
            let game = Running::listen(cfg).await?;
            let mut a = join(&game, "Scout").await?;
            let mut b = join(&game, "Grower").await?;
            for peer in [&mut a, &mut b] {
                peer.fence().await?;
                assert_eq!(peer.biome(985, -7), 14);
                assert_eq!(peer.at(985, 67, -7).id, 110);
            }
            if !enabled {
                game.stop().await?;
                assert!(pets::native_pets(dir.path(), "MushroomCow")?.is_empty());
                continue;
            }
            let mut ids = std::collections::BTreeSet::new();
            for peer in [&mut a, &mut b] {
                let mut seen = std::collections::BTreeSet::new();
                while seen.len() < 9 {
                    let m = peer.mob().await?;
                    if m.kind == 94 {
                        continue;
                    }
                    assert_eq!((m.kind, m.meta[&12]), (96, 0));
                    assert!(
                        seen.insert(m.id),
                        "duplicate mooshroom {} at {:?}",
                        m.id,
                        m.pos
                    );
                    eprintln!("island mooshroom {} first seen at {:?}", m.id, m.pos);
                }
                if !ids.is_empty() {
                    assert_eq!(ids, seen);
                }
                ids = seen;
            }
            // Wander can begin while either client is streaming terrain.
            // Equipping the shears also drains movement updates through a fence.
            environment::held(&mut a, 0, 359, 0).await?;
            let mut nearby = Vec::new();
            for id in ids {
                let pos = a.mob_position(id, |_| true).await?;
                let distance = pos
                    .into_iter()
                    .zip(a.pos)
                    .map(|(v, p)| (v as f64 / 32. - p).powi(2))
                    .sum::<f64>();
                nearby.push((distance, id, pos));
            }
            nearby.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (distance, target, _) = nearby[0];
            assert!(
                distance < 36.,
                "no adult in reach from {:?}: {nearby:?}",
                a.pos
            );
            a.use_entity(target).await?;
            let mut cow = None;
            for p in [&mut a, &mut b] {
                let adult = loop {
                    let m = p.mob().await?;
                    if m.kind != 94 {
                        break m;
                    }
                };
                assert_eq!(adult.kind, 92);
                assert_eq!(*cow.get_or_insert(adult.id), adult.id);
                p.wait_destroyed(target).await?;
                for _ in 0..5 {
                    p.spawned_item((40, 1, 0)).await?;
                }
            }
            game.stop().await?;
            assert_eq!(pets::native_pets(dir.path(), "MushroomCow")?.len(), 8);
            assert_eq!(pets::native_pets(dir.path(), "Cow")?.len(), 1);
            let game = start(dir.path()).await?;
            let mut reader = join(&game, "Grower").await?;
            let (mut cows, mut mooshrooms) = (0, 0);
            while cows + mooshrooms < 9 {
                match reader.mob().await?.kind {
                    92 => cows += 1,
                    94 => continue,
                    96 => mooshrooms += 1,
                    other => panic!("unexpected island mob {other}"),
                }
            }
            assert_eq!((cows, mooshrooms), (1, 8));
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn island_and_shore_grass_allow_mooshrooms_on_a_midnight_animal_pass() -> Result<()> {
    timeout(Duration::from_secs(50), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.save_time(18300)?;
            for x in -2..=2 {
                for z in -2..=2 {
                    w.fixture_biome((x, z), if x < 0 { 15 } else { 14 })?;
                }
            }
            let mut edits = Vec::new();
            for x in -32_i32..48 {
                if (8..=11).contains(&x.rem_euclid(16)) {
                    continue;
                }
                for z in -32..48 {
                    edits.push((
                        BlockPos { x, y: 3, z },
                        if x.rem_euclid(16) < 8 { 110 } else { 3 },
                        0,
                    ));
                }
            }
            w.fixture_blocks(&edits)?;
            for name in ["scout", "grower"] {
                environment::supplies(&w, name, [8.5, 4., 8.5], &[])?;
            }
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Scout").await?;
        let mut b = Peer::join(game.addr, "Grower").await?;
        let server = game.state.upgrade().unwrap();
        server.replay_hostile_spawns(7)?;
        server.replay_passive_spawns(7)?;
        drop(server);
        let mut first = None;
        for peer in [&mut a, &mut b] {
            let mut herd = std::collections::BTreeMap::new();
            for _ in 0..4 {
                let m = peer.mob().await?;
                let [x, y, z] = m.pos.map(|v| v.div_euclid(32));
                assert_eq!((m.kind, m.meta[&12], y), (96, 0, 4));
                assert_eq!(peer.biome(x, z), if x < 0 { 15 } else { 14 });
                assert_eq!(peer.at(x, 3, z).id, 2);
                herd.insert(m.id, (x, z));
            }
            let mut sites: Vec<_> = herd.values().copied().collect();
            sites.sort();
            assert_eq!(sites, [(-23, -14), (-23, 23), (-5, -29), (25, 47)]);
            assert_eq!(*first.get_or_insert_with(|| herd.clone()), herd);
        }
        game.stop().await?;
        assert_eq!(pets::native_pets(dir.path(), "MushroomCow")?.len(), 4);
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn visitors_share_a_library_chapel_and_butcher_pen_across_restart() -> Result<()> {
    timeout(Duration::from_secs(50), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(12),
            )?;
            environment::supplies(&w, "reader", [110.5, 93., 159.5], &[])?;
            environment::supplies(&w, "cook", [88.5, 93., 159.5], &[])?;
        }
        for restored in [false, true] {
            let game = start(dir.path()).await?;
            let mut a = join(&game, "Reader").await?;
            let mut b = join(&game, "Cook").await?;
            let mut ids = None;
            for peer in [&mut a, &mut b] {
                let mut roles = std::collections::BTreeMap::new();
                for _ in 0..7 {
                    let resident = peer.mob().await?;
                    assert_eq!((resident.kind, resident.meta[&12]), (120, 0));
                    roles.insert(resident.id, resident.meta[&16]);
                }
                let mut values: Vec<_> = roles.values().copied().collect();
                values.sort_unstable();
                assert_eq!(values, [0, 0, 0, 1, 2, 3, 4]);
                if let Some(other) = ids.replace(roles.clone()) {
                    assert_eq!(other, roles);
                }
                for x in 106..=112 {
                    assert_eq!(peer.at(x, 95, 157).id, 47);
                }
                assert_eq!(peer.at(107, 94, 159).id, 72);
                assert_eq!(peer.at(112, 93, 160).id, 58);
                for y in 93..=101 {
                    let rung = peer.at(96, y, 166);
                    assert_eq!((rung.id, rung.meta), (65, 3));
                }
                assert_eq!(peer.at(96, 93, 159).id, 85);
                assert_eq!(peer.at(89, 93, 157).id, 43);
                assert_eq!(peer.at(90, 93, 159).id, 64);
            }
            let (window, items) = a.open_container([112, 93, 160], 1, 9).await?;
            assert_eq!(items[..10], [None; 10]);
            a.socket.write_all(&[0x65, window]).await?;
            b.use_face(90, 93, 159, 1).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([90, 93, 159], 64, if restored { 2 } else { 6 })
                    .await?;
            }
            if restored {
                a.dig(108, 95, 157).await?;
                tokio::time::sleep(Duration::from_millis(2800)).await;
                a.dig_status(108, 95, 157, 2).await?;
                for peer in [&mut a, &mut b] {
                    peer.expect_change([108, 95, 157], 0, 0).await?;
                }
                let mut books = std::collections::BTreeSet::new();
                for _ in 0..3 {
                    let book = a.spawned_item((340, 1, 0)).await?.0;
                    assert_eq!(b.spawned_item((340, 1, 0)).await?.0, book);
                    assert!(books.insert(book));
                }
            }
            game.stop().await?;
            if !restored && let Some(dest) = std::env::var_os("KOUSAKA_QA_LIBRARY_FIXTURE") {
                export_region_fixture(dir.path(), Path::new(&dest))?;
            }
        }
        Ok::<_, anyhow::Error>(())
    })
    .await?
}

#[tokio::test]
async fn ridge_explorers_dig_at_desert_hills_and_extreme_hills_edges_across_chunks() -> Result<()> {
    timeout(Duration::from_secs(80), async {
        for (x, y, z, low, high) in [(352, 81, -130, 2, 17), (192, 88, -145, 3, 20)] {
            let dir = tempfile::tempdir()?;
            {
                let w = World::open_generated(
                    dir.path(),
                    Some(Mode::Survival),
                    Generator::Overworld,
                    Some(SEED),
                )?;
                let h = if high == 17 { 81. } else { 89. };
                for (name, offset) in [("scout", 1.5), ("miner", 0.5)] {
                    environment::supplies(
                        &w,
                        name,
                        [x as f64 - offset, h, z as f64 + 0.5],
                        &[(277, 1, 0), (278, 1, 0)],
                    )?;
                }
            }
            let game = start(dir.path()).await?;
            let mut a = join(&game, "Scout").await?;
            let mut b = join(&game, "Miner").await?;
            let layers: &[(u16, u16)] = if high == 17 {
                &[(12, 12), (12, 12), (24, 24)]
            } else {
                &[(2, 3)]
            };
            for p in [&mut a, &mut b] {
                p.fence().await?;
                assert_eq!(p.biome(x - 1, z), low);
                assert_eq!(p.biome(x, z), high);
                for (i, (block, _)) in layers.iter().enumerate() {
                    assert_eq!(p.at(x, (y - i as i32) as u8, z).id, *block);
                }
            }
            environment::held(&mut b, 0, 277, 0).await?;
            for (i, &(block, item)) in layers.iter().enumerate() {
                if block == 24 {
                    environment::held(&mut b, 1, 278, 0).await?;
                }
                let pos = [x, y - i as i32, z];
                enchanted_tools::mine(&mut b, pos).await?;
                for p in [&mut a, &mut b] {
                    p.expect_change(pos, 0, 0).await?;
                }
                let drop = (item as i16, 1, 0);
                assert_eq!(a.spawned_item(drop).await?, b.spawned_item(drop).await?);
            }
            game.stop().await?;
            let game = start(dir.path()).await?;
            let mut back = join(&game, "Scout").await?;
            back.fence().await?;
            assert_eq!(back.biome(x, z), high);
            for i in 0..layers.len() {
                assert_eq!(back.at(x, (y - i as i32) as u8, z).id, 0);
            }
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn beach_farmers_plant_cane_using_water_in_the_next_chunk_then_harvest_it_after_restart()
-> Result<()> {
    timeout(Duration::from_secs(70), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            environment::supplies(&w, "grower", [61.5, 64., 134.5], &[(338, 2, 0)])?;
            environment::supplies(&w, "helper", [62.5, 63., 134.5], &[])?;
        }
        for harvest in [false, true] {
            let game = start(dir.path()).await?;
            let mut a = join(&game, "Grower").await?;
            let mut b = join(&game, "Helper").await?;
            for p in [&mut a, &mut b] {
                p.fence().await?;
                assert_eq!(p.biome(63, 134), 16);
                assert_eq!(p.biome(64, 134), 16);
                assert_eq!(p.at(63, 62, 134).id, 12);
                assert_eq!(p.at(64, 62, 134).id, 9);
                assert_eq!(p.at(64, 61, 134).id, 12);
                for y in [63, 64] {
                    assert_eq!(p.at(63, y, 134).id, if harvest { 83 } else { 0 });
                }
            }
            if !harvest {
                environment::held(&mut a, 0, 338, 0).await?;
                for y in [63, 64] {
                    a.use_face(63, y - 1, 134, 1).await?;
                    for p in [&mut a, &mut b] {
                        p.expect_change([63, y.into(), 134], 83, 0).await?;
                    }
                }
            } else {
                assert!(a.initial_inventory[36].is_none());
                b.dig(63, 64, 134).await?;
                for p in [&mut a, &mut b] {
                    p.expect_change([63, 64, 134], 0, 0).await?;
                    assert_eq!(p.at(63, 63, 134).id, 83);
                }
                assert_eq!(
                    a.spawned_item((338, 1, 0)).await?,
                    b.spawned_item((338, 1, 0)).await?
                );
            }
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn miners_wake_a_silverfish_from_natural_stronghold_masonry() -> Result<()> {
    timeout(Duration::from_secs(36), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            for (name, z) in [("miner", -436.5), ("witness", -431.5)] {
                environment::supplies(&w, name, [447.5, 27., z], &[])?;
            }
        }
        let game = start(dir.path()).await?;
        let mut a = join(&game, "Miner").await?;
        let mut b = join(&game, "Witness").await?;
        let host = [445, 27, -434];
        for peer in [&a, &b] {
            let cell = peer.at(445, 27, -434);
            assert_eq!((cell.id, cell.meta), (97, 2));
        }
        enchanted_tools::mine(&mut a, host).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change(host, 0, 0).await?;
        }
        let (m, n) = tokio::try_join!(a.mob(), b.mob())?;
        assert_eq!(
            (m.kind, m.id, m.pos),
            (60, n.id, [445 * 32 + 16, 27 * 32, -434 * 32 + 16])
        );
        game.stop().await?;
        let game = start(dir.path()).await?;
        let mut c = join(&game, "Witness").await?;
        assert_eq!(c.at(445, 27, -434).id, 0);
        assert_eq!(c.mob().await?.kind, 60);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn shaft_delvers_find_a_webbed_cave_spider_cage_and_disable_it() -> Result<()> {
    timeout(Duration::from_secs(45), async {
        let dir = tempfile::tempdir()?;
        let cage = [-112, 37, 88];
        {
            let mut w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            w.view(1, (-7, 5), 2, &Default::default())?;
            for (name, z) in [("miner", 70.5), ("witness", 71.5)] {
                environment::supplies(&w, name, [-102.5, 37., z], &[(278, 1, 0)])?;
            }
            if let Some(dest) = std::env::var_os("KOUSAKA_QA_NEST") {
                export_region_fixture(dir.path(), Path::new(&dest))?;
            }
        }
        let mut cfg: Config = toml::from_str(include_str!("../../server.overworld.toml"))?;
        cfg.world = dir.path().into();
        cfg.view_distance = 2;
        cfg.spawn_animals = false;
        cfg.spawn_monsters = true;
        let g = Running::listen(cfg).await?;
        let mut a = join(&g, "Miner").await?;
        let mut b = join(&g, "Witness").await?;
        for peer in [&a, &b] {
            assert_eq!(peer.cages.get(&cage), Some(&59));
            assert_eq!(peer.at(-113, 37, 87).id, 85);
            for x in [-117, -112, -107] {
                assert_eq!(peer.at(x, 37, 88).id, if x == -112 { 52 } else { 30 });
            }
        }
        // Both have the cage chunk before either crosses the activation radius.
        for z in 72..=88 {
            for peer in [&mut a, &mut b] {
                peer.step([-102.5, 37., z as f64 + 0.5], true).await?;
            }
        }
        async fn witness(peer: &mut Peer, cage: [i32; 3]) -> Result<i32> {
            peer.world_effect(2004, 0, Some(cage)).await?;
            loop {
                let m = peer.mob().await?;
                if m.kind == 59 {
                    return Ok(m.id);
                }
            }
        }
        let (one, two) = tokio::try_join!(witness(&mut a, cage), witness(&mut b, cage))?;
        assert_eq!(one, two);
        for x in (-109..=-104).rev() {
            a.step([x as f64 + 0.5, 37., 88.5], true).await?;
        }
        environment::held(&mut a, 0, 278, 0).await?;
        enchanted_tools::mine(&mut a, cage).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change(cage, 0, 0).await?;
        }
        g.stop().await?;
        let g = start(dir.path()).await?;
        let c = join(&g, "Witness").await?;
        assert_eq!(c.at(-112, 37, 88).id, 0);
        assert!(!c.cages.contains_key(&cage));
        assert_eq!(c.at(-117, 37, 88).id, 30);
        g.stop().await
    })
    .await?
}

#[tokio::test]
async fn river_scouts_place_a_pad_and_cross_an_icy_channel_on_generation_boundaries() -> Result<()>
{
    timeout(Duration::from_secs(85), async {
        for (x, z, biome) in [(-128, -312, 7), (-384, 128, 11)] {
            let dir = tempfile::tempdir()?;
            let cold = biome == 11;
            let item = if cold { 4 } else { 111 };
            {
                let w = World::open_generated(
                    dir.path(),
                    Some(Mode::Survival),
                    Generator::Overworld,
                    Some(SEED),
                )?;
                environment::supplies(
                    &w,
                    "scout",
                    [x as f64 - 2.5, if cold { 64. } else { 63. }, z as f64 + 0.5],
                    &[(item, 1, 0)],
                )?;
                environment::supplies(
                    &w,
                    "guide",
                    [x as f64 - 3.5, if cold { 66. } else { 64. }, z as f64 + 0.5],
                    &[],
                )?;
            }
            let game = start(dir.path()).await?;
            let mut a = join(&game, "Scout").await?;
            let mut b = join(&game, "Guide").await?;
            for p in [&mut a, &mut b] {
                p.fence().await?;
                for dx in -1..=1 {
                    assert_eq!(p.biome(x + dx, z), biome);
                    assert_eq!(p.at(x + dx, 62, z).id, if cold { 79 } else { 9 });
                    assert_eq!(p.at(x + dx, 61, z).id, 9);
                }
                let y = if cold { 56 } else { 59 };
                assert!(matches!(p.at(x, y, z).id, 3 | 12 | 82));
                assert_eq!(p.at(x, y + 1, z).id, 9);
            }
            if cold {
                hike(&mut a, (x + 1, z)).await?;
            }
            environment::held(&mut a, 0, item, 0).await?;
            a.use_face(x, 62, z, 1).await?;
            for p in [&mut a, &mut b] {
                p.expect_change([x, 63, z], item as u8, 0).await?;
            }
            game.stop().await?;
            let game = start(dir.path()).await?;
            let mut reader = join(&game, "Guide").await?;
            reader.fence().await?;
            assert_eq!(reader.biome(x, z), biome);
            assert_eq!(reader.at(x, 63, z).id, item as u16);
            game.stop().await?;
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn frozen_ocean_walkers_open_a_hole_and_mark_it_on_the_far_side_of_a_region() -> Result<()> {
    timeout(Duration::from_secs(65), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            environment::supplies(&w, "walker", [-642.5, 63., -247.5], &[(278, 1, 0)])?;
            environment::supplies(&w, "guide", [-641.5, 63., -247.5], &[(4, 1, 0)])?;
        }
        let game = start(dir.path()).await?;
        let mut a = join(&game, "Walker").await?;
        let mut b = join(&game, "Guide").await?;
        for p in [&mut a, &mut b] {
            p.fence().await?;
            for x in -643..=-638 {
                assert_eq!(p.biome(x, -248), 10);
                assert_eq!(p.at(x, 62, -248).id, 79);
                assert_eq!(p.at(x, 63, -248).id, 0);
                for y in 46..62 {
                    assert_eq!(p.at(x, y, -248).id, 9);
                }
                assert!(matches!(p.at(x, 45, -248).id, 3 | 12 | 82));
            }
        }
        hike(&mut a, (-638, -248)).await?;
        environment::held(&mut a, 0, 278, 0).await?;
        enchanted_tools::mine(&mut a, [-639, 62, -248]).await?;
        for p in [&mut a, &mut b] {
            p.change_at([-639, 62, -248], 8).await?;
            assert!(p.observed_drops(79).await?.is_empty());
        }
        environment::held(&mut b, 0, 4, 0).await?;
        b.use_face(-640, 62, -248, 1).await?;
        for p in [&mut a, &mut b] {
            p.expect_change([-640, 63, -248], 4, 0).await?;
        }
        game.stop().await?;
        let game = start(dir.path()).await?;
        let mut back = join(&game, "Walker").await?;
        back.fence().await?;
        assert_eq!(back.biome(-640, -248), 10);
        assert_eq!(back.at(-640, 63, -248).id, 4);
        assert_eq!(back.at(-640, 62, -248).id, 79);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn marsh_foresters_cut_a_shallow_water_oak_and_shear_the_trailing_vine() -> Result<()> {
    timeout(Duration::from_secs(70), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            environment::supplies(&w, "logger", [-1153.5, 62., -1358.5], &[(279, 1, 0)])?;
            environment::supplies(&w, "picker", [-1154.5, 62., -1357.5], &[(359, 1, 0)])?;
        }
        let game = start(dir.path()).await?;
        let mut a = join(&game, "Logger").await?;
        let mut b = join(&game, "Picker").await?;
        let cut = [-1152, 64, -1359];
        let vine = [-1155, 63, -1356];
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            assert_eq!(peer.biome(-1152, -1359), 6);
            assert_eq!(peer.at(-1152, 61, -1359).id, 3);
            for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                assert_eq!(peer.at(-1152 + dx, 62, -1359 + dz).id, 9);
            }
            for y in 62..=69 {
                let log = peer.at(-1152, y, -1359);
                assert_eq!((log.id, log.meta), (17, 0));
            }
            for (y, count) in [(67, 46), (68, 45), (69, 21), (70, 21)] {
                let mut seen = 0;
                for dx in -3..=3 {
                    for dz in -3..=3 {
                        let leaf = peer.at(-1152 + dx, y, -1359 + dz);
                        if leaf.id == 18 {
                            assert_eq!(leaf.meta & 7, 0);
                            seen += 1;
                        }
                    }
                }
                assert_eq!(seen, count);
            }
            let trail = peer.at(-1155, 63, -1356);
            assert_eq!((trail.id, trail.meta), (106, 8));
        }
        environment::held(&mut b, 0, 359, 0).await?;
        enchanted_tools::mine(&mut b, vine).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change(vine, 0, 0).await?;
        }
        assert_eq!(
            a.spawned_item((106, 1, 0)).await?,
            b.spawned_item((106, 1, 0)).await?
        );
        environment::held(&mut a, 0, 279, 0).await?;
        enchanted_tools::mine(&mut a, cut).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change(cut, 0, 0).await?;
        }
        assert_eq!(
            a.spawned_item((17, 1, 0)).await?,
            b.spawned_item((17, 1, 0)).await?
        );
        game.stop().await?;
        let game = start(dir.path()).await?;
        let mut c = join(&game, "Logger").await?;
        c.fence().await?;
        assert_eq!(c.at(-1152, 64, -1359).id, 0);
        assert_eq!(c.at(-1152, 62, -1359).id, 17);
        assert_eq!(c.at(-1153, 70, -1359).id, 18);
        assert_eq!(c.at(-1155, 64, -1356).id, 106);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn marsh_potters_recover_clay_above_dirt_and_revisit_the_submerged_site() -> Result<()> {
    timeout(Duration::from_secs(60), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            environment::supplies(&w, "potter", [511.5, 62., 229.5], &[(277, 1, 0)])?;
            environment::supplies(&w, "watcher", [510.5, 62., 229.5], &[])?;
        }
        let game = start(dir.path()).await?;
        let mut a = join(&game, "Potter").await?;
        let mut b = join(&game, "Watcher").await?;
        for peer in [&mut a, &mut b] {
            peer.fence().await?;
            assert_eq!(peer.biome(513, 229), 6);
            assert_eq!(peer.at(513, 60, 229).id, 82);
            assert_eq!(peer.at(513, 59, 229).id, 3);
            assert_eq!(peer.at(513, 61, 229).id, 9);
        }
        environment::held(&mut a, 0, 277, 0).await?;
        enchanted_tools::mine(&mut a, [513, 60, 229]).await?;
        let mut sets = Vec::new();
        for p in [&mut a, &mut b] {
            p.expect_change([513, 60, 229], 0, 0).await?;
            let mut ids = std::collections::BTreeSet::new();
            for _ in 0..4 {
                assert!(ids.insert(p.spawned_item((337, 1, 0)).await?.0));
            }
            sets.push(ids);
            p.expect_change([513, 60, 229], 8, 8).await?;
        }
        assert_eq!(sets[0], sets[1]);
        game.stop().await?;
        let game = start(dir.path()).await?;
        let mut c = join(&game, "Watcher").await?;
        c.fence().await?;
        assert!(matches!(c.at(513, 60, 229).id, 8 | 9));
        assert_eq!(c.at(513, 59, 229).id, 3);
        game.stop().await
    })
    .await?
}

async fn gather_spring(lava: bool) -> Result<()> {
    timeout(Duration::from_secs(85), async {
        let (x, y, z, floor, pitch, id, depth, filled) = if lava {
            (-8, 15, 98, 14., 0f32, 11, 2, 327)
        } else {
            (249, 20, 58, 17., -25., 9, 1, 326)
        };
        let dir = tempfile::tempdir()?;
        let origin = [f64::from(x) + 0.5, floor, f64::from(z) + 4.5];
        {
            let mut w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            if let Some(dest) = std::env::var_os("KOUSAKA_QA_SPRINGS") {
                let center = (i32::div_euclid(x, 16), i32::div_euclid(z, 16));
                w.view(1, center, 2, &Default::default())?;
                let out = Path::new(&dest).join(if lava { "lava" } else { "water" });
                export_region_fixture(dir.path(), &out)?;
            }
            environment::supplies(&w, "dipper", origin, &[(325, 1, 0)])?;
            environment::supplies(&w, "watcher", [origin[0] + 2., floor, origin[2]], &[])?;
        }
        let game = start(dir.path()).await?;
        let mut a = join(&game, "Dipper").await?;
        let mut b = join(&game, "Watcher").await?;
        for p in [&mut a, &mut b] {
            p.fence().await?;
            let source = p.at(x, y, z);
            let mouth = p.at(x, y, z + 1);
            assert_eq!((source.id, source.meta), (id, 0));
            assert_eq!((mouth.id, mouth.meta), (id, depth));
            if lava {
                assert_eq!(mouth.light, 15);
                assert_eq!(p.at(0, 15, 100).light, 7);
            }
        }
        environment::held(&mut a, 0, 325, 0).await?;
        let mut look = vec![0x0c];
        look.extend(180f32.to_be_bytes());
        look.extend(pitch.to_be_bytes());
        look.push(1);
        a.socket.write_all(&look).await?;
        if lava {
            game.state.upgrade().unwrap().seed_lava(6);
        }
        a.use_face(-1, 255, -1, 255).await?;
        for p in [&mut a, &mut b] {
            p.expect_change([x, y.into(), z], 0, 0).await?;
            p.expect_change([x, y.into(), z + 1], 0, 0).await?;
        }
        game.stop().await?;
        {
            let w = World::open(dir.path())?;
            assert_eq!(
                w.player("dipper")?.unwrap().1.slots[36],
                Some(Item::new(filled, 1, 0))
            );
        }
        let game = start(dir.path()).await?;
        let mut c = join(&game, "Watcher").await?;
        c.fence().await?;
        assert_eq!(c.at(x, y, z).id, 0);
        assert_eq!(c.at(x, y, z + 1).id, 0);
        let tip = if lava { [-12, 13, 101] } else { [246, 16, 59] };
        if lava {
            // Target the saved stream for extra random updates, keeping
            // scheduled ticks and the surrounding terrain on live time.
            let mut cells = vec![];
            for x in -15..=-1 {
                for z in 92..=106 {
                    for y in 10..=15 {
                        cells.push(BlockPos { x, y, z });
                    }
                }
            }
            for _ in 0..60 {
                if c.at(tip[0], tip[1] as u8, tip[2]).id == 0 {
                    break;
                }
                game.state.upgrade().unwrap().replay_lava(&cells)?;
                tokio::time::sleep(Duration::from_millis(500)).await;
                c.fence().await?;
            }
        }
        if c.at(tip[0], tip[1] as u8, tip[2]).id != 0 {
            c.expect_change(tip, 0, 0).await?;
        }
        game.stop().await
    })
    .await?
}
#[tokio::test]
async fn two_cavers_gather_a_wall_spring_and_see_the_stream_drain() -> Result<()> {
    gather_spring(false).await
}
#[tokio::test]
async fn two_cavers_scoop_a_lava_spring_lighting_the_next_cell() -> Result<()> {
    gather_spring(true).await
}

async fn collect_pond(lava: bool) -> Result<()> {
    timeout(Duration::from_secs(65), async {
        let (x, y, z, id, area, bucket) = if lava {
            (-141i32, 97u8, 184i32, 11, 82, 327)
        } else {
            (-221, 30, 120, 9, 59, 326)
        };
        let dir = tempfile::tempdir()?;
        let origin = [f64::from(x) + 0.5, f64::from(y) + 1., f64::from(z) + 0.5];
        {
            let mut w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(SEED),
            )?;
            if let Some(dest) = std::env::var_os("KOUSAKA_QA_PONDS") {
                w.view(
                    1,
                    (x.div_euclid(16), z.div_euclid(16)),
                    2,
                    &Default::default(),
                )?;
                export_region_fixture(
                    dir.path(),
                    &Path::new(&dest).join(if lava { "lava" } else { "water" }),
                )?;
            }
            environment::supplies(&w, "dipper", origin, &[(325, 1, 0)])?;
            environment::supplies(&w, "watcher", [origin[0], origin[1], origin[2] - 2.], &[])?;
        }
        let game = start(dir.path()).await?;
        let mut a = join(&game, "Dipper").await?;
        let mut b = join(&game, "Watcher").await?;
        for p in [&mut a, &mut b] {
            p.fence().await?;
            let mut count = 0;
            for i in 0..16 {
                for k in 0..16 {
                    let v = p.at(x.div_euclid(16) * 16 + i, y, z.div_euclid(16) * 16 + k);
                    if v.id == id {
                        assert_eq!(v.meta, 0);
                        count += 1;
                    }
                }
            }
            assert_eq!(count, area);
            let at = p.at(x + 1, y, z);
            assert_eq!(at.id, id);
            assert_eq!(at.light, if lava { 15 } else { 0 });
            assert_eq!(p.at(x + 1, y + 1, z).id, 0);
            assert_eq!(p.at(x + 1, y - 1, z).id, 1);
        }
        environment::aim_bucket(&mut a, 58., 325).await?;
        let hit = [x + 1, y.into(), z];
        for p in [&mut a, &mut b] {
            p.expect_change(hit, 0, 0).await?;
            p.expect_change(hit, if lava { 10 } else { 8 }, if lava { 2 } else { 1 })
                .await?;
            if !lava {
                p.expect_change(hit, 8, 0).await?;
            }
            p.expect_change(hit, id as u8, if lava { 2 } else { 0 })
                .await?;
        }
        game.stop().await?;
        let game = start(dir.path()).await?;
        let mut c = join(&game, "Dipper").await?;
        c.fence().await?;
        assert_eq!(c.initial_inventory[36], Some((bucket, 1, 0)));
        let surface = c.at(x + 1, y, z);
        assert_eq!(surface.id, id);
        assert_eq!(surface.meta, if lava { 2 } else { 0 });
        assert_eq!(c.at(x + 2, y, z).meta, 0);
        game.stop().await
    })
    .await?
}
#[tokio::test]
async fn pond_water_restores_a_source_when_miners_fill_a_bucket() -> Result<()> {
    collect_pond(false).await
}
#[tokio::test]
async fn pond_lava_remains_a_flow_after_a_bucket_is_taken() -> Result<()> {
    collect_pond(true).await
}
