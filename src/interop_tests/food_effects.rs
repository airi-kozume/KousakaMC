//! Shared meals and status effects in an isolated Survival world.
use super::*;
use crate::{
    config::Mode,
    inventory::{Item, PlayerState},
    play::Pose,
    world::World,
};

fn diner(w: &World, name: &str, x: f64, food: i32, items: &[i16]) -> Result<()> {
    let mut state = PlayerState::empty();
    state.life.health = if food == 20 { 20 } else { 12 };
    state.life.food = food;
    state.life.saturation = if food == 20 { 5. } else { 0. };
    for (i, &id) in items.iter().enumerate() {
        state.slots[36 + i] = Some(Item::new(id, 1, 0));
    }
    w.save_player(
        name,
        &Pose {
            pos: [x, 4., 8.5],
            look: [0.; 2],
        },
        &state,
    )
}

async fn consume(a: &mut Peer, slot: u8, id: i16) -> Result<()> {
    environment::held(a, slot, id, 0).await?;
    a.use_face(-1, 255, -1, 255).await?;
    a.packet(0x68).await?;
    let slots = a.contents(0).await?;
    assert_eq!(
        slots[36 + slot as usize],
        (id == 335).then_some((325, 1, 0))
    );
    a.fence().await
}

#[tokio::test]
async fn spider_eyes_poison_and_golden_apples_heal_even_when_full() -> Result<()> {
    timeout(Duration::from_secs(35), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            diner(&w, "eater", 8.5, 9, &[375, 322])?;
            diner(&w, "guest", 10.5, 20, &[322])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Eater").await?;
        let mut b = Peer::join(game.addr, "Guest").await?;
        consume(&mut a, 0, 375).await?;
        assert_eq!(a.potions[&(a.entity, 19)], (0, 100));
        assert_eq!(a.vitals.unwrap().1, 11);
        assert!((a.vitals.unwrap().2 - 3.2).abs() < 0.001);
        b.field(a.entity, 8, 5149489).await?;
        b.field(a.entity, 8, 0).await?;
        a.fence().await?;
        let hurt = a.vitals.unwrap().0;
        assert!((8..=9).contains(&hurt));
        assert!(a.potions.is_empty());
        tokio::try_join!(consume(&mut a, 1, 322), consume(&mut b, 0, 322))?;
        for peer in [&a, &b] {
            assert_eq!(peer.potions[&(peer.entity, 10)], (0, 100));
        }
        assert_eq!(b.vitals.unwrap().2, 5.);
        a.field(b.entity, 8, 13458603).await?;
        b.field(a.entity, 8, 13458603).await?;
        a.field(b.entity, 8, 0).await?;
        b.field(a.entity, 8, 0).await?;
        game.stop().await?;
        let w = World::open(dir.path())?;
        let (_, eater) = w.player("eater")?.unwrap();
        let (_, guest) = w.player("guest")?.unwrap();
        assert_eq!(eater.life.health, hurt + 4);
        assert_eq!((eater.life.food, guest.life.food), (15, 20));
        assert!((eater.life.saturation - 12.8).abs() < 0.001);
        assert!((guest.life.saturation - 14.6).abs() < 0.001);
        assert!(guest.slots[36].is_none());
        Ok(())
    })
    .await?
}

#[tokio::test]
async fn hunger_can_follow_either_meat_and_milk_removes_it() -> Result<()> {
    timeout(Duration::from_secs(36), async {
        let dir = tempfile::tempdir()?;
        {
            let w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            diner(&w, "eater", 8.5, 1, &[365, 365, 335, 367, 367, 319])?;
            diner(&w, "guest", 10.5, 20, &[])?;
        }
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Eater").await?;
        let mut b = Peer::join(game.addr, "Guest").await?;
        for (slot, id, food) in [(0, 365, 5), (3, 367, 13)] {
            // First two draws are 87 and 4, spanning both risk thresholds.
            game.state.upgrade().unwrap().seed_food(7);
            consume(&mut a, slot, id).await?;
            assert!(a.potions.is_empty());
            consume(&mut a, slot + 1, id).await?;
            assert_eq!(a.potions[&(a.entity, 17)], (0, 600));
            assert_eq!(a.vitals.unwrap().1, food);
            b.field(a.entity, 8, 5797459).await?;
            if slot == 0 {
                consume(&mut a, 2, 335).await?;
                b.field(a.entity, 8, 0).await?;
                assert!(a.potions.is_empty());
            }
        }
        let before = a.vitals.unwrap().2;
        assert!((before - 4.).abs() < 0.001);
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Eater").await?;
        let mut b = Peer::join(game.addr, "Guest").await?;
        assert!((500..=600).contains(&a.active_potion(17).await?.1));
        b.field(a.entity, 8, 5797459).await?;
        let (_, food, sat) = a.health().await?;
        assert_eq!(food, 13);
        assert!((sat - 3.).abs() < 0.001);
        consume(&mut a, 5, 319).await?;
        assert_eq!(a.vitals.unwrap().1, 16);
        assert!((a.vitals.unwrap().2 - 4.8).abs() < 0.001);
        game.stop().await
    })
    .await?
}
