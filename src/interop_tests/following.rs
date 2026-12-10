//! Two keepers observe offspring, interrupt following with wheat and resume after restart.
use super::*;
use crate::{config::Mode, world::World};
use environment::{held, p, supplies};
use fastnbt::Value;

fn pasture(dir: &Path, species: &str) -> Result<()> {
    {
        let mut w = World::open(dir)?;
        let mut blocks = (4..=26)
            .flat_map(|x| (3..=14).map(move |z| (p(x, 3, z), 1, 0)))
            .collect::<Vec<_>>();
        // Keep the adult at the far end so wandering cannot carry it out of range.
        for (x, z) in [(18, 8), (20, 8), (19, 7), (19, 9)] {
            for y in [4, 5] {
                blocks.push((p(x, y, z), 20, 0));
            }
        }
        w.fixture_blocks(&blocks)?;
        supplies(&w, "keeper", [9.5, 4., 8.5], &[(280, 1, 0), (296, 1, 0)])?;
        supplies(&w, "neighbor", [14.5, 4., 5.5], &[])?;
        supplies(&w, "visitor", [15.5, 4., 11.5], &[])?;
    }
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(dir.join("region/r.0.0.mca"))?;
    let mut region = fastanvil::Region::from_stream(file)?;
    let start = if species == "Cow" { 10.61 } else { 11.5 };
    for (cx, x, age) in [(0, start, -24000), (1, 19.5, 6000)] {
        let mut root: Value = fastnbt::from_bytes(&region.read_chunk(cx, 0)?.unwrap())?;
        let Value::Compound(root_tag) = &mut root else {
            unreachable!()
        };
        let Some(Value::Compound(level)) = root_tag.get_mut("Level") else {
            unreachable!()
        };
        let animal = encounters::native_mob(
            species,
            [x, 4., 8.5],
            &[
                ("Age", Value::Int(age)),
                ("InLove", Value::Int(0)),
                (
                    "Health",
                    Value::Short(if species == "Chicken" { 4 } else { 8 }),
                ),
                ("Motion", Value::List(vec![Value::Double(0.); 3])),
                ("Rotation", Value::List(vec![Value::Float(0.); 2])),
            ],
        );
        level.insert("Entities".into(), Value::List(vec![animal]));
        region.write_chunk(cx, 0, &fastnbt::to_bytes(&root)?)?;
    }
    Ok(())
}

async fn child(peer: &mut Peer, kind: u8) -> Result<i32> {
    let one = peer.mob().await?;
    let two = peer.mob().await?;
    assert_eq!((one.kind, two.kind), (kind, kind));
    assert!(one.meta[&12] * two.meta[&12] < 0);
    Ok(if one.meta[&12] < 0 { one.id } else { two.id })
}

async fn follow(species: &str, kind: u8) -> Result<()> {
    let tmp = tempfile::tempdir()?;
    pasture(tmp.path(), species)?;
    if kind == 92
        && let Some(dest) = std::env::var_os("KOUSAKA_FOLLOWING_EXPORT")
    {
        export_region_fixture(tmp.path(), Path::new(&dest))?;
    }
    let game = Running::configured(tmp.path(), &[], Some(Mode::Survival)).await?;
    let mut a = Peer::join(game.addr, "Keeper").await?;
    let mut b = Peer::join(game.addr, "Neighbor").await?;
    let calf = child(&mut a, kind).await?;
    assert_eq!(child(&mut b, kind).await?, calf);
    for peer in [&mut a, &mut b] {
        peer.mob_position(calf, |v| v[0] >= 17 * 32).await?;
    }
    // Only the young animal is in tempting range. The adult is ten blocks away.
    held(&mut a, 1, 296, 0).await?;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    for peer in [&mut a, &mut b] {
        peer.fence().await?;
        assert!(peer.movement[&calf][0] >= 17 * 32);
    }
    // Original 1.2.5 checks the nearest player first. The closer empty-handed
    // witness has to move away before the more distant wheat holder can lure it.
    b.travel([14.5, 4., 20.5], false).await?;
    for peer in [&mut a, &mut b] {
        peer.mob_position(calf, |v| v[0] <= 12 * 32).await?;
    }
    held(&mut a, 0, 280, 0).await?;
    game.stop().await?;

    let game = Running::configured(tmp.path(), &[], Some(Mode::Survival)).await?;
    let mut a = Peer::join(game.addr, "Keeper").await?;
    let mut b = Peer::join(game.addr, "Visitor").await?;
    assert_eq!(a.initial_inventory[37], Some((296, 1, 0)));
    let calf = child(&mut a, kind).await?;
    assert_eq!(child(&mut b, kind).await?, calf);
    for peer in [&mut a, &mut b] {
        peer.mob_position(calf, |v| v[0] >= 17 * 32).await?;
    }
    game.stop().await
}

