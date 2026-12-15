//! Two protocol-29 players fight the generated dragon and use the resulting exit.
use super::*;
use crate::{
    config::Mode,
    inventory::{Item, PlayerState},
    play::Pose,
    world::{Dimension, World},
};

fn explorers(dir: &Path, locs: [(&str, [f64; 3]); 2]) -> Result<()> {
    let w = World::open_mode(dir, Some(Mode::Creative))?;
    for (name, pos) in locs {
        let mut inv = PlayerState::empty();
        inv.dimension = Dimension::End;
        inv.slots[36] = Some(Item::new(276, 1, 0));
        w.save_player(name, &Pose { pos, look: [0.; 2] }, &inv)?;
    }
    Ok(())
}

pub(super) async fn fly_to(peer: &mut Peer, dest: [f64; 3]) -> Result<()> {
    let start = peer.pos;
    let steps = start
        .iter()
        .zip(dest)
        .map(|(a, b)| ((a - b).abs() / 10.).ceil() as usize)
        .max()
        .unwrap()
        .max(1);
    for i in 1..=steps {
        peer.travel(
            std::array::from_fn(|n| start[n] + (dest[n] - start[n]) * i as f64 / steps as f64),
            true,
        )
        .await?;
    }
    Ok(())
}

#[tokio::test]
async fn two_fliers_fight_the_generated_dragon_restart_during_its_ascent_and_exit() -> Result<()> {
    timeout(Duration::from_secs(90), async {
        let dir = tempfile::tempdir()?;
        explorers(
            dir.path(),
            [("pilot", [2.5, 128., 3.5]), ("wing", [3.5, 128., 4.5])],
        )?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join_dimension(game.addr, "Pilot", "default", 1).await?;
        let mut b = Peer::join_dimension(game.addr, "Wing", "default", 1).await?;
        let boss = a.mob().await?;
        assert_eq!((boss.kind, boss.meta[&16]), (63, 200));
        assert_eq!(b.mob().await?.id, boss.id);
        let id = boss.id;
        let mut last = boss.pos;
        for round in 0..65 {
            a.fence().await?;
            b.fence().await?;
            if a.fields.get(&id).and_then(|m| m.get(&16)) == Some(&0) {
                break;
            }
            let pos = a.movement.get(&id).copied().unwrap_or(boss.pos);
            last = pos;
            let [x, y, z] = pos.map(|n| f64::from(n) / 32.);
            for (p, dx) in [(&mut a, 0.), (&mut b, 0.5)] {
                fly_to(p, [x + dx, y + 1., z]).await?;
            }
            let attacker = if round % 2 == 0 { &mut a } else { &mut b };
            attacker.attack(id + if round == 0 { 2 } else { 1 }).await?;
            tokio::time::sleep(Duration::from_millis(545)).await;
        }
        for peer in [&mut a, &mut b] {
            peer.field(id, 16, 0).await?;
        }
        let ascent = a.mob_position(id, |p| p[1] > last[1] + 5).await?;
        b.mob_position(id, |p| p[1] > last[1] + 5).await?;
        game.stop().await?;
        if let Some(dest) = std::env::var_os("KOUSAKA_EXPORT_DYING_DRAGON") {
            eprintln!("Dying dragon fixed position {ascent:?}");
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }

        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join_dimension(game.addr, "Pilot", "default", 1).await?;
        let mut b = Peer::join_dimension(game.addr, "Wing", "default", 1).await?;
        let dying = a.mob().await?;
        assert_eq!((dying.kind, dying.meta[&16]), (63, 0));
        assert_eq!(b.mob().await?.id, dying.id);
        assert!(dying.pos[1] >= ascent[1]);
        let x = dying.pos[0].div_euclid(32);
        let z = dying.pos[2].div_euclid(32);
        for p in [&mut a, &mut b] {
            p.wait_destroyed(dying.id).await?;
            p.fence().await?;
            assert_eq!(p.at(x, 68, z).id, 122);
            assert_eq!(p.at(x + 1, 66, z).id, 50);
            let mut tiles = 0;
            for dx in -3..=3 {
                for dz in -3..=3 {
                    tiles += usize::from(p.at(x + dx, 64, z + dz).id == 119);
                }
            }
            assert_eq!(tiles, 20);
        }
        fly_to(&mut a, [f64::from(x) + 1.5, 65.5, f64::from(z) + 0.5]).await?;
        a.step([f64::from(x) + 1.5, 64.2, f64::from(z) + 0.5], false)
            .await?;
        a.packet(0x46).await?;
        assert_eq!(a.socket.read_u16().await?, 0x0400);
        let mut finish = vec![9, 0, 0, 0, 1, 1, 1, 1, 0];
        utf(&mut finish, "default");
        a.socket.write_all(&finish).await?;
        a.arrive(0, "flat").await?;
        b.fence().await?;
        assert_eq!(b.at(x, 68, z).id, 122);
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let a = Peer::join(game.addr, "Pilot").await?;
        assert!(!a.flying);
        assert_eq!(a.hotbar, 276);
        let b = Peer::join_dimension(game.addr, "Wing", "default", 1).await?;
        assert_eq!(b.at(x, 68, z).id, 122);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn two_players_watch_an_injured_dragon_heal_and_break_its_crystal() -> Result<()> {
    timeout(Duration::from_secs(30), async {
        let dir = tempfile::tempdir()?;
        explorers(
            dir.path(),
            [
                ("breaker", [-4.5, 90., 37.5]),
                ("watcher", [-3.5, 90., 37.5]),
            ],
        )?;
        {
            let mut end = World::open_end(dir.path(), Some(Mode::Creative))?;
            end.fixture_blocks(&[(crate::world::BlockPos { x: 2, y: 74, z: 3 }, 20, 0)])?;
        }
        // Stage a wounded native dragon in its own generated column on this disposable save.
        stage_boss(dir.path(), [0.5, 90., 15.5], 150, 0)?;

        let game = Running::settings(dir.path(), &[], Some(Mode::Creative), 3, false).await?;
        let mut a = Peer::join_dimension(game.addr, "Breaker", "default", 1).await?;
        let mut b = Peer::join_dimension(game.addr, "Watcher", "default", 1).await?;
        let boss = a.mob().await?;
        assert_eq!(boss.kind, 63);
        assert_eq!(b.mob().await?.id, boss.id);
        let fixed = [-176, 2848, 1200];
        let c = a.object_at(51, fixed).await?;
        assert_eq!(b.object_at(51, fixed).await?.id, c.id);
        for p in [&mut a, &mut b] {
            if p.fields
                .get(&boss.id)
                .and_then(|v| v.get(&16))
                .is_none_or(|v| *v <= 150)
            {
                p.field_matches(boss.id, 16, |hp| hp > 150).await?;
            }
        }
        a.attack(c.id).await?;
        for p in [&mut a, &mut b] {
            p.wait_destroyed(c.id).await?;
            p.field_matches(boss.id, 16, |hp| (130..150).contains(&hp))
                .await?;
        }
        game.stop().await
    })
    .await?
}

fn stage_boss(dir: &Path, pos: [f64; 3], hp: i16, age: i16) -> Result<()> {
    use fastnbt::Value;
    let f = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(dir.join("DIM1/region/r.0.0.mca"))?;
    let mut reg = fastanvil::Region::from_stream(f)?;
    let mut n: Value = fastnbt::from_bytes(&reg.read_chunk(0, 0)?.unwrap())?;
    let Value::Compound(root) = &mut n else {
        unreachable!()
    };
    let Some(Value::Compound(level)) = root.get_mut("Level") else {
        unreachable!()
    };
    let Some(Value::List(entities)) = level.get_mut("Entities") else {
        unreachable!()
    };
    let tag = entities
        .iter_mut()
        .find_map(|v| match v {
            Value::Compound(t) if t.get("id") == Some(&Value::String("EnderDragon".into())) => {
                Some(t)
            }
            _ => None,
        })
        .unwrap();
    tag.insert("Pos".into(), Value::List(pos.map(Value::Double).to_vec()));
    tag.insert("Health".into(), Value::Short(hp));
    tag.insert("DeathTime".into(), Value::Short(age));
    reg.write_chunk(0, 0, &fastnbt::to_bytes(&n)?)?;
    Ok(())
}

#[tokio::test]
async fn restart_during_dragon_xp_payout_then_share_the_reward() -> Result<()> {
    timeout(Duration::from_secs(55), async {
        let dir = tempfile::tempdir()?;
        explorers(
            dir.path(),
            [
                ("collector", [23.5, 82., 8.5]),
                ("witness", [24.5, 82., 8.5]),
            ],
        )?;
        {
            let mut end = World::open_end(dir.path(), Some(Mode::Creative))?;
            end.fixture_blocks(&[(crate::world::BlockPos { x: 2, y: 74, z: 3 }, 20, 0)])?;
        }
        stage_boss(dir.path(), [8.5, 80., 8.5], 0, 147)?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join_dimension(game.addr, "Collector", "default", 1).await?;
        let mut b = Peer::join_dimension(game.addr, "Witness", "default", 1).await?;
        for p in [&mut a, &mut b] {
            while p.orbs.len() < 4 {
                p.packet(0x1a).await?;
                p.read_orb().await?;
            }
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join_dimension(game.addr, "Collector", "default", 1).await?;
        let mut b = Peer::join_dimension(game.addr, "Witness", "default", 1).await?;
        for p in [&mut a, &mut b] {
            while p.orbs.len() < 48 {
                p.packet(0x1a).await?;
                p.read_orb().await?;
            }
            p.fence().await?;
            assert_eq!(p.orbs.len(), 48);
            assert_eq!(
                p.orbs.values().map(|(_, v)| i32::from(*v)).sum::<i32>(),
                20000
            );
        }
        assert_eq!(
            a.orbs.keys().collect::<std::collections::HashSet<_>>(),
            b.orbs.keys().collect()
        );
        for (p, dx) in [(&mut a, 3.), (&mut b, -3.)] {
            fly_to(p, [8.5 + dx, 66.5, 8.5]).await?;
            p.packet(0x2b).await?;
            p.read_xp().await?;
            assert!(p.experience.unwrap().2 > 0);
        }
        game.stop().await?;
        let root = World::open(dir.path())?;
        let total = ["collector", "witness"]
            .iter()
            .map(|n| root.player(n).unwrap().unwrap().1.life.xp.total)
            .sum::<i32>();
        assert!(total > 0 && total <= 20000);
        let mut remaining = 0;
        for file in std::fs::read_dir(dir.path().join("DIM1/region"))? {
            let mut region = fastanvil::Region::from_stream(std::fs::File::open(file?.path())?)?;
            for chunk in region.iter() {
                let chunk = chunk?;
                let val: fastnbt::Value = fastnbt::from_bytes(&chunk.data)?;
                if let fastnbt::Value::Compound(r) = val
                    && let Some(fastnbt::Value::Compound(l)) = r.get("Level")
                    && let Some(fastnbt::Value::List(entities)) = l.get("Entities")
                {
                    for e in entities {
                        if let fastnbt::Value::Compound(t) = e
                            && matches!(t.get("id"),Some(fastnbt::Value::String(s)) if s=="XPOrb")
                        {
                            remaining += t["Value"].as_i64().unwrap();
                        }
                    }
                }
            }
        }
        assert_eq!(i64::from(total) + remaining, 20000);
        Ok(())
    })
    .await?
}

const CHAMBER: [u8; 9] = [1, 5, 7, 20, 41, 49, 89, 98, 121];
const ADDITIONAL: [u8; 21] = [
    2, 3, 4, 12, 13, 14, 15, 16, 17, 19, 21, 22, 24, 42, 45, 47, 48, 57, 80, 87, 112,
];
fn flight_sample(dir: &Path, materials: &[u8]) -> Result<()> {
    explorers(
        dir,
        [("pilot", [9.5, 129., 19.5]), ("wing", [6.5, 129., 19.5])],
    )?;
    {
        let mut end = World::open_end(dir, Some(Mode::Creative))?;
        let mut blocks = vec![];
        for x in 3..=13 {
            for y in 125..=134 {
                for z in 3..=13 {
                    let id = materials[(x + 3 * z + 5 * y) as usize % materials.len()];
                    blocks.push((environment::p(x, y as u8, z), id, 0));
                }
            }
        }
        end.fixture_blocks(&blocks)?;
    }
    stage_boss(dir, [8.5, 128., 8.5], 200, 0)?;
    Ok(())
}

fn check_chamber(
    peer: &Peer,
    enabled: bool,
    palette: &[u8],
) -> std::collections::BTreeSet<[i32; 3]> {
    let mut gone = std::collections::BTreeSet::new();
    let mut materials = std::collections::BTreeSet::new();
    for x in 3..=13 {
        for y in 125..=134 {
            for z in 3..=13 {
                let id = palette[(x + 3 * z + 5 * y) as usize % palette.len()];
                let cell = peer.at(x, y as u8, z);
                if cell.id == 0 {
                    assert!(enabled && !matches!(id, 7 | 49 | 121));
                    gone.insert([x, y, z]);
                    materials.insert(id);
                } else if !(id == 2 && cell.id == 3 || enabled && matches!(cell.id, 12 | 13)) {
                    assert_eq!(cell.id, u16::from(id));
                }
                assert!(!peer.saw_drop(id.into()));
            }
        }
    }
    if enabled {
        assert_eq!(
            materials,
            palette
                .iter()
                .copied()
                .filter(|id| !matches!(id, 7 | 49 | 121))
                .collect()
        );
    }
    gone
}
#[tokio::test]
async fn dragon_flight_clears_ordinary_materials_but_spares_native_end_blocks() -> Result<()> {
    timeout(Duration::from_secs(60), async {
        for (enabled, name, palette) in [
            (false, "", CHAMBER.as_slice()),
            (true, "dragon-wall", CHAMBER.as_slice()),
            (true, "dragon-more", ADDITIONAL.as_slice()),
        ] {
            let dir = tempfile::tempdir()?;
            flight_sample(dir.path(), palette)?;
            if enabled && let Some(dest) = std::env::var_os("KOUSAKA_QA_FLIGHT") {
                export_region_fixture(dir.path(), &Path::new(&dest).join(name))?;
            }
            let mut cfg: Config = toml::from_str(include_str!("../../server.example.toml"))?;
            cfg.world = dir.path().to_owned();
            cfg.view_distance = 2;
            cfg.dragon_blocks = enabled;
            cfg.spawn_monsters = false;
            cfg.spawn_animals = false;
            let g = Running::listen(cfg).await?;
            let mut a = Peer::join_dimension(g.addr, "Pilot", "default", 1).await?;
            let mut b = Peer::join_dimension(g.addr, "Wing", "default", 1).await?;
            let m = a.mob().await?;
            assert_eq!(m.kind, 63);
            assert_eq!(m.id, b.mob().await?.id);
            tokio::time::sleep(Duration::from_secs(2)).await;
            tokio::try_join!(a.fence(), b.fence())?;
            let gone = check_chamber(&a, enabled, palette);
            assert_eq!(gone, check_chamber(&b, enabled, palette));
            g.stop().await?;
            let g = Running::start(dir.path()).await?;
            let c = Peer::join_dimension(g.addr, "Wing", "default", 1).await?;
            assert_eq!(gone, check_chamber(&c, enabled, palette));
            g.stop().await?;
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn two_survivors_share_a_dragon_pass() -> Result<()> {
    timeout(Duration::from_secs(25), async {
        let dir = tempfile::tempdir()?;
        let overworld = World::open_mode(dir.path(), Some(Mode::Survival))?;
        for (name, x) in [("pilot", 8.), ("wing", 9.)] {
            let mut inv = PlayerState::empty();
            inv.dimension = Dimension::End;
            overworld.save_player(
                name,
                &Pose {
                    pos: [x, 80., -56.5],
                    look: [0.; 2],
                },
                &inv,
            )?;
        }
        drop(overworld);
        {
            let mut end = World::open_end(dir.path(), Some(Mode::Survival))?;
            let mut blocks = vec![];
            for x in 0..16 {
                for z in 0..16 {
                    blocks.push((environment::p(x, 79, z), 121, 0));
                    blocks.push((environment::p(x, 79, z - 64), 121, 0));
                }
            }
            end.fixture_blocks(&blocks)?;
        }
        stage_boss(dir.path(), [8.5, 128., 8.5], 200, 0)?;
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_CONTACT") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        stage_boss(dir.path(), [8.5, 80., 8.5], 200, 0)?;
        let mut cfg: Config = toml::from_str(include_str!("../../server.example.toml"))?;
        cfg.world = dir.path().to_owned();
        cfg.view_distance = 5;
        cfg.game_mode = Some(Mode::Survival);
        cfg.spawn_monsters = false;
        cfg.spawn_animals = false;
        let g = Running::listen(cfg).await?;
        let (mut a, mut b) = tokio::try_join!(
            Peer::join_dimension(g.addr, "Pilot", "default", 1),
            Peer::join_dimension(g.addr, "Wing", "default", 1)
        )?;
        let m = a.mob().await?;
        assert_eq!(m.kind, 63);
        assert_eq!(m.id, b.mob().await?.id);
        let (pilot, wing) = (a.entity, b.entity);
        tokio::try_join!(a.status(wing, 2), b.status(pilot, 2))?;
        tokio::try_join!(a.fence(), b.fence())?;
        for p in [&a, &b] {
            assert_eq!(
                p.vitals.unwrap().0,
                10,
                "motion {:?}, look {:?}, status {:?}",
                p.movement.get(&m.id),
                p.looks.get(&m.id),
                p.statuses
            );
            assert!(p.statuses.contains(&(p.entity, 2)));
            assert!(p.movement[&m.id][2] > -56 * 32);
            assert!(p.looks[&m.id][0].wrapping_add(4) < 9);
        }
        g.stop().await?;
        Ok(())
    })
    .await?
}
