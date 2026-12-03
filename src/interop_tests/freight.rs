//! Two Survivors handle the same cargo before and after a trip and restart.
use super::*;
use crate::{config::Mode, world::World};
use environment::{p, supplies};

pub(super) async fn open(peer: &mut Peer, cart: i32) -> Result<(u8, Vec<Stack>)> {
    peer.use_entity(cart).await?;
    peer.packet(0x64).await?;
    let w = peer.socket.read_u8().await?;
    assert_eq!(peer.socket.read_u8().await?, 0);
    assert_eq!(text(&mut peer.socket).await?, "container.minecart");
    assert_eq!(peer.socket.read_u8().await?, 27);
    peer.packet(0x68).await?;
    Ok((w, peer.contents(w).await?))
}

#[tokio::test]
async fn a_reader_can_unload_from_seven_point_nine_blocks_and_loses_access_on_the_next_step()
-> Result<()> {
    timeout(Duration::from_secs(16), async {
        let temp = tempfile::tempdir()?;
        let game = Running::start(temp.path()).await?;
        let mut a = Peer::join(game.addr, "Handler").await?;
        let mut b = Peer::join(game.addr, "Lookout").await?;
        a.travel([14.5, 4., 11.5], false).await?;
        b.travel([17.5, 4., 13.5], false).await?;
        redstone::place(&mut a, 66, [14, 3, 9], 1).await?;
        a.select(342, 0).await?;
        a.use_face(14, 4, 9, 1).await?;
        let cart = a.object(11, 0).await?;
        assert_eq!(b.object(11, 0).await?.id, cart.id);
        let goods = (35, 4, 14);
        a.set_stack(37, goods.0, goods.1, goods.2).await?;
        let (wa, _) = open(&mut a, cart.id).await?;
        assert!(a.click(wa, 55, 1, Some(goods), false).await?.0);
        assert!(a.click(wa, 26, 2, None, false).await?.0);
        a.travel([22.4, 4., 9.5], false).await?;
        assert_eq!(a.click(wa, 26, 3, Some(goods), false).await?.2, Some(goods));
        a.travel([22.49, 4., 9.5], false).await?;
        a.closed(wa).await?;
        let item = a.spawned_item(goods).await?;
        assert_eq!(item.1, [719, 170, 304]);
        assert_eq!(b.spawned_item(goods).await?, item);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn breaking_a_loaded_cart_releases_freight_across_the_seam_and_tosses_the_readers_cursor()
-> Result<()> {
    use fastnbt::Value;
    timeout(Duration::from_secs(22), async {
        let temp = tempfile::tempdir()?;
        let green = (35, 53, 13);
        let blue = (35, 45, 11);
        {
            let mut w = World::open(temp.path())?;
            w.fixture_blocks(&[(p(15, 4, 15), 66, 1), (p(16, 4, 15), 66, 1)])?;
            supplies(&w, "foreman", [15., 4., 12.5], &[green, blue])?;
            supplies(&w, "clerk", [15., 4., 18.5], &[])?;
        }
        encounters::seed_entities(
            temp.path(),
            vec![encounters::native_mob(
                "Minecart",
                [15.99, 4.5, 15.5],
                &[
                    ("Type", Value::Int(1)),
                    (
                        "Motion",
                        Value::List([0., 0., 0.].map(Value::Double).to_vec()),
                    ),
                    ("Items", Value::List(Vec::new())),
                ],
            )],
        )?;
        let game = Running::configured(temp.path(), &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Foreman").await?;
        let mut b = Peer::join(game.addr, "Clerk").await?;
        let cart = a.object(11, 0).await?;
        let (wa, _) = open(&mut a, cart.id).await?;
        let (wb, _) = open(&mut b, cart.id).await?;
        assert!(a.click(wa, 54, 1, Some(green), false).await?.0);
        assert!(a.click(wa, 0, 2, None, false).await?.0);
        assert!(a.click(wa, 55, 3, Some(blue), false).await?.0);
        assert!(a.click(wa, 26, 4, None, false).await?.0);
        loop {
            b.packet(0x68).await?;
            if b.contents(wb).await?[26] == Some(blue) {
                break;
            }
        }
        assert_eq!(b.click(wb, 26, 5, Some(blue), false).await?.2, Some(blue));
        a.socket.write_all(&[0x65, wa]).await?;
        for _ in 0..6 {
            a.attack(cart.id).await?;
        }
        b.closed(wb).await?;
        let cursor_drop = a.spawned_item(blue).await?;
        assert_eq!(cursor_drop.1, [480, 170, 592]);
        assert_eq!(b.spawned_item(blue).await?, cursor_drop);
        let mut counted = 0;
        let mut foreman = std::collections::BTreeSet::new();
        let mut clerk = std::collections::BTreeSet::new();
        while counted < green.1 {
            let (id, stack) = a.drop_of_kind(35).await?;
            assert!(stack.2 == 13 && (1..=30).contains(&stack.1));
            let observed = b.spawned_item(stack).await?;
            assert!(foreman.insert((id, stack)));
            assert!(clerk.insert((observed.0, stack)));
            assert!(observed.1[0] >= 16 * 32);
            counted += stack.1;
        }
        assert_eq!(counted, green.1);
        assert_eq!(foreman, clerk);
        for kind in [328, 54] {
            let drop = a.spawned_item((kind, 1, 0)).await?;
            assert_eq!(drop, b.spawned_item((kind, 1, 0)).await?);
            assert_eq!(drop.1, cart.pos);
        }
        game.stop().await?;
        let w = World::open(temp.path())?;
        for name in ["foreman", "clerk"] {
            let (_, state) = w.player(name)?.unwrap();
            assert!(state.cursor.is_none());
            assert!(!state.slots.iter().flatten().any(|s| s.id == 35));
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn a_train_carries_the_last_shared_slot_past_a_reader_and_resumes_at_the_depot() -> Result<()>
{
    timeout(Duration::from_secs(25), async {
        let temp = tempfile::tempdir()?;
        let dir = temp.path().join("freight");
        let imported = std::env::var_os("KOUSAKA_QA_ORIGINAL_FREIGHT");
        let (x, z) = if let Some(source) = &imported {
            export_region_fixture(Path::new(source), &dir)?;
            (1032, 1032)
        } else {
            let mut w = World::open_mode(&dir, Some(Mode::Survival))?;
            let mut tracks: Vec<_> = (0..15)
                .map(|dx| (p(14 + dx, 4, 9), if dx < 9 { 27 } else { 66 }, 1))
                .collect();
            tracks.extend([
                (p(13, 4, 9), 1, 0),
                (p(29, 4, 9), 1, 0),
                (p(14, 4, 10), 69, 5),
            ]);
            w.fixture_blocks(&tracks)?;
            (14, 9)
        };
        let cx = f64::from(x) + 0.5;
        let cz = f64::from(z) + 0.5;
        let load = (35, 45, 11);
        let supplies_to_load = [(342, 1, 0), load];
        {
            let w = World::open(&dir)?;
            supplies(
                &w,
                "loader",
                [cx - 0.5, 4., cz + 2.],
                if imported.is_some() {
                    &[]
                } else {
                    &supplies_to_load
                },
            )?;
            supplies(&w, "reader", [cx + 0.5, 4., cz - 2.5], &[])?;
        }
        let game = Running::configured(&dir, &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Loader").await?;
        let mut b = Peer::join(game.addr, "Reader").await?;
        if imported.is_none() {
            a.use_face(x, 4, z, 1).await?;
        }
        let car = a.object(11, 0).await?;
        assert_eq!(b.object(11, 0).await?.id, car.id);
        let (wa, slots) = open(&mut a, car.id).await?;
        let (wb, other) = open(&mut b, car.id).await?;
        if imported.is_some() {
            assert_eq!(slots[26], Some(load));
            assert_eq!(other[26], Some(load));
        } else {
            assert_eq!(slots[55], Some(load));
            assert!(a.click(wa, 55, 1, Some(load), false).await?.0);
            assert!(a.click(wa, 26, 2, None, false).await?.0);
            loop {
                b.packet(0x68).await?;
                if b.contents(wb).await?[26] == Some(load) {
                    break;
                }
            }
        }
        a.socket.write_all(&[0x65, wa]).await?;
        a.use_face(x, 4, z + 1, 1).await?;
        b.closed(wb).await?;
        for peer in [&mut a, &mut b] {
            peer.mob_position(car.id, |pos| pos[0] == (x + 15) * 32 - 16)
                .await?;
        }
        game.stop().await?;
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_FREIGHT_EXPORT") {
            export_region_fixture(&dir, Path::new(&dest))?;
        }
        let game = Running::configured(&dir, &[], Some(Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Loader").await?;
        let mut b = Peer::join(game.addr, "Reader").await?;
        for peer in [&mut a, &mut b] {
            for dx in [4., 8., 12., 14.] {
                peer.travel([cx + dx, 4., cz + 2.0], false).await?;
            }
            peer.fence().await?;
        }
        let car = a.object(11, 0).await?;
        let (wa, slots) = open(&mut a, car.id).await?;
        let (wb, other) = open(&mut b, car.id).await?;
        assert_eq!(slots[26], Some(load));
        assert_eq!(other[26], Some(load));
        let (one, two) = tokio::join!(
            a.click_mode(wa, 26, 7, Some(load), false, true),
            b.click_mode(wb, 26, 7, Some(load), false, true)
        );
        assert_ne!(one?.0, two?.0);
        game.stop().await?;
        let game = Running::configured(&dir, &[], Some(Mode::Survival)).await?;
        let mut total = 0;
        for name in ["Loader", "Reader"] {
            let mut peer = Peer::join(game.addr, name).await?;
            total += peer
                .initial_inventory
                .iter()
                .flatten()
                .filter(|s| s.0 == 35 && s.2 == 11)
                .map(|s| i32::from(s.1))
                .sum::<i32>();
            let car = peer.object(11, 0).await?;
            assert!(
                open(&mut peer, car.id).await?.1[..27]
                    .iter()
                    .all(Option::is_none)
            );
        }
        assert_eq!(total, 45);
        game.stop().await
    })
    .await?
}
