//! Protocol-29 players exploring the public Overworld seed in disposable native saves.
use super::*;
use crate::{
    config::{Generator, Mode},
    inventory::{Item, PlayerState},
    play::Pose,
    world::{BlockPos, World},
};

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
                1..=5 | 12 | 13 | 17 | 18 | 24 | 53 | 60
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
            assert_eq!(p.at(72, 71, 42).id, 9); // water inside the well
            assert_eq!(p.at(63, 71, 45).id, 9); // irrigation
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
        // Reopen with the ordinary flat defaults and a different creation seed.
        // The on-disk generator and player locations must win.
        let mut cfg: Config = toml::from_str(include_str!("../../server.example.toml"))?;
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
