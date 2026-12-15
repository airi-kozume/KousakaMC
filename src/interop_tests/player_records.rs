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

fn original_fixture(dir: &Path, pilot: bool) -> Result<std::path::PathBuf> {
    use fastnbt::nbt;
    let file = if pilot { "Watcher.dat" } else { "QA.dat" };
    if let Some(base) = std::env::var_os("KOUSAKA_ORIGINAL_PLAYERS") {
        return Ok(Path::new(&base).join(file));
    }
    let path = dir.join(file);
    let mut data = Record::from([
        (
            "Pos".into(),
            Value::List(vec![
                Value::Double(if pilot { 1035.5 } else { 1032.5 }),
                Value::Double(4.),
                Value::Double(1032.5),
            ]),
        ),
        (
            "Rotation".into(),
            Value::List(vec![Value::Float(0.), Value::Float(0.)]),
        ),
        ("Dimension".into(), Value::Int(0)),
        ("playerGameType".into(), Value::Int(i32::from(pilot))),
        ("abilities".into(), nbt!({"flying":i8::from(pilot)})),
    ]);
    let items = if pilot {
        vec![Item::new(5, 1, 0).native(8)?]
    } else {
        data.insert("SpawnX".into(), Value::Int(1030));
        data.insert("SpawnY".into(), Value::Int(4));
        data.insert("SpawnZ".into(), Value::Int(1030));
        data.insert(
            "ActiveEffects".into(),
            nbt!([{"Id":15_i8,"Amplifier":0_i8,"Duration":1579}]),
        );
        vec![
            nbt!({"Slot":0_i8,"id":279_i16,"Count":1_i8,"Damage":7_i16,
            "tag":{"Foreign":12529,"ench":[{"id":33_i16,"lvl":1_i16,"Foreign":12529}]}}),
            Item::new(4, 1, 0).native(9)?,
            Item::new(313, 1, 0).native(100)?,
        ]
    };
    data.insert("Inventory".into(), Value::List(items));
    let mut gz = GzEncoder::new(File::create(&path)?, Compression::fast());
    gz.write_all(&fastnbt::to_bytes(&data)?)?;
    gz.finish()?;
    Ok(path)
}

#[tokio::test]
async fn explicit_player_import_remaps_slots_and_keeps_server_authority_after_restart() -> Result<()>
{
    use crate::{config::Mode, world::World};
    timeout(Duration::from_secs(35), async {
        let tmp = tempfile::tempdir()?;
        let qa = original_fixture(tmp.path(), false)?;
        let watcher = original_fixture(tmp.path(), true)?;
        let original = std::fs::read(&qa)?;
        let dir = tmp.path().join("survival");
        {
            let w = World::open_mode(&dir, Some(Mode::Survival))?;
            assert!(w.import_player(&qa, "../escape").is_err());
            w.import_player(&qa, "Miner")?;
            assert!(w.import_player(&watcher, "MINER").is_err());
            w.import_player(&watcher, "Neighbor")?;
            let (_, inv) = w.player("miner")?.unwrap();
            assert_eq!(inv.bed_spawn, Some(environment::p(1030, 4, 1030)));
            assert_eq!(inv.slots[36].as_ref().unwrap().enchantment(33), 1);
            assert!(w.player("qa")?.is_none());
        }
        let game = Running::start(&dir).await?;
        let mut a = Peer::join(game.addr, "Miner").await?;
        let mut b = Peer::join(game.addr, "Neighbor").await?;
        assert_eq!(a.pos, [1032.5, 4., 1032.5]);
        assert_eq!(b.pos, [1035.5, 4., 1032.5]);
        assert_eq!(a.initial_inventory[36], Some((279, 1, 7)));
        assert_eq!(a.initial_inventory[8], Some((313, 1, 0)));
        assert_eq!(a.initial_inventory[9], Some((4, 1, 0)));
        assert_eq!(b.initial_inventory[44], Some((5, 1, 0)));
        assert!(!b.flying && b.mode == 0);
        let (amp, duration) = a.active_potion(15).await?;
        assert!(amp == 0 && duration > 0);
        environment::held(&mut b, 8, 5, 0).await?;
        b.use_face(1034, 3, 1032, 1).await?;
        a.expect_change([1034, 4, 1032], 5, 0).await?;
        game.stop().await?;
        let game = Running::start(&dir).await?;
        let a = Peer::join(game.addr, "Miner").await?;
        let b = Peer::join(game.addr, "Neighbor").await?;
        assert_eq!(a.at(1034, 4, 1032).id, 5);
        assert_eq!(b.initial_inventory[44], None);
        assert_eq!(a.initial_inventory[36], Some((279, 1, 7)));
        game.stop().await?;
        let creative = tmp.path().join("creative");
        World::open_mode(&creative, Some(Mode::Creative))?.import_player(&watcher, "Pilot")?;
        let game = Running::start(&creative).await?;
        let pilot = Peer::join(game.addr, "Pilot").await?;
        assert!(pilot.flying && pilot.mode == 1);
        game.stop().await?;
        assert_eq!(std::fs::read(qa)?, original);
        Ok(())
    })
    .await?
}

#[test]
fn import_rejects_ambiguous_records_before_installing_any_data() -> Result<()> {
    use crate::world::World;
    let tmp = tempfile::tempdir()?;
    let file = original_fixture(tmp.path(), false)?;
    let mut raw = Vec::new();
    GzDecoder::new(File::open(file)?).read_to_end(&mut raw)?;
    let mut data: Record = fastnbt::from_bytes(&raw)?;
    let root = tmp.path().join("world");
    let w = World::open(&root)?;
    let source = tmp.path().join("modified.dat");
    let write_record = |tags: &Record| -> Result<()> {
        let mut gz = GzEncoder::new(File::create(&source)?, Compression::fast());
        gz.write_all(&fastnbt::to_bytes(tags)?)?;
        gz.finish()?;
        Ok(())
    };
    let try_import = |tags: &Record| -> Result<()> {
        write_record(tags)?;
        assert!(w.import_player(&source, "Guest").is_err());
        assert!(w.player("guest")?.is_none());
        Ok(())
    };
    data.insert("DataVersion".into(), Value::Int(123));
    try_import(&data)?;
    data.remove("DataVersion");
    data.insert("KousakaFlying".into(), Value::Byte(1));
    try_import(&data)?;
    data.remove("KousakaFlying");
    let item = Item::new(4, 1, 0);
    for slots in [
        vec![item.native(8)?, item.native(8)?],
        vec![item.native(36)?],
        vec![item.native(104)?],
    ] {
        data.insert("Inventory".into(), Value::List(slots));
        try_import(&data)?;
    }
    data.insert("Inventory".into(), Value::List(Vec::new()));
    write_record(&data)?;
    w.import_player(&source, "Guest")?;
    assert!(
        w.player("guest")?
            .unwrap()
            .1
            .slots
            .iter()
            .all(Option::is_none)
    );
    Ok(())
}