macro_rules! scenario {
    ($test:ident, $name:literal, $kind:literal) => {
        #[tokio::test]
        async fn $test() -> Result<()> {
            timeout(Duration::from_secs(30), follow($name, $kind)).await?
        }
    };
}
scenario!(piglet_follows_an_adult_across_the_chunk_edge, "Pig", 90);
scenario!(lamb_follows_an_adult_across_the_chunk_edge, "Sheep", 91);
scenario!(calf_follows_an_adult_across_the_chunk_edge, "Cow", 92);
scenario!(chick_follows_an_adult_across_the_chunk_edge, "Chicken", 93);
scenario!(
    mooshroom_calf_follows_an_adult_across_the_chunk_edge,
    "MushroomCow",
    96
);

enum Control {
    Species,
    Adult,
    Distance,
}

async fn does_not_follow(control: Control) -> Result<()> {
    let tmp = tempfile::tempdir()?;
    pasture(tmp.path(), "MushroomCow")?;
    {
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(tmp.path().join("region/r.0.0.mca"))?;
        let mut region = fastanvil::Region::from_stream(file)?;
        let cx = usize::from(matches!(control, Control::Species));
        let mut root: Value = fastnbt::from_bytes(&region.read_chunk(cx, 0)?.unwrap())?;
        let Value::Compound(root_tag) = &mut root else {
            unreachable!()
        };
        let Some(Value::Compound(level)) = root_tag.get_mut("Level") else {
            unreachable!()
        };
        let Some(Value::List(herd)) = level.get_mut("Entities") else {
            unreachable!()
        };
        let Value::Compound(animal) = &mut herd[0] else {
            unreachable!()
        };
        match control {
            Control::Species => {
                animal.insert("id".into(), Value::String("Cow".into()));
            }
            Control::Adult => {
                animal.insert("Age".into(), Value::Int(0));
            }
            Control::Distance => {
                animal.insert(
                    "Pos".into(),
                    Value::List([10.59, 4., 8.5].map(Value::Double).to_vec()),
                );
            }
        }
        region.write_chunk(cx, 0, &fastnbt::to_bytes(&root)?)?;
    }
    let game = Running::configured(tmp.path(), &[], Some(Mode::Survival)).await?;
    let mut a = Peer::join(game.addr, "Keeper").await?;
    let mut b = Peer::join(game.addr, "Neighbor").await?;
    let one = a.mob().await?;
    let two = a.mob().await?;
    let west = if one.pos[0] < two.pos[0] { one } else { two };
    b.mob().await?;
    b.mob().await?;
    // Ordinary wandering cannot cross this distance in three seconds, whereas
    // all five positive scenarios above cross it while approaching an adult.
    tokio::time::sleep(Duration::from_secs(3)).await;
    for peer in [&mut a, &mut b] {
        peer.fence().await?;
        assert!(peer.movement[&west.id][0] < 16 * 32);
    }
    game.stop().await
}

#[tokio::test]
async fn mooshroom_calf_does_not_follow_an_ordinary_cow() -> Result<()> {
    timeout(Duration::from_secs(12), does_not_follow(Control::Species)).await?
}

#[tokio::test]
async fn adult_does_not_use_the_young_animals_following_behavior() -> Result<()> {
    timeout(Duration::from_secs(12), does_not_follow(Control::Adult)).await?
}

#[tokio::test]
async fn calf_does_not_start_following_beyond_the_observed_horizontal_search() -> Result<()> {
    timeout(Duration::from_secs(12), does_not_follow(Control::Distance)).await?
}
