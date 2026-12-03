//! Two protocol 29 archers draw real bows, share impacts, and recover embedded arrows.
use super::*;
use crate::{
    config::Mode,
    inventory::{Item, PlayerState},
    play::Pose,
    world::{Dimension, World},
};

pub(super) async fn draw(p: &mut Peer, pitch: f32, ms: u64) -> Result<()> {
    let mut look = vec![12];
    look.extend(0f32.to_be_bytes());
    look.extend(pitch.to_be_bytes());
    look.push(1);
    p.socket.write_all(&look).await?;
    p.hotbar = 261;
    p.use_face(-1, 255, -1, 255).await?;
    p.fence().await?;
    tokio::time::sleep(Duration::from_millis(ms)).await;
    p.dig_status(0, 0, 0, 5).await
}

#[tokio::test]
async fn two_archers_compare_partial_and_full_draws_and_exhaust_the_quiver() -> Result<()> {
    timeout(Duration::from_secs(26), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            environment::supplies(&w, "shooter", [8.5, 4., 5.5], &[(261, 1, 0), (262, 2, 0)])?;
            environment::supplies(&w, "target", [8.5, 4., 8.5], &[])?;
        }
        let server = Running::start(dir.path()).await?;
        let mut a = Peer::join(server.addr, "Shooter").await?;
        let mut b = Peer::join(server.addr, "Target").await?;
        draw(&mut a, 0., 0).await?;
        a.packet(0x68).await?;
        let slots = a.contents(0).await?;
        assert_eq!(slots[37], Some((262, 2, 0)));
        b.fence().await?;
        assert!(!b.objects.iter().any(|o| o.kind == 60));
        a.use_face(-1, 255, -1, 255).await?;
        b.field(a.entity, 0, 16).await?;
        let mut late = Peer::join(server.addr, "Spectator").await?;
        late.field(a.entity, 0, 16).await?;
        a.socket.write_all(&[0x10, 0, 1]).await?;
        a.dig_status(0, 0, 0, 5).await?;
        b.field(a.entity, 0, 0).await?;
        late.field(a.entity, 0, 0).await?;
        late.travel([17.5, 4., 12.5], false).await?;
        a.socket.write_all(&[0x10, 0, 0]).await?;
        b.fence().await?;
        assert!(!b.objects.iter().any(|o| o.kind == 60));
        tokio::time::sleep(Duration::from_millis(3050)).await;
        draw(&mut a, 0., 355).await?;
        let shot = a.object(60, a.entity).await?;
        assert_eq!(b.object(60, a.entity).await?, shot);
        eprintln!("Both players saw short shot {shot:?}");
        assert!((5400..10000).contains(&shot.motion.unwrap()[2]));
        assert_eq!(b.health().await?.0, 18);
        a.status(b.entity, 2).await?;
        a.wait_destroyed(shot.id).await?;
        b.wait_destroyed(shot.id).await?;
        a.objects.clear();
        b.objects.clear();
        draw(&mut a, 0., 1050).await?;
        let shot = a.object(60, a.entity).await?;
        assert_eq!(b.object(60, a.entity).await?, shot);
        assert!(shot.motion.unwrap()[2] > 22500);
        let health = b.health().await?.0;
        assert!((7..=12).contains(&health), "full draw left {health} health");
        a.status(b.entity, 2).await?;
        a.objects.clear();
        b.objects.clear();
        draw(&mut a, 0., 1050).await?;
        b.fence().await?;
        assert!(!b.objects.iter().any(|o| o.kind == 60));
        server.stop().await?;
        let server = Running::start(dir.path()).await?;
        let mut a = Peer::join(server.addr, "Shooter").await?;
        a.fence().await?;
        server.stop().await?;
        let w = World::open(dir.path())?;
        let inv = w.player("shooter")?.unwrap().1;
        assert_eq!(inv.slots[36], Some(Item::new(261, 1, 2)));
        assert_eq!(inv.slots[37], None);
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn shooting_across_a_region_and_recovering_an_arrow_after_restart() -> Result<()> {
    timeout(Duration::from_secs(32), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            let mut wall = vec![];
            for x in 7..=9 {
                for y in 4..=7 {
                    wall.push((environment::p(x, y, 516), 4, 0));
                }
            }
            w.fixture_blocks(&wall)?;
            environment::supplies(&w, "bowyer", [8.5, 4., 503.5], &[(261, 1, 0), (262, 1, 0)])?;
            environment::supplies(&w, "retriever", [14.5, 4., 514.5], &[])?;
        }
        let server = Running::start(dir.path()).await?;
        let mut a = Peer::join(server.addr, "Bowyer").await?;
        let mut b = Peer::join(server.addr, "Retriever").await?;
        draw(&mut a, -3., 1050).await?;
        let shot = a.object(60, a.entity).await?;
        assert_eq!(b.object(60, a.entity).await?, shot);
        for p in [&mut a, &mut b] {
            p.mob_position(shot.id, |pos| pos[2] >= 516 * 32 - 2)
                .await?;
        }
        server.stop().await?;
        if let Some(dst) = std::env::var_os("KOUSAKA_EXPORT_EMBEDDED_ARROW") {
            export_region_fixture(dir.path(), Path::new(&dst))?;
        }
        let server = Running::start(dir.path()).await?;
        let mut a = Peer::join(server.addr, "Bowyer").await?;
        let mut b = Peer::join(server.addr, "Retriever").await?;
        let shot = a.object(60, 0).await?;
        assert_eq!(b.object(60, 0).await?, shot);
        let pos = shot.pos.map(|v| f64::from(v) / 32.);
        b.travel([pos[0], 4., pos[2] - 0.6], false).await?;
        let collector = b.entity;
        for p in [&mut a, &mut b] {
            p.collected(shot.id, collector).await?;
            p.wait_destroyed(shot.id).await?;
        }
        server.stop().await?;
        let server = Running::start(dir.path()).await?;
        let mut c = Peer::join(server.addr, "Retriever").await?;
        c.fence().await?;
        tokio::time::sleep(Duration::from_millis(300)).await;
        c.fence().await?;
        assert!(!c.objects.iter().any(|o| o.kind == 60));
        server.stop().await?;
        let w = World::open(dir.path())?;
        assert_eq!(
            w.player("retriever")?.unwrap().1.slots[36],
            Some(Item::new(262, 1, 0))
        );
        assert_eq!(w.player("bowyer")?.unwrap().1.slots[37], None);
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn an_archer_breaks_a_generated_end_crystal_from_eleven_blocks_away() -> Result<()> {
    timeout(Duration::from_secs(25), async {
        let dir = tempfile::tempdir()?;
        let fixed = [-22.5, 86., -24.5].map(|n| (n * 32.) as i32);
        {
            let w = World::open_mode(dir.path(), Some(Mode::Creative))?;
            for (name, pos) in [
                ("archer", [-22.5, 88., -35.5]),
                ("witness", [-19.5, 88., -35.5]),
            ] {
                let mut inv = PlayerState::empty();
                inv.dimension = Dimension::End;
                inv.slots[36] = Some(Item::new(261, 1, 0));
                w.save_player(name, &Pose { pos, look: [0.; 2] }, &inv)?;
            }
        }
        {
            let mut end = World::open_end(dir.path(), Some(Mode::Creative))?;
            let platform = (-24..=-19)
                .flat_map(|x| (-37..=-35).map(move |z| (environment::p(x, 87, z), 49, 0)))
                .collect::<Vec<_>>();
            end.fixture_blocks(&platform)?;
        }
        if let Some(dst) = std::env::var_os("KOUSAKA_EXPORT_BOW_PERCH") {
            export_region_fixture(dir.path(), Path::new(&dst))?;
        }
        let server = Running::start(dir.path()).await?;
        let mut a = Peer::join_dimension(server.addr, "Archer", "default", 1).await?;
        let mut b = Peer::join_dimension(server.addr, "Witness", "default", 1).await?;
        let crystal = a.object_at(51, fixed).await?.id;
        assert_eq!(b.object_at(51, fixed).await?.id, crystal);
        let pitch = (a.pos[1] + 1.52 - 87.2 - 0.3).atan2(11.).to_degrees() as f32;
        draw(&mut a, pitch, 1050).await?;
        let shot = a.object(60, a.entity).await?;
        assert_eq!(b.object(60, a.entity).await?, shot);
        for p in [&mut a, &mut b] {
            let blast = p.blast().await?;
            assert_eq!(blast.radius, 6.);
            p.wait_destroyed(crystal).await?;
        }
        server.stop().await?;
        let w = World::open(dir.path())?;
        assert_eq!(
            w.player("archer")?.unwrap().1.slots[36],
            Some(Item::new(261, 1, 1))
        );
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn a_survival_bowyer_crafts_ammunition_and_hunts_with_an_observer() -> Result<()> {
    timeout(Duration::from_secs(24), async {
        let dir = tempfile::tempdir()?;
        super::encounters::seed_entities(
            dir.path(),
            vec![super::encounters::native_mob(
                "Pig",
                [8.5, 4., 13.5],
                &[("Health", fastnbt::Value::Short(4))],
            )],
        )?;
        {
            let mut w = World::open(dir.path())?;
            w.fixture_blocks(&[(environment::p(10, 4, 6), 58, 0)])?;
            environment::supplies(
                &w,
                "bowyer",
                [8.5, 4., 6.5],
                &[(287, 3, 0), (280, 4, 0), (288, 1, 0), (318, 1, 0)],
            )?;
            environment::supplies(&w, "spotter", [22.5, 4., 9.5], &[])?;
        }
        let server = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(server.addr, "Bowyer").await?;
        let mut b = Peer::join(server.addr, "Spotter").await?;
        let pig = b.mob().await?;
        assert_eq!(a.mob().await?.id, pig.id);
        let (w, _) = a.open_container([10, 4, 6], 1, 9).await?;
        let mut seq = 0;
        for (source, id, count, targets) in [(37, 287, 3, [3, 6, 9]), (38, 280, 4, [2, 4, 8])] {
            seq += 1;
            assert!(
                a.click(w, source, seq, Some((id, count, 0)), false)
                    .await?
                    .0
            );
            for cell in targets {
                seq += 1;
                assert!(a.click(w, cell, seq, None, true).await?.0);
            }
        }
        // The fourth stick on the cursor is the shaft for a batch of four arrows.
        seq += 1;
        assert!(a.click(w, 38, seq, None, false).await?.0);
        seq += 1;
        assert_eq!(
            a.click(w, 0, seq, Some((261, 1, 0)), false).await?.2,
            Some((261, 1, 0))
        );
        seq += 1;
        assert!(a.click(w, 37, seq, None, false).await?.0);
        for (source, id, target) in [(40, 318, 2), (38, 280, 5), (39, 288, 8)] {
            seq += 1;
            assert!(a.click(w, source, seq, Some((id, 1, 0)), false).await?.0);
            seq += 1;
            assert!(a.click(w, target, seq, None, false).await?.0);
        }
        seq += 1;
        assert_eq!(
            a.click(w, 0, seq, Some((262, 4, 0)), false).await?.2,
            Some((262, 4, 0))
        );
        seq += 1;
        assert!(a.click(w, 38, seq, None, false).await?.0);
        a.socket.write_all(&[0x65, w]).await?;
        a.fence().await?;
        let pos = a.movement[&pig.id].map(|n| f64::from(n) / 32.);
        a.travel([pos[0], pos[1], pos[2] - 4.], false).await?;
        a.hotbar = 261;
        a.use_face(-1, 255, -1, 255).await?;
        tokio::time::sleep(Duration::from_millis(1100)).await;
        a.fence().await?;
        let current = a.movement[&pig.id].map(|n| f64::from(n) / 32.);
        let dx = current[0] - a.pos[0];
        let dz = current[2] - a.pos[2];
        let mut look = vec![12];
        look.extend(((-dx.atan2(dz)).to_degrees() as f32).to_be_bytes());
        look.extend(
            ((a.pos[1] + 1.52 - current[1] - 0.45)
                .atan2(dx.hypot(dz))
                .to_degrees() as f32)
                .to_be_bytes(),
        );
        look.push(1);
        a.socket.write_all(&look).await?;
        a.dig_status(0, 0, 0, 5).await?;
        let shot = b.object(60, a.entity).await?;
        assert_eq!(a.object(60, a.entity).await?, shot);
        eprintln!("Crafted bow fired at {pos:?}, projectile {shot:?}");
        b.status(pig.id, 3).await?;
        a.status(pig.id, 3).await?;
        // Let the spotter identify the reward before the hunter approaches it.
        a.travel([current[0] - 10., current[1], current[2]], false)
            .await?;
        b.wait_destroyed(pig.id).await?;
        eprintln!("Both players saw pig die");
        if b.orbs.is_empty() {
            b.packet(0x1a).await?;
            b.read_orb().await?;
        }
        let (&orb, &(location, value)) = b.orbs.iter().next().unwrap();
        let landing = location.map(|v| f64::from(v) / 32.);
        eprintln!("Spotter saw orb {orb} worth {value} at {landing:?}");
        a.travel([landing[0], current[1], landing[2]], false)
            .await?;
        b.collected(orb, a.entity).await?;
        while a.experience.is_none() {
            a.packet(0x2b).await?;
            a.read_xp().await?;
        }
        server.stop().await?;
        let w = World::open(dir.path())?;
        let inv = w.player("bowyer")?.unwrap().1;
        assert_eq!(inv.slots[36], Some(Item::new(261, 1, 1)));
        assert_eq!(inv.slots[37], Some(Item::new(262, 3, 0)));
        assert!((1..=3).contains(&inv.life.xp.total));
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn both_archers_resume_an_arrow_in_flight_and_recover_it_from_the_turf() -> Result<()> {
    timeout(Duration::from_secs(24), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            environment::supplies(&w, "loft", [8.5, 4., 8.5], &[(261, 1, 0), (262, 1, 0)])?;
            environment::supplies(&w, "fielder", [20.5, 4., 8.5], &[])?;
        }
        let server = Running::start(dir.path()).await?;
        let mut a = Peer::join(server.addr, "Loft").await?;
        let mut b = Peer::join(server.addr, "Fielder").await?;
        draw(&mut a, -88., 1100).await?;
        let shot = a.object(60, a.entity).await?;
        assert_eq!(b.object(60, a.entity).await?, shot);
        let high = b.mob_position(shot.id, |p| p[1] > 12 * 32).await?;
        a.travel([3.5, 4., 5.5], false).await?;
        server.stop().await?;
        let server = Running::start(dir.path()).await?;
        let mut a = Peer::join(server.addr, "Loft").await?;
        let mut b = Peer::join(server.addr, "Fielder").await?;
        let shot = b.object(60, 0).await?;
        assert!(shot.pos[1] >= high[1]);
        assert_eq!(a.object(60, 0).await?.id, shot.id);
        a.mob_position(shot.id, |p| p[1] > 28 * 32).await?;
        let turf = b
            .mob_position(shot.id, |p| (3 * 32..=4 * 32 + 2).contains(&p[1]))
            .await?;
        let pos = turf.map(|n| f64::from(n) / 32.);
        b.travel([pos[0], 4., pos[2]], false).await?;
        let collector = b.entity;
        for p in [&mut a, &mut b] {
            p.collected(shot.id, collector).await?;
        }
        server.stop().await?;
        let w = World::open(dir.path())?;
        assert_eq!(
            w.player("fielder")?.unwrap().1.slots[36],
            Some(Item::new(262, 1, 0))
        );
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn a_ranged_hit_reduces_the_generated_dragons_shared_boss_bar() -> Result<()> {
    timeout(Duration::from_secs(26), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Creative))?;
            for (name, x) in [("hunter", 0.), ("tracker", 10.)] {
                let mut inv = PlayerState::empty();
                inv.dimension = Dimension::End;
                inv.slots[36] = Some(Item::new(261, 1, 0));
                w.save_player(
                    name,
                    &Pose {
                        pos: [x, 128., -9.],
                        look: [0.; 2],
                    },
                    &inv,
                )?;
            }
        }
        let server = Running::start(dir.path()).await?;
        let mut a = Peer::join_dimension(server.addr, "Hunter", "default", 1).await?;
        let mut b = Peer::join_dimension(server.addr, "Tracker", "default", 1).await?;
        let boss = a.mob().await?;
        assert_eq!((boss.kind, b.mob().await?.id), (63, boss.id));
        a.hotbar = 261;
        for _ in 0..4 {
            a.use_face(-1, 255, -1, 255).await?;
            tokio::time::sleep(Duration::from_millis(1050)).await;
            a.fence().await?;
            let pos = a.movement[&boss.id].map(|n| f64::from(n) / 32.);
            super::dragon::fly_to(&mut a, [pos[0], pos[1], pos[2] - 10.]).await?;
            let mut look = vec![12];
            look.extend(0f32.to_be_bytes());
            look.extend(0f32.to_be_bytes());
            look.push(1);
            a.socket.write_all(&look).await?;
            a.dig_status(0, 0, 0, 5).await?;
            tokio::time::sleep(Duration::from_millis(400)).await;
            b.fence().await?;
            if b.fields
                .get(&boss.id)
                .and_then(|f| f.get(&16))
                .is_some_and(|hp| *hp < 200)
            {
                break;
            }
        }
        for p in [&mut a, &mut b] {
            p.field_matches(boss.id, 16, |hp| (180..200).contains(&hp))
                .await?;
        }
        server.stop().await
    })
    .await?
}
