//! Move otherwise stationary vehicles with lever-operated pistons.
use super::*;
use crate::world::World;
use environment::{p, supplies};
use fastnbt::Value;

fn yard(dir: &Path) -> Result<()> {
    let mut w = World::open(dir)?;
    let mut terrain = Vec::new();
    let mut vehicles = Vec::new();
    for z in [2, 6, 10, 14] {
        let boat = z % 8 == 6;
        if z < 8 {
            terrain.push((p(14, 4, z), 29, 5));
            terrain.push((p(14, 4, z + 1), 69, 5));
        } else {
            terrain.push((p(15, 3, z), 29, 1));
            terrain.push((p(14, 4, z), 69, 5));
        }
        let mut tags = vec![
            ("Motion", Value::List(vec![Value::Double(0.); 3])),
            ("Rotation", Value::List(vec![Value::Float(0.); 2])),
            ("OnGround", Value::Byte(1)),
        ];
        if !boat {
            tags.push(("Type", Value::Int(0)));
        }
        let pos = [
            if boat && z < 8 { 15.75 } else { 15.5 },
            4.5,
            f64::from(z) + 0.5,
        ];
        vehicles.push(encounters::native_mob(
            if boat { "Boat" } else { "Minecart" },
            pos,
            &tags,
        ));
    }
    w.fixture_blocks(&terrain)?;
    supplies(&w, "mechanic", [12.5, 4., 8.5], &[])?;
    supplies(&w, "porter", [10.5, 4., 8.5], &[])?;
    drop(w);
    encounters::seed_entities(dir, vehicles)?;
    if let Some(path) = std::env::var_os("KOUSAKA_QA_ACTUATORS") {
        export_region_fixture(dir, Path::new(&path))?;
    }
    Ok(())
}

#[tokio::test]
async fn actuators_move_occupied_boats_and_carts_across_a_seam_and_lift_parked_ones() -> Result<()>
{
    let temp = tempfile::tempdir()?;
    yard(temp.path())?;
    timeout(Duration::from_secs(26), async {
        let game = Running::start(temp.path()).await?;
        let mut a = Peer::join(game.addr, "Mechanic").await?;
        let mut b = Peer::join(game.addr, "Porter").await?;
        for peer in [&mut a, &mut b] {
            while peer.objects.len() < 4 {
                peer.packet(0x17).await?;
                peer.read_object().await?;
            }
        }
        a.select(280, 0).await?;
        let mut rest = Vec::new();
        for z in [2, 6, 10, 14] {
            let boat = z % 8 == 6;
            let horizontal = z < 8;
            let end_x = if horizontal {
                if boat { 540 } else { 532 }
            } else {
                496
            };
            let y = if boat { 137 } else { 139 };
            let packed_z = z * 32 + 16;
            let id = a.objects.iter().find(|v| v.pos[2] == packed_z).unwrap().id;
            let lever = z + i32::from(horizontal);
            let (base, face) = if horizontal {
                ([14, 4, z], 5)
            } else {
                ([15, 3, z], 1)
            };
            a.travel([12.5, 4., f64::from(z) + 1.5], false).await?;
            b.travel([15.5, 4., f64::from(z) - 2.5], false).await?;
            if horizontal {
                b.use_entity(id).await?;
                b.mounted(id).await?;
                a.field(b.entity, 0, 4).await?;
            }
            for action in [0, 1] {
                a.use_face(14, 4, lever, 1).await?;
                let target_y = if !horizontal && action == 0 {
                    y + 32
                } else {
                    y
                };
                for peer in [&mut a, &mut b] {
                    peer.block_action(base, action, face).await?;
                    peer.expect_change(
                        [15, 4, z],
                        if action == 0 { 34 } else { 0 },
                        if action == 0 { face + 8 } else { 0 },
                    )
                    .await?;
                    peer.mob_position(id, |p| {
                        p[0] == end_x && p[1].abs_diff(target_y) < 4 && p[2] == packed_z
                    })
                    .await?;
                }
                if horizontal && action == 0 {
                    a.mob_position(b.entity, |p| {
                        p[0] == end_x + if boat { 12 } else { 0 } && p[2] == packed_z
                    })
                    .await?;
                }
            }
            if horizontal {
                b.use_entity(id).await?;
                b.mounted(-1).await?;
                b.travel([11.5, 4., f64::from(z) + 0.5], false).await?;
            }
            rest.push((if boat { 1 } else { 10 }, [end_x, y, packed_z]));
        }
        // Let the last lifted hull settle on the retracted base before
        // sampling the exact spawn coordinates of all four vehicles.
        tokio::time::sleep(Duration::from_millis(350)).await;
        rest.sort();
        check_parked(Peer::join(game.addr, "Chief").await?, &rest).await?;
        game.stop().await?;
        let game = Running::start(temp.path()).await?;
        check_parked(Peer::join(game.addr, "Mechanic").await?, &rest).await?;
        game.stop().await
    })
    .await?
}

async fn check_parked(mut peer: Peer, rest: &[(u8, [i32; 3])]) -> Result<()> {
    while peer.objects.len() < 4 {
        peer.packet(0x17).await?;
        peer.read_object().await?;
    }
    peer.fence().await?;
    let mut found: Vec<_> = peer.objects.iter().map(|o| (o.kind, o.pos)).collect();
    found.sort();
    assert_eq!(found, rest);
    Ok(())
}
