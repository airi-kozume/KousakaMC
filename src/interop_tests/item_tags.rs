//! A player slot and the wire store gzip bytes. A chest stores a nested NBT compound.
use super::*;
use crate::{config::Mode, inventory::Item, world::World};
use fastnbt::{Value, nbt};
use flate2::read::GzDecoder;
use std::{fs::File, io::Read};

fn decompress(source: impl Read) -> Result<Value> {
    let mut raw = Vec::new();
    GzDecoder::new(source).read_to_end(&mut raw)?;
    Ok(fastnbt::from_bytes(&raw)?)
}

fn player_tag(dir: &Path, name: &str) -> Result<Value> {
    let path = dir
        .join("kousaka-players/ely.by")
        .join(format!("player-{name}.dat"));
    let Value::Compound(player) = decompress(File::open(path)?)? else {
        panic!("player root")
    };
    let Value::List(slots) = &player["Inventory"] else {
        panic!("inventory")
    };
    let [Value::Compound(stack)] = slots.as_slice() else {
        panic!("expected one tool")
    };
    assert_eq!(stack["Slot"], Value::Byte(36));
    let Value::ByteArray(bytes) = &stack["tag"] else {
        panic!("compressed player item tag")
    };
    let raw: Vec<_> = bytes.iter().map(|&n| n as u8).collect();
    decompress(raw.as_slice())
}

fn chest_items(dir: &Path) -> Result<Value> {
    let mut region = fastanvil::Region::from_stream(File::open(dir.join("region/r.0.0.mca"))?)?;
    let Value::Compound(root) = fastnbt::from_bytes(&region.read_chunk(0, 0)?.unwrap())? else {
        panic!("chunk root")
    };
    let Value::Compound(level) = &root["Level"] else {
        panic!("level")
    };
    let Value::List(tiles) = &level["TileEntities"] else {
        panic!("tiles")
    };
    let [Value::Compound(chest)] = tiles.as_slice() else {
        panic!("expected one chest")
    };
    assert_eq!(chest["id"], Value::String("Chest".into()));
    Ok(chest["Items"].clone())
}

fn wire_tag(peer: &Peer, window: u8, slot: i16) -> Result<Value> {
    decompress(peer.slot_tags[&(window, slot)].as_slice())
}

#[tokio::test]
async fn two_miners_exchange_a_tool_with_foreign_nested_tags_through_a_saved_chest() -> Result<()> {
    timeout(Duration::from_secs(25), async {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        let tag = nbt!({
            "ench": [{"id": 33_i16, "lvl": 1_i16, "Foreign": 12529}],
            "Foreign": 12529,
            "Origin": {"Name": "Quarry", "Stamp": [B; 1, 2, 3], "Path": [I; 17, 9, 3]}
        });
        let mut native = Item::new(279, 1, 7).native_stack()?;
        native.insert("tag".into(), tag.clone());
        {
            let mut w = World::open_mode(dir, Some(Mode::Survival))?;
            w.fixture_blocks(&[(environment::p(9, 4, 8), 54, 2)])?;
            enchanted_tools::equip(
                &w,
                "sender",
                [8.5, 4., 8.5],
                vec![Item::from_stack(&native)?],
            )?;
            enchanted_tools::equip(&w, "receiver", [10.5, 4., 8.5], vec![])?;
        }
        let tool = Some((279, 1, 7));
        let chest = [9, 4, 8];
        assert_eq!(player_tag(dir, "sender")?, tag);
        let game = Running::start(dir).await?;
        let mut a = Peer::join(game.addr, "Sender").await?;
        let mut b = Peer::join(game.addr, "Receiver").await?;
        assert_eq!(wire_tag(&a, 0, 36)?, tag);
        let (w, slots) = a.open_container(chest, 0, 27).await?;
        assert_eq!(slots[54], tool);
        let (v, slots) = b.open_container(chest, 0, 27).await?;
        assert!(slots[0].is_none());
        assert!(a.click(w, 54, 1, tool, false).await?.0);
        assert_eq!(wire_tag(&a, 255, -1)?, tag);
        assert!(a.click(w, 0, 2, None, false).await?.0);
        assert_eq!(wire_tag(&a, w, 0)?, tag);
        // The cursor pickup can also publish an unchanged chest snapshot.
        loop {
            b.packet(0x68).await?;
            let snapshot = b.contents(v).await?;
            if snapshot[0].is_some() {
                assert_eq!(snapshot[0], tool);
                break;
            }
        }
        assert_eq!(wire_tag(&b, v, 0)?, tag);
        game.stop().await?;

        native.insert("Slot".into(), Value::Byte(0));
        assert_eq!(
            chest_items(dir)?,
            Value::List(vec![Value::Compound(native)])
        );
        let game = Running::start(dir).await?;
        let mut a = Peer::join(game.addr, "Sender").await?;
        let mut b = Peer::join(game.addr, "Receiver").await?;
        let (w, slots) = a.open_container(chest, 0, 27).await?;
        assert_eq!(slots[0], tool);
        assert_eq!(wire_tag(&a, w, 0)?, tag);
        let (v, slots) = b.open_container(chest, 0, 27).await?;
        assert_eq!(slots[0], tool);
        assert_eq!(wire_tag(&b, v, 0)?, tag);
        assert!(b.click(v, 0, 1, tool, false).await?.0);
        assert_eq!(wire_tag(&b, 255, -1)?, tag);
        assert!(b.click(v, 54, 2, None, false).await?.0);
        a.packet(0x68).await?;
        assert!(a.contents(w).await?[0].is_none());
        game.stop().await?;

        assert_eq!(chest_items(dir)?, Value::List(vec![]));
        assert_eq!(player_tag(dir, "receiver")?, tag);
        let game = Running::start(dir).await?;
        let a = Peer::join(game.addr, "Sender").await?;
        let b = Peer::join(game.addr, "Receiver").await?;
        assert_eq!(a.initial_inventory[36], None);
        assert_eq!(b.initial_inventory[36], tool);
        assert_eq!(wire_tag(&b, 0, 36)?, tag);
        game.stop().await
    })
    .await?
}
