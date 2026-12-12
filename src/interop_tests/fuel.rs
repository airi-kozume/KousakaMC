//! Fuel-slot behavior observed with tests/reference_gameplay.py --furnace-fuels.
use super::{
    environment::{p, supplies},
    *,
};
use crate::{config::Mode, world::World};

#[test]
fn wood_block_ids_and_inventory_items_are_distinct() {
    for id in [5, 17, 25, 47, 53, 54, 58, 63, 64, 68, 72, 84, 85, 96, 107] {
        assert_eq!(crate::world::fuel(id), 300, "block {id}");
    }
    for id in [
        26, 35, 43, 44, 50, 65, 69, 268, 269, 270, 271, 290, 323, 324, 333,
    ] {
        assert_eq!(crate::world::fuel(id), 0, "item {id}");
    }
}

#[tokio::test]
async fn wood_fuel_and_lava_bucket_consumption_survive_restart() -> Result<()> {
    timeout(Duration::from_secs(35), async {
        let dir = tempfile::tempdir()?;
        let trials = [
            (327, 20000),
            (25, 300),
            (72, 300),
            (84, 300),
            (324, 0),
            (44, 0),
        ];
        let items = trials.map(|(id, _)| (id, 1, if id == 44 { 2 } else { 0 }));
        {
            let mut world = World::open_mode(dir.path(), Some(Mode::Survival))?;
            world.fixture_blocks(&(7..13).map(|x| (p(x, 4, 8), 61, 2)).collect::<Vec<_>>())?;
            supplies(&world, "stoker", [9.5, 4., 10.5], &items)?;
            supplies(&world, "glazier", [10.5, 4., 10.5], &[(12, 1, 0); 6])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Glazier").await?;
        let mut b = Peer::join(game.addr, "Stoker").await?;
        for (index, (id, total)) in trials.into_iter().enumerate() {
            let pos = [7 + index as i32, 4, 8];
            let (wa, _) = a.open_container(pos, 2, 3).await?;
            let (wb, _) = b.open_container(pos, 2, 3).await?;
            let slot = 30 + index as i16;
            let sand = Some((12, 1, 0));
            let fuel = Some(items[index]);
            assert_eq!(a.click(wa, slot, 1, sand, false).await?.2, sand);
            assert!(a.click(wa, 0, 2, None, false).await?.0);
            assert_eq!(b.click(wb, slot, 1, fuel, false).await?.2, fuel);
            assert!(b.click(wb, 1, 2, None, false).await?.0);
            for (peer, w) in [(&mut a, wa), (&mut b, wb)] {
                if total > 0 {
                    peer.expect_change(pos, 62, 2).await?;
                }
                peer.fence().await?;
                assert_eq!(
                    peer.properties.get(&(w, 2)).copied().unwrap_or_default(),
                    total,
                    "fuel {id}"
                );
                peer.socket.write_all(&[0x65, w]).await?;
                peer.hotbar = -1;
            }
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Glazier").await?;
        let mut b = Peer::join(game.addr, "Stoker").await?;
        for (index, (id, total)) in trials.into_iter().enumerate() {
            let x = 7 + index as i32;
            for peer in [&mut a, &mut b] {
                assert_eq!(
                    peer.at(x, 4, 8).id,
                    if total > 0 { 62 } else { 61 },
                    "fuel {id}"
                );
                let (w, slots) = peer.open_container([x, 4, 8], 2, 3).await?;
                assert_eq!(slots[1], (total == 0).then_some(items[index]), "fuel {id}");
                peer.socket.write_all(&[0x65, w]).await?;
            }
        }
        game.stop().await
    })
    .await?
}
