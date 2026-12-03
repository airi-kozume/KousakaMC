//! Players toss bottles at moving and stationary recipients behind the network boundary.
use super::*;
use crate::{config::Mode, world::World};

async fn toss(p: &mut Peer, slot: u8, damage: i16, pitch: f32) -> Result<()> {
    environment::held(p, slot, 373, damage).await?;
    let mut look = vec![12];
    look.extend(0f32.to_be_bytes());
    look.extend(pitch.to_be_bytes());
    look.push(1);
    p.socket.write_all(&look).await?;
    p.use_face(-1, 255, -1, 255).await
}
async fn impact(p: &mut Peer, value: i32) -> Result<[i32; 3]> {
    loop {
        if let Some((_, where_, _)) = p.effects.iter().find(|(e, _, d)| *e == 2002 && *d == value) {
            return Ok(*where_);
        }
        p.packet(0x3d).await?;
        let kind = p.socket.read_i32().await?;
        let pos = [
            p.socket.read_i32().await?,
            i32::from(p.socket.read_u8().await?),
            p.socket.read_i32().await?,
        ];
        let data = p.socket.read_i32().await?;
        p.effects.push((kind, pos, data));
    }
}

#[tokio::test]
async fn a_direct_splash_gives_the_target_full_duration_and_a_bystander_less() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            environment::supplies(
                &w,
                "thrower",
                [8.5, 4., 8.5],
                &[(373, 1, 16386), (373, 1, 16396)],
            )?;
            environment::supplies(&w, "target", [8.5, 4., 10.5], &[])?;
            environment::supplies(&w, "distant", [16.5, 4., 8.5], &[])?;
        }
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Thrower").await?;
        let mut b = Peer::join(g.addr, "Target").await?;
        let mut c = Peer::join(g.addr, "Distant").await?;
        tokio::time::sleep(Duration::from_millis(3050)).await;
        toss(&mut a, 0, 16386, 0.).await?;
        let bottle = a.object(73, 16386).await?;
        assert_eq!(b.object(73, 16386).await?, bottle);
        let [vx, vy, vz] = bottle.motion.unwrap();
        assert!(vx.abs() < 150 && (1100..1500).contains(&vy) && (3550..4000).contains(&vz));
        let center = impact(&mut c, 16386).await?;
        assert_eq!(impact(&mut a, 16386).await?, center);
        assert_eq!(impact(&mut b, 16386).await?, center);
        let partial = a.active_potion(1).await?.1;
        let full = b.active_potion(1).await?.1;
        eprintln!("Direct hit at {center:?}, bystander {partial}, recipient {full}");
        assert_eq!(full, 2701);
        assert!((600..1850).contains(&partial));
        c.fence().await?;
        assert!(c.potions.is_empty());
        c.field(b.entity, 8, 8171462).await?;
        b.wait_destroyed(bottle.id).await?;
        toss(&mut a, 1, 16396, 65.).await?;
        let _ = impact(&mut c, 16396).await?;
        let (thrower, target) = (a.health().await?.0, b.health().await?.0);
        eprintln!("Floor splash health {thrower}, {target}");
        assert!((14..=16).contains(&thrower) && (15..=18).contains(&target));
        assert_eq!(c.vitals.unwrap().0, 20);
        g.stop().await?;
        let w = World::open(dir.path())?;
        let (_, a) = w.player("thrower")?.unwrap();
        assert!(a.slots[36..38].iter().all(Option::is_none));
        assert!(a.effects.iter().any(|e| e.id == 1));
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn a_bottle_saved_in_flight_reloads_with_the_period_servers_empty_value() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            environment::supplies(&w, "tosser", [1032.5, 4., 1032.5], &[(373, 1, 16386)])?;
            environment::supplies(&w, "partner", [1036.5, 4., 1032.5], &[])?;
        }
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Tosser").await?;
        let mut b = Peer::join(g.addr, "Partner").await?;
        toss(&mut a, 0, 16386, -78.).await?;
        let flying = b.object(73, 16386).await?;
        assert_eq!(a.object(73, 16386).await?, flying);
        g.stop().await?;
        if let Some(dest) = std::env::var_os("KOUSAKA_EXPORT_SPLASH") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let g = Running::start(dir.path()).await?;
        let mut b = Peer::join(g.addr, "Partner").await?;
        let blank = b.object(73, 0).await?;
        assert!(blank.motion.is_none());
        b.mob_position(blank.id, |p| p[1] > 7 * 32).await?;
        let mut a = Peer::join(g.addr, "Tosser").await?;
        assert_eq!(a.object(73, 0).await?.id, blank.id);
        assert_eq!(impact(&mut a, 0).await?, impact(&mut b, 0).await?);
        a.fence().await?;
        b.fence().await?;
        assert!(a.potions.is_empty() && b.potions.is_empty());
        assert_eq!(a.hotbar, -1);
        g.stop().await
    })
    .await?
}

fn saved_creatures(dir: &Path) -> Result<std::collections::HashMap<String, (i16, Vec<u8>)>> {
    #[derive(serde::Deserialize)]
    struct Creature {
        id: String,
        #[serde(rename = "Health")]
        health: i16,
        #[serde(default, rename = "ActiveEffects")]
        effects: Vec<crate::play::Effect>,
    }
    let mut reg =
        fastanvil::Region::from_stream(std::fs::File::open(dir.join("region/r.0.0.mca"))?)?;
    let chunk: fastnbt::Value = fastnbt::from_bytes(&reg.read_chunk(0, 0)?.unwrap())?;
    let fastnbt::Value::Compound(root) = chunk else {
        unreachable!()
    };
    let fastnbt::Value::Compound(level) = &root["Level"] else {
        unreachable!()
    };
    let fastnbt::Value::List(rows) = &level["Entities"] else {
        unreachable!()
    };
    let mut found = std::collections::HashMap::new();
    for row in rows {
        if let Ok(c) = fastnbt::from_bytes::<Creature>(&fastnbt::to_bytes(row)?) {
            found.insert(
                c.id,
                (c.health, c.effects.into_iter().map(|e| e.id).collect()),
            );
        }
    }
    Ok(found)
}

