//! Generated wheat fields on both sides of a chunk boundary.
use super::*;

struct Field {
    seed: i64,
    edge: i32,
    soil: u8,
    front: i32,
    beds: i32,
    harvest: i32,
}

impl Field {
    fn check(&self, p: &Peer, wet: bool) -> usize {
        let mut ready = 0;
        for dx in 0..=self.beds * 6 {
            for dz in 0..=8 {
                let (x, z) = (self.edge + dx, self.front + dz);
                let soil = p.at(x, self.soil, z);
                let crop = p.at(x, self.soil + 1, z);
                if dx % 6 == 0 || dz == 0 || dz == 8 {
                    assert_eq!((soil.id, crop.id), (17, 0), "border {x} {z}");
                } else if dx % 6 == 3 {
                    // A neighboring update can wake a source before its next fluid tick.
                    assert!(matches!(soil.id, 8 | 9), "water {x} {z}");
                    assert_eq!((soil.meta, crop.id), (0, 0), "channel {x} {z}");
                } else {
                    assert_eq!((soil.id, crop.id), (60, 59), "wheat {x} {z}");
                    assert!(
                        (!wet && soil.meta == 0) || soil.meta == 7,
                        "soil {x} {z} moisture {}",
                        soil.meta
                    );
                    ready += usize::from(crop.meta == 7);
                }
            }
        }
        ready
    }
}

async fn irrigated(field: Field) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (x, y, z) = (field.harvest, field.soil, field.front);
    {
        let w = World::open_generated(
            dir.path(),
            Some(Mode::Survival),
            Generator::Overworld,
            Some(field.seed),
        )?;
        for (name, offset) in [("miller", 0.5), ("sower", 1.5)] {
            environment::supplies(
                &w,
                name,
                [f64::from(x) + offset, f64::from(y + 1), f64::from(z) + 0.5],
                &[(295, 2, 0)],
            )?;
        }
    }
    let game = start(dir.path()).await?;
    let mut a = join(&game, "Miller").await?;
    let mut b = join(&game, "Sower").await?;
    let ready = field.check(&a, false);
    field.check(&b, false);
    // Replay the ordinary random section draws. The exposed water source
    // for this row is across x = 112 or x = 64 in the next column.
    for i in 0..64 {
        game.state
            .upgrade()
            .unwrap()
            .replay_plant_ticks(12529 + i)?;
        if i % 4 == 3 {
            tokio::try_join!(a.fence(), b.fence())?;
        }
    }
    let grown = field.check(&a, true);
    eprintln!("seed {} mature {ready} -> {grown}", field.seed);
    assert!(grown > ready && field.check(&b, true) > ready);
    game.stop().await?;
    if let Some(dest) = std::env::var_os("KOUSAKA_QA_IRRIGATION") {
        export_region_fixture(dir.path(), &Path::new(&dest).join(field.seed.to_string()))?;
    }
    let game = start(dir.path()).await?;
    let mut a = join(&game, "Miller").await?;
    let mut b = join(&game, "Sower").await?;
    for peer in [&a, &b] {
        assert!(field.check(peer, true) >= grown);
        assert_eq!(peer.mode, 0);
    }
    let row = (z + 1..=z + 3)
        .find(|&r| a.at(x, y + 1, r).meta == 7)
        .expect("mature wheat in reach");
    eprintln!("harvest {x} {} {row}", y + 1);
    a.dig(x, y + 1, row).await?;
    for peer in [&mut a, &mut b] {
        peer.expect_change([x, i32::from(y + 1), row], 0, 0).await?;
    }
    assert_eq!(
        a.spawned_item((296, 1, 0)).await?.0,
        b.spawned_item((296, 1, 0)).await?.0
    );
    environment::held(&mut b, 0, 295, 0).await?;
    b.use_face(x, y, row, 1).await?;
    for peer in [&mut a, &mut b] {
        peer.expect_change([x, i32::from(y + 1), row], 59, 0)
            .await?;
        field.check(peer, true);
    }
    game.stop().await
}

#[tokio::test]
async fn generated_wheat_draws_water_across_chunks_and_can_be_replanted_after_reload() -> Result<()>
{
    for field in [
        Field {
            seed: 12,
            edge: 110,
            soil: 93,
            front: 179,
            beds: 1,
            harvest: 111,
        },
        Field {
            seed: 12613,
            edge: 55,
            soil: 72,
            front: 43,
            beds: 2,
            harvest: 62,
        },
    ] {
        timeout(Duration::from_secs(100), irrigated(field)).await??;
    }
    Ok(())
}
