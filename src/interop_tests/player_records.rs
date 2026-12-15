//! Independent inspection of player records before and after live session edits.
use super::*;
use crate::inventory::{Item, PlayerState};
use fastnbt::{IntArray, Value};
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use std::{
    collections::HashMap,
    fs::File,
    io::{Read, Write},
};

type Record = HashMap<String, Value>;

fn record(dir: &Path, name: &str) -> Result<Record> {
    let file = File::open(dir.join(format!("kousaka-players/ely.by/player-{name}.dat")))?;
    let mut buf = Vec::new();
    GzDecoder::new(file).read_to_end(&mut buf)?;
    Ok(fastnbt::from_bytes(&buf)?)
}

#[tokio::test]
async fn player_extensions_survive_a_journaled_build_death_and_restart() -> Result<()> {
    timeout(Duration::from_secs(30), async {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        let mut inv = PlayerState::empty();
        inv.slots[36] = Some(Item::new(4, 2, 0));
        survival::fixture(dir, vec![("mason", inv), ("witness", PlayerState::empty())])?;
        let extension = Value::Compound(Record::from([
            (
                "Trail".into(),
                Value::IntArray(IntArray::new(vec![7, -93, 41])),
            ),
            ("Health".into(), Value::String("nested".into())),
        ]));
        let mut original = record(dir, "mason")?;
        original.insert("ForeignData".into(), extension.clone());
        original.remove("FallDistance");
        let out = File::create(dir.join("kousaka-players/ely.by/player-mason.dat"))?;
        let mut gz = GzEncoder::new(out, Compression::fast());
        gz.write_all(&fastnbt::to_bytes(&original)?)?;
        drop(gz.finish()?);
        {
            let w = crate::world::World::open(dir)?;
            let (_, loaded) = w.player("mason")?.unwrap();
            assert_eq!(loaded.extra.len(), 1, "{:?}", loaded.extra);
            assert!(w.player("witness")?.unwrap().1.extra.is_empty());
        }
        let game = Running::start(dir).await?;
        let mut a = Peer::join(game.addr, "Mason").await?;
        let mut b = Peer::join(game.addr, "Witness").await?;
        a.use_face(10, 3, 8, 1).await?;
        b.expect_change([10, 4, 8], 4, 0).await?;
        a.fence().await?;
        let built = record(dir, "mason")?;
        assert_eq!(built.get("ForeignData"), Some(&extension));
        assert_eq!(built["FallDistance"], Value::Float(0.));
        assert_eq!(built["Health"], Value::Short(20));
        tokio::time::sleep(Duration::from_millis(3150)).await;
        a.chat("/kill").await?;
        b.status(a.entity, 2).await?;
        a.status(a.entity, 2).await?;
        assert_eq!(a.health().await?.0, -980);
        survival::respawn_flat(&mut a).await?;
        game.stop().await?;
        let game = Running::start(dir).await?;
        let mut a = Peer::join(game.addr, "Mason").await?;
        let b = Peer::join(game.addr, "Witness").await?;
        assert_eq!(a.hotbar, -1);
        assert_eq!(b.at(10, 4, 8).id, 4);
        a.fence().await?;
        game.stop().await?;
        assert_eq!(record(dir, "mason")?.get("ForeignData"), Some(&extension));
        assert!(!record(dir, "witness")?.contains_key("ForeignData"));
        Ok(())
    })
    .await?
}