#[tokio::test]
async fn two_keepers_treat_a_cow_a_spider_and_a_zombie_then_resume_their_care() -> Result<()> {
    timeout(Duration::from_secs(25), async {
        let dir = tempfile::tempdir()?;
        let mut animals = Vec::new();
        for (name, x, hp) in [("Cow", 8.3, 5), ("Zombie", 8.8, 18), ("Spider", 7.9, 16)] {
            animals.push(encounters::native_mob(
                name,
                [x, 4., 10.5],
                &[("Health", fastnbt::Value::Short(hp))],
            ));
        }
        encounters::seed_entities(dir.path(), animals)?;
        {
            let mut w = World::open(dir.path())?;
            let mut pen = Vec::new();
            for x in 6..=11 {
                for z in 9..=12 {
                    if x == 6 || x == 11 || z == 9 || z == 12 {
                        for y in 4..=6 {
                            pen.push((environment::p(x, y, z), 20, 0));
                        }
                    }
                    pen.push((environment::p(x, 7, z), 1, 0));
                }
            }
            w.fixture_blocks(&pen)?;
            environment::supplies(&w, "keeper", [8.5, 4., 8.5], &[])?;
            environment::supplies(&w, "ranger", [13.5, 4., 8.5], &[])?;
        }
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Keeper").await?;
        let mut b = Peer::join(g.addr, "Ranger").await?;
        let mut ids = std::collections::HashMap::new();
        for _ in 0..3 {
            let m = b.mob().await?;
            ids.insert(m.kind, m.id);
        }
        a.select(373, 16389).await?;
        toss(&mut a, 0, 16389, 27.).await?;
        b.status(ids[&54], 2).await?;
        impact(&mut b, 16389).await?;
        g.stop().await?;
        let saved = saved_creatures(dir.path())?;
        assert!(saved["Cow"].0 > 5 && saved["Zombie"].0 < 18);
        let zombie_hp = saved["Zombie"].0;
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Keeper").await?;
        let mut b = Peer::join(g.addr, "Ranger").await?;
        for _ in 0..3 {
            let m = b.mob().await?;
            ids.insert(m.kind, m.id);
        }
        a.select(373, 16388).await?;
        toss(&mut a, 0, 16388, 27.).await?;
        b.field(ids[&92], 8, 5149489).await?;
        b.fence().await?;
        for kind in [52, 54] {
            assert_eq!(b.fields[&ids[&kind]][&8], 0);
        }
        a.select(373, 16386).await?;
        toss(&mut a, 0, 16386, 27.).await?;
        for kind in [52, 54] {
            b.field(ids[&kind], 8, 8171462).await?;
        }
        b.field_matches(ids[&92], 8, |c| c != 0 && c != 5149489)
            .await?;
        let mut late = Peer::join(g.addr, "Vet").await?;
        for _ in 0..3 {
            let m = late.mob().await?;
            assert_eq!(m.meta[&8], b.fields[&m.id][&8]);
        }
        g.stop().await?;
        let saved = saved_creatures(dir.path())?;
        assert_eq!(saved["Zombie"].0, zombie_hp);
        assert_eq!(saved["Zombie"].1, [1]);
        assert_eq!(saved["Spider"].1, [1]);
        assert!(saved["Cow"].1.contains(&19) && saved["Cow"].1.contains(&1));
        let g = Running::start(dir.path()).await?;
        let mut late = Peer::join(g.addr, "Vet").await?;
        for _ in 0..3 {
            assert_ne!(late.mob().await?.meta[&8], 0);
        }
        g.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_splash_hunter_collects_the_chickens_experience_in_front_of_a_spotter() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let dir = tempfile::tempdir()?;
        encounters::seed_entities(
            dir.path(),
            vec![encounters::native_mob("Chicken", [8.5, 4., 10.5], &[])],
        )?;
        {
            let w = World::open(dir.path())?;
            environment::supplies(&w, "hunter", [8.5, 4., 8.5], &[(373, 1, 16428)])?;
            environment::supplies(&w, "spotter", [20.5, 4., 8.5], &[])?;
        }
        let g = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(g.addr, "Hunter").await?;
        let mut b = Peer::join(g.addr, "Spotter").await?;
        let chicken = b.mob().await?;
        assert_eq!(chicken.kind, 93);
        assert_eq!(a.mob().await?.id, chicken.id);
        toss(&mut a, 0, 16428, 35.).await?;
        b.status(chicken.id, 3).await?;
        a.travel([0.5, 4., 8.5], false).await?;
        let p = impact(&mut b, 16428).await?;
        eprintln!("The spotter saw a splash kill at {p:?}");
        if b.orbs.is_empty() {
            b.packet(0x1a).await?;
            b.read_orb().await?;
        }
        let (&orb, &(pos, _)) = b.orbs.iter().next().unwrap();
        a.travel(
            [f64::from(pos[0]) / 32., 4., f64::from(pos[2]) / 32.],
            false,
        )
        .await?;
        b.collected(orb, a.entity).await?;
        a.fence().await?;
        assert!(a.experience.is_some_and(|e| (1..=3).contains(&e.2)));
        g.stop().await
    })
    .await?
}
