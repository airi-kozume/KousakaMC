//! Two Survival players bake, share and preserve food across clean restarts.
use super::{
    environment::{held, p},
    *,
};
use crate::{
    config::Mode,
    inventory::{Item, PlayerState},
    play::Pose,
    world::World,
};

fn kitchen(dir: &Path, items: &[(i16, i16)], food: i32) -> Result<()> {
    let mut w = World::open_mode(dir, Some(Mode::Survival))?;
    w.fixture_blocks(&[
        (p(13, 4, 8), 58, 0),
        (p(12, 5, 10), 1, 0),
        (p(13, 4, 10), 20, 0),
        (p(16, 4, 6), 1, 0),
        (p(16, 5, 6), 1, 0),
    ])?;
    for (name, x) in [("baker", 14.5), ("helper", 16.5)] {
        let mut state = PlayerState::empty();
        state.life.food = food;
        state.life.saturation = 0.;
        if name == "baker" {
            state.slots[36] = Some(Item::new(58, 1, 0));
            for (i, &(id, m)) in items.iter().enumerate() {
                state.slots[9 + i] = Some(Item::new(id, 1, m));
            }
        }
        w.save_player(
            name,
            &Pose {
                pos: [x, 4., 8.5],
                look: [0., 0.],
            },
            &state,
        )?;
    }
    Ok(())
}

async fn bake(shift: bool, cookies: bool) -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    let supplies: &[(i16, i16)] = if cookies {
        &[(296, 0), (351, 3), (296, 0), (338, 0), (351, 4)]
    } else {
        &[
            (335, 0),
            (335, 0),
            (335, 0),
            (353, 0),
            (344, 0),
            (353, 0),
            (296, 0),
            (296, 0),
            (296, 0),
        ]
    };
    kitchen(dir, supplies, if cookies { 6 } else { 14 })?;
    let game = Running::start(dir).await?;
    let mut a = Peer::join(game.addr, "Baker").await?;
    let mut b = Peer::join(game.addr, "Helper").await?;
    held(&mut a, 8, -1, 0).await?;
    let (w, _) = a.open_container([13, 4, 8], 1, 9).await?;
    let mut inputs = vec![];
    if cookies {
        inputs.extend([
            (13, Some((338, 1, 0))),
            (5, None),
            (0, Some((353, 1, 0))),
            (13, None),
        ]);
    }
    for (i, &(id, m)) in supplies
        .iter()
        .take(if cookies { 3 } else { 9 })
        .enumerate()
    {
        inputs.extend([(10 + i as i16, Some((id, 1, m))), (1 + i as i16, None)]);
    }
    if cookies {
        // Substitute lapis in the middle, check for an empty output and restore cocoa.
        inputs.extend([
            (14, Some((351, 1, 4))),
            (2, Some((351, 1, 3))),
            (14, None),
            (0, None),
            (14, Some((351, 1, 3))),
            (2, Some((351, 1, 4))),
            (14, None),
        ]);
    }
    for (seq, (slot, predicted)) in inputs.into_iter().enumerate() {
        assert!(a.click(w, slot, seq as i16 + 1, predicted, false).await?.0);
    }
    let output = if cookies { (357, 8, 0) } else { (354, 1, 0) };
    let (accepted, slots, cursor) = a.click_mode(w, 0, 19, Some(output), false, shift).await?;
    assert!(accepted);
    assert!(slots[..10].iter().all(Option::is_none));
    if cookies {
        assert_eq!(slots[13], Some((353, 1, 0)));
    } else {
        assert_eq!(slots[38..=40], [Some((325, 1, 0)); 3]);
    }
    if shift {
        assert_eq!(slots[45], Some(output));
        assert!(cursor.is_none());
    } else {
        assert_eq!(cursor, Some(output));
        assert!(a.click(w, 45, 20, None, false).await?.0);
    }
    b.equipped(a.entity, 0, (output.0, 0)).await?;
    a.socket.write_all(&[0x65, w]).await?;
    held(&mut a, 8, output.0, 0).await?;
    if cookies {
        a.use_face(-1, 255, -1, 255).await?;
        let (_, food, sat) = a.health().await?;
        assert_eq!(food, 7);
        assert!((sat - 0.2).abs() < 0.001);
    } else {
        a.use_face(16, 5, 6, 4).await?; // no floor
        a.use_face(16, 3, 6, 1).await?; // occupied cell
        a.use_face(15, 3, 8, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([15, 4, 8], 92, 0).await?;
            assert_eq!(peer.at(15, 5, 6).id, 0);
            assert_eq!(peer.at(16, 4, 6).id, 1);
        }
        held(&mut a, 8, -1, 0).await?;
        for bite in 1..=4 {
            share(&mut a, &mut b, bite).await?;
        }
    }
    game.stop().await?;
    let game = Running::start(dir).await?;
    let mut a = Peer::join(game.addr, "Baker").await?;
    let mut b = Peer::join(game.addr, "Helper").await?;
    if cookies {
        assert_eq!(a.initial_inventory[12], Some((353, 1, 0)));
        assert_eq!(a.initial_inventory[44], Some((357, 7, 0)));
    } else {
        assert_eq!(a.initial_inventory[37..40], [Some((325, 1, 0)); 3]);
        assert_eq!(a.initial_inventory[44], None);
        for peer in [&mut a, &mut b] {
            assert_eq!(peer.at(15, 4, 8).meta, 4);
            held(peer, 8, -1, 0).await?;
        }
        for bite in 5..=6 {
            share(&mut a, &mut b, bite).await?;
        }
    }
    game.stop().await
}

