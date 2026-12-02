//! Seeded collaborative edits checked against an independent model of the build site.
use super::*;
use std::collections::BTreeMap;

struct Rng(u32);
impl Rng {
    fn next(&mut self, n: u32) -> u32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        ((u64::from(self.0) * u64::from(n)) >> 32) as u32
    }
}
fn check(p: &Peer, map: &BTreeMap<(i32, i32), (u8, u8)>, door: Option<u8>, seed: u32, step: u32) {
    for x in 13..=19 {
        for z in 6..=10 {
            let v = p.at(x, 4, z);
            let expected = if (x, z) == (16, 8) {
                door.map_or((0, 0), |m| (64, m))
            } else {
                *map.get(&(x, z)).unwrap_or(&(0, 0))
            };
            assert_eq!(
                (v.id, v.meta),
                (expected.0 as u16, expected.1),
                "seed {seed}, after {step}, voxel {x},4,{z}"
            );
            if expected.0 == 89 {
                assert_eq!(
                    (v.light, p.at(x, 5, z).light),
                    (15, 14),
                    "seed {seed}, emitter {x},{z}"
                );
            }
            assert_eq!(p.at(x, 6, z).sky, 15, "seed {seed}, clear sky {x},{z}");
        }
    }
    let upper = p.at(16, 5, 8);
    assert_eq!(
        (upper.id, upper.meta),
        if door.is_some() { (64, 8) } else { (0, 0) }
    );
}
#[tokio::test]
async fn seeded_multiplayer_courtyard_mutations() -> Result<()> {
    timeout(Duration::from_secs(90), async {
        let seed = std::env::var("KOUSAKA_QA_SEED")
            .ok()
            .map(|s| s.parse())
            .transpose()?
            .unwrap_or(12529);
        let mut rng = Rng(seed);
        let dir = tempfile::tempdir()?;
        let mut model = BTreeMap::new();
        let mut door = None;
        for visit in 0..3 {
            let game = Running::start(dir.path()).await?;
            let mut team = [
                Peer::join(game.addr, "EastBuilder").await?,
                Peer::join(game.addr, "WestBuilder").await?,
            ];
            team[0].travel([16.5, 6., 8.5], true).await?;
            team[1].travel([16.5, 6., 8.5], true).await?;
            for p in &mut team {
                p.fence().await?;
                check(p, &model, door, seed, visit * 48);
            }
            for i in 0..48 {
                let turn = visit * 48 + i;
                let actor = rng.next(2) as usize;
                eprintln!("courtyard seed {seed}, action {turn}, player {actor}");
                if rng.next(5) == 0 {
                    match door {
                        None => {
                            team[actor].select(324, 0).await?;
                            team[actor].use_face(16, 3, 8, 1).await?;
                            for p in &mut team {
                                p.expect_change([16, 4, 8], 64, 1).await?;
                                p.expect_change([16, 5, 8], 64, 8).await?;
                            }
                            door = Some(1);
                        }
                        Some(_) if rng.next(3) == 0 => {
                            let y = (4 + rng.next(2)) as u8;
                            team[actor].dig(16, y, 8).await?;
                            for p in &mut team {
                                p.expect_change([16, 4, 8], 0, 0).await?;
                                p.expect_change([16, 5, 8], 0, 0).await?;
                            }
                            door = None;
                        }
                        Some(meta) => {
                            let y = (4 + rng.next(2)) as u8;
                            team[actor].use_face(16, y, 8, 2).await?;
                            for p in &mut team {
                                p.expect_change([16, 4, 8], 64, meta ^ 4).await?;
                                p.expect_change([16, 5, 8], 64, 8).await?;
                            }
                            door = Some(meta ^ 4);
                        }
                    }
                } else {
                    let (x, z) = loop {
                        let (x, z) = (13 + rng.next(7) as i32, 6 + rng.next(5) as i32);
                        if (x - 16).abs() > 1 || (z - 8).abs() > 1 {
                            break (x, z);
                        }
                    };
                    if model.remove(&(x, z)).is_some() {
                        team[actor].dig(x, 4, z).await?;
                        for p in &mut team {
                            p.expect_change([x, 4, z], 0, 0).await?;
                        }
                    } else {
                        let (id, meta) = match rng.next(5) {
                            0 => (35, rng.next(16) as u8),
                            1 => (5, rng.next(4) as u8),
                            2 => (20, 0),
                            3 => (50, 5),
                            _ => (89, 0),
                        };
                        team[actor]
                            .select(id.into(), if id == 50 { 0 } else { meta.into() })
                            .await?;
                        team[actor].use_face(x, 3, z, 1).await?;
                        for p in &mut team {
                            p.expect_change([x, 4, z], id, meta).await?;
                        }
                        model.insert((x, z), (id, meta));
                    }
                }
            }
            // This player has no retained changes from the actors.
            let guest = Peer::join(game.addr, "Inspector").await?;
            check(&guest, &model, door, seed, (visit + 1) * 48);
            game.stop().await?;
        }
        let game = Running::start(dir.path()).await?;
        let guest = Peer::join(game.addr, "FinalReader").await?;
        check(&guest, &model, door, seed, 144);
        game.stop().await
    })
    .await?
}
