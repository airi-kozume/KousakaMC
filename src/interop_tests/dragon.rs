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

async fn fly_to(peer: &mut Peer, dest: [f64; 3]) -> Result<()> {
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
        assert_eq!(a.hotbar, 276);
        let b = Peer::join_dimension(game.addr, "Wing", "default", 1).await?;
        assert_eq!(b.at(x, 68, z).id, 122);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn two_players_watch_an_injured_dragon_heal_and_break_its_crystal() -> Result<()> {
    use fastnbt::Value;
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
        let f = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(dir.path().join("DIM1/region/r.0.0.mca"))?;
        let mut reg = fastanvil::Region::from_stream(f)?;
        let mut n: Value = fastnbt::from_bytes(&reg.read_chunk(0, 0)?.unwrap())?;
        let Value::Compound(root) = &mut n else {
            unreachable!()
        };
        let Some(Value::Compound(level)) = root.get_mut("Level") else {
            unreachable!()
        };
        let Some(Value::List(es)) = level.get_mut("Entities") else {
            unreachable!()
        };
        let t = es
            .iter_mut()
            .find_map(|e| match e {
                Value::Compound(t) if t.get("id") == Some(&Value::String("EnderDragon".into())) => {
                    Some(t)
                }
                _ => None,
            })
            .unwrap();
        t.insert("Health".into(), Value::Short(150));
        t.insert(
            "Pos".into(),
            Value::List([0.5, 90., 15.5].map(Value::Double).to_vec()),
        );
        reg.write_chunk(0, 0, &fastnbt::to_bytes(&n)?)?;
        drop(reg);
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