async fn share(a: &mut Peer, b: &mut Peer, bite: u8) -> Result<()> {
    let (actor, watcher) = if bite % 2 == 1 { (a, b) } else { (b, a) };
    actor.use_face(15, 4, 8, 1).await?;
    let (_, food, sat) = actor.health().await?;
    let servings = bite.div_ceil(2);
    assert_eq!(food, 14 + 2 * i16::from(servings));
    assert!((sat - 0.4 * f32::from(servings)).abs() < 0.001);
    let (id, m) = if bite == 6 { (0, 0) } else { (92, bite) };
    for peer in [actor, watcher] {
        peer.expect_change([15, 4, 8], id, m).await?;
    }
    Ok(())
}

#[tokio::test]
async fn bakers_recover_milk_buckets_and_share_six_slices() -> Result<()> {
    timeout(Duration::from_secs(16), bake(false, false)).await?
}

#[tokio::test]
async fn shift_crafting_returns_the_same_three_empty_buckets() -> Result<()> {
    timeout(Duration::from_secs(16), bake(true, false)).await?
}

#[tokio::test]
async fn bake_eight_cookies_eat_one_and_refine_cane() -> Result<()> {
    timeout(Duration::from_secs(16), bake(false, true)).await?
}

#[tokio::test]
async fn cake_accepts_a_low_ceiling_and_glass_but_breaks_on_support_loss() -> Result<()> {
    timeout(Duration::from_secs(16), async {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        kitchen(dir, &[], 18)?;
        let w = World::open(dir)?;
        let (pos, mut inv) = w.player("baker")?.unwrap();
        inv.slots[37] = Some(Item::new(354, 1, 0));
        inv.slots[38] = Some(Item::new(354, 1, 0));
        w.save_player("baker", &pos, &inv)?;
        drop(w);
        let game = Running::start(dir).await?;
        let mut a = Peer::join(game.addr, "Baker").await?;
        let mut b = Peer::join(game.addr, "Helper").await?;
        for (slot, x, y) in [(1, 12, 4), (2, 13, 5)] {
            held(&mut a, slot, 354, 0).await?;
            a.use_face(x, y - 1, 10, 1).await?;
            b.expect_change([x, i32::from(y), 10], 92, 0).await?;
        }
        held(&mut a, 8, -1, 0).await?;
        a.dig(12, 4, 10).await?;
        assert_eq!(a.health().await?.1, 20);
        b.expect_change([12, 4, 10], 92, 1).await?;
        a.dig_status(12, 4, 10, 1).await?;
        a.use_face(12, 4, 10, 1).await?;
        a.fence().await?;
        b.fence().await?;
        assert_eq!(b.at(12, 4, 10).meta, 1);
        a.dig(13, 4, 10).await?;
        tokio::time::sleep(Duration::from_millis(500)).await;
        a.dig_status(13, 4, 10, 2).await?;
        b.expect_change([13, 5, 10], 0, 0).await?;
        b.fence().await?;
        assert!(!b.saw_drop(354));
        game.stop().await
    })
    .await?
}

