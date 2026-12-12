//! Survival dye recipes surveyed against the original personal crafting grid.
use super::peer::Stack;
use super::*;
use crate::{
    config::Mode,
    inventory::{Item, PlayerState},
    play::Pose,
    world::World,
};
type Sample = (Vec<(i16, i16)>, Stack);

#[tokio::test]
async fn dyers_build_a_sixteen_color_wool_sampler_and_reject_colored_inputs() -> Result<()> {
    let mut rows: Vec<Sample> = (0..16)
        .map(|dye| (vec![(35, 0), (351, dye)], Some((35, 1, 15 - dye))))
        .collect();
    rows.push((vec![(351, 4), (35, 14)], None));
    timeout(Duration::from_secs(30), swatches(rows)).await?
}

#[tokio::test]
async fn dyers_mix_twelve_recipes_and_reject_lapis_with_yellow() -> Result<()> {
    let mixes: &[(&[i16], i16)] = &[
        (&[0, 15], 8),
        (&[8, 15], 7),
        (&[15, 0, 15], 7),
        (&[15, 4], 12),
        (&[4, 2], 6),
        (&[1, 4], 5),
        (&[15, 1], 9),
        (&[1, 11], 14),
        (&[15, 2], 10),
        (&[5, 9], 13),
        (&[9, 4, 1], 13),
        (&[4, 1, 15, 1], 13),
    ];
    let mut rows: Vec<_> = mixes
        .iter()
        .map(|(input, result)| {
            (
                input.iter().map(|d| (351, *d)).collect(),
                Some((351, input.len() as i8, *result)),
            )
        })
        .collect();
    rows.push((vec![(351, 4), (351, 11)], None));
    timeout(Duration::from_secs(30), swatches(rows)).await?
}

async fn click(a: &mut Peer, seq: &mut i16, slot: i16, stack: Stack) -> Result<()> {
    *seq += 1;
    assert!(a.click(0, slot, *seq, stack, false).await?.0);
    Ok(())
}

async fn swatches(rows: Vec<Sample>) -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    {
        let w = World::open_mode(dir, Some(Mode::Survival))?;
        let mut inv = PlayerState::empty();
        let mut slot = 9;
        for (inputs, _) in &rows {
            for &(id, meta) in inputs {
                inv.slots[slot] = Some(Item::new(id, 1, meta));
                slot += 1;
            }
        }
        assert!(slot <= 44);
        w.save_player(
            "dyer",
            &Pose {
                pos: [15.5, 4., 15.5],
                look: [0., 0.],
            },
            &inv,
        )?;
        environment::supplies(&w, "watcher", [17.5, 4., 15.5], &[])?;
    }
    let game = Running::start(dir).await?;
    let mut a = Peer::join(game.addr, "Dyer").await?;
    let mut b = Peer::join(game.addr, "Watcher").await?;
    environment::held(&mut a, 8, -1, 0).await?;
    let mut slot = 9;
    let mut seq = 0;
    let mut wall = vec![];
    let mut saved = vec![];
    for (i, (inputs, out)) in rows.into_iter().enumerate() {
        let first = slot;
        for ((id, m), cell) in inputs.into_iter().zip([4, 1, 2, 3]) {
            click(&mut a, &mut seq, slot, Some((id, 1, m))).await?;
            click(&mut a, &mut seq, cell, None).await?;
            slot += 1;
        }
        click(&mut a, &mut seq, 0, out).await?;
        let Some((id, _, m)) = out else {
            break;
        };
        click(&mut a, &mut seq, 44, None).await?;
        b.equipped(a.entity, 0, (id, m)).await?;
        if id == 35 {
            let x = 14 + (i % 4) as i32;
            let z = [13, 14, 16, 17][i / 4];
            a.hotbar = id;
            a.hotbar_damage = m;
            a.use_face(x, 3, z, 1).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change([x, 4, z], 35, m as u8).await?;
            }
            wall.push((x, z, m as u8));
        } else {
            click(&mut a, &mut seq, 44, out).await?;
            click(&mut a, &mut seq, first, None).await?;
            saved.push((first as usize, out));
            b.equipped(a.entity, 0, (-1, 0)).await?;
        }
    }
    game.stop().await?;
    let game = Running::start(dir).await?;
    let late = Peer::join(game.addr, "Dyer").await?;
    for (x, z, m) in wall {
        let block = late.at(x, 4, z);
        assert_eq!((block.id, block.meta), (35, m));
    }
    for (slot, out) in saved {
        assert_eq!(late.initial_inventory[slot], out);
    }
    game.stop().await
}
