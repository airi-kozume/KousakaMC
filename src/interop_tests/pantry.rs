//! A shared Survival food stand. All construction and serving goes over TCP.
use super::{
    environment::{held, supplies},
    *,
};
use crate::{config::Mode, world::World};

async fn both(a: &mut Peer, b: &mut Peer, p: [i32; 3], id: u8, m: u8) -> Result<()> {
    for peer in [a, b] {
        peer.expect_change(p, id, m).await?;
    }
    Ok(())
}

#[tokio::test]
async fn seeded_food_stand_across_three_service_days() -> Result<()> {
    let seed = std::env::var("KOUSAKA_QA_SEED")
        .ok()
        .map(|v| v.parse::<u32>())
        .transpose()?
        .unwrap_or(12529);
    let variant = (seed % 6) as u8;
    let yaw = ((seed >> 4) & 3) as u8;
    eprintln!("seed {seed}, slab {variant}, gate {yaw}, counter at 15,4,6");
    timeout(Duration::from_secs(55), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            supplies(
                &w,
                "joiner",
                [14.5, 4., 7.5],
                &[(44, 2, variant.into()), (107, 1, 0), (69, 1, 0)],
            )?;
            supplies(
                &w,
                "cook",
                [16.5, 4., 7.5],
                &[(380, 1, 0), (326, 1, 0), (374, 3, 0), (354, 1, 0)],
            )?;
            for name in ["joiner", "cook"] {
                let (pose, mut inv) = w.player(name)?.unwrap();
                inv.life.food = 14;
                inv.life.saturation = 0.;
                w.save_player(name, &pose, &inv)?;
            }
        }
        for visit in 0..3u8 {
            eprintln!("seed {seed}, visit {visit}");
            let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
            let mut a = Peer::join(game.addr, "Joiner").await?;
            let mut b = Peer::join(game.addr, "Cook").await?;
            if visit == 0 {
                held(&mut a, 0, 44, variant.into()).await?;
                for (y, id) in [(3, 44), (4, 43)] {
                    a.use_face(15, y, 6, 1).await?;
                    both(&mut a, &mut b, [15, 4, 6], id, variant).await?;
                }
                held(&mut b, 3, 354, 0).await?;
                b.use_face(15, 4, 6, 1).await?;
                both(&mut a, &mut b, [15, 5, 6], 92, 0).await?;
                for (slot, item, y, level) in [(0, 380, 3, 0), (1, 326, 4, 3)] {
                    held(&mut b, slot, item, 0).await?;
                    b.use_face(16, y, 6, 1).await?;
                    both(&mut a, &mut b, [16, 4, 6], 118, level).await?;
                }
                held(&mut a, 1, 107, 0).await?;
                redstone::face(&mut a, 90. * f32::from(yaw)).await?;
                a.use_face(15, 3, 9, 1).await?;
                both(&mut a, &mut b, [15, 4, 9], 107, yaw).await?;
                held(&mut a, 2, 69, 0).await?;
                a.use_face(16, 3, 9, 1).await?;
                b.change_at([16, 4, 9], 69).await?;
            } else {
                for peer in [&a, &b] {
                    for (x, y, z, id, meta) in [
                        (15, 4, 6, 43, variant),
                        (15, 5, 6, 92, visit * 2),
                        (16, 4, 6, 118, 3 - visit),
                        (15, 4, 9, 107, yaw),
                    ] {
                        let v = peer.at(x, y, z);
                        assert_eq!(
                            (v.id, v.meta),
                            (id, meta),
                            "seed {seed} visit {visit} at {x},{y},{z}"
                        );
                    }
                }
                assert_eq!(b.initial_inventory[37], Some((325, 1, 0)));
                assert_eq!(b.initial_inventory[38], Some((374, 3 - visit as i8, 0)));
            }
            held(&mut a, 7, -1, 0).await?;
            a.use_face(16, 4, 9, 1).await?;
            both(&mut a, &mut b, [15, 4, 9], 107, yaw | 4).await?;
            held(&mut b, 2, 374, 0).await?;
            b.use_face(16, 4, 6, 1).await?;
            both(&mut a, &mut b, [16, 4, 6], 118, 2 - visit).await?;
            held(&mut b, 7, -1, 0).await?;
            for n in 0..2 {
                let eater = if ((seed >> visit) & 1) as u8 == n {
                    &mut a
                } else {
                    &mut b
                };
                eater.use_face(15, 5, 6, 1).await?;
                assert_eq!(eater.health().await?.1, 16 + 2 * i16::from(visit));
                let servings = 2 * visit + n + 1;
                let (id, meta) = if servings == 6 {
                    (0, 0)
                } else {
                    (92, servings)
                };
                both(&mut a, &mut b, [15, 5, 6], id, meta).await?;
            }
            b.use_face(16, 4, 9, 1).await?;
            both(&mut a, &mut b, [15, 4, 9], 107, yaw).await?;
            game.stop().await?;
        }
        let game = Running::configured(dir.path(), &[], Some(Mode::Survival)).await?;
        let mut guest = Peer::join(game.addr, "Visitor").await?;
        guest.travel([15.5, 4., 7.5], false).await?;
        guest.fence().await?;
        assert_eq!(guest.at(15, 5, 6).id, 0);
        assert_eq!(guest.at(16, 4, 6).meta, 0);
        assert_eq!(guest.at(15, 4, 6).meta, variant);
        let cook = Peer::join(game.addr, "Cook").await?;
        assert_eq!(
            cook.initial_inventory
                .iter()
                .filter(|v| **v == Some((373, 1, 0)))
                .count(),
            3
        );
        assert!(cook.initial_inventory[38].is_none());
        game.stop().await
    })
    .await?
}