// Two drops per edge of the remaining slice. The first should land on
// grass, the second should touch the cake by 0.0001 blocks.
const MARKERS: [i16; 8] = [260, 262, 263, 264, 265, 266, 318, 331];
fn cake_course(dir: &Path) -> Result<()> {
    use fastnbt::Value;
    let mut w = World::open(dir)?;
    let mut terrain = vec![];
    let mut items = vec![];
    for bites in 0..6 {
        let x = 2 + 2 * i32::from(bites);
        for z in [2, 8] {
            terrain.push((p(x, 4, z), 92, bites));
        }
        let left = f64::from(x) + f64::from(bites) / 8.;
        for (index, kind) in MARKERS.into_iter().enumerate() {
            let d = if index & 1 == 0 { 0.0626 } else { 0.0624 };
            let center = f64::from(x) + 0.8125;
            let pos = match index / 2 {
                0 => [left - d, 7., 8.5],
                1 => [f64::from(x) + 1. + d, 7., 8.5],
                2 => [center, 7., 8. - d],
                _ => [center, 7., 9. + d],
            };
            items.push(encounters::native_mob(
                "Item",
                pos,
                &[
                    ("Motion", Value::List(vec![Value::Double(0.); 3])),
                    ("Rotation", Value::List(vec![Value::Float(0.); 2])),
                    (
                        "Item",
                        Value::Compound(Item::new(kind, 1, 0).native_stack()?),
                    ),
                    ("Health", Value::Short(5)),
                    ("Age", Value::Short(30)),
                ],
            ));
        }
    }
    w.fixture_blocks(&terrain)?;
    environment::supplies(&w, "baker", [2.5, 4., 0.5], &[])?;
    environment::supplies(&w, "watcher", [5.5, 4., 0.5], &[])?;
    drop(w);
    encounters::seed_entities(dir, items)?;
    if let Some(out) = std::env::var_os("KOUSAKA_QA_SHAPES") {
        export_region_fixture(dir, &Path::new(&out).join("92"))?;
    }
    Ok(())
}

#[tokio::test]
async fn cake_boundaries_follow_each_of_the_six_servings() -> Result<()> {
    timeout(Duration::from_secs(22), async {
        let dir = tempfile::tempdir()?;
        cake_course(dir.path())?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Baker").await?;
        tokio::time::sleep(Duration::from_millis(1700)).await;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        for peer in [&mut a, &mut b] {
            for (edge, kind) in MARKERS.into_iter().enumerate() {
                let mut heights = [0; 6];
                for (id, _, _) in peer.expect_drops(kind, 6).await? {
                    let [x, y, _] = peer.movement[&id];
                    heights[((x + 16) / 64 - 1) as usize] = y;
                }
                assert_eq!(
                    heights,
                    [if edge % 2 == 0 { 132 } else { 146 }; 6],
                    "kind {kind}"
                );
            }
        }
        for bites in 0..6 {
            let base = 2. + 2. * f64::from(bites);
            let x = base + f64::from(bites) / 8. - 0.175;
            for (pos, reject) in [
                ([x - 0.0001, 4., 2.5], false),
                ([x + 0.0001, 4., 2.5], true),
                ([base + 0.8125, 4.4375, 2.5], false),
                ([base + 0.8125, 4.3751, 2.5], false),
                ([base + 0.8125, 4.3749, 2.5], true),
                ([base + 0.8125, 4., 1.5], false),
            ] {
                let before = a.corrections;
                a.step(pos, true).await?;
                a.fence().await?;
                assert_eq!(
                    a.corrections,
                    before + usize::from(reject),
                    "bite {bites} at {pos:?}"
                );
                if !reject && pos[1] != 4.3751 {
                    b.mob_position(a.entity, |p| p == pos.map(|v| (v * 32.).floor() as i32))
                        .await?;
                }
            }
        }
        a.step([12.8125, 4.4375, 2.5], true).await?;
        a.fence().await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let a = Peer::join(game.addr, "Baker").await?;
        assert_eq!(a.entry_y, 4.4375);
        assert_eq!(a.at(12, 4, 2).meta, 5);
        game.stop().await
    })
    .await?
}
