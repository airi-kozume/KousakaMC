//! Physical sign attachment, shared text and native tile removal.
use super::*;
use crate::{config::Mode, world::World};
use environment::{held, p, supplies};
use fastnbt::Value;

type Mount = ([i32; 3], u8, [i32; 3], u8, u8, &'static str);
const MOUNTS: [Mount; 4] = [
    ([15, 4, 9], 1, [15, 5, 9], 63, 8, "Standing"),
    ([15, 4, 9], 5, [16, 4, 9], 68, 5, "Wall"),
    ([16, 4, 9], 5, [17, 4, 9], 68, 5, "Extension"),
    ([13, 3, 9], 1, [13, 4, 9], 63, 8, "Keep"),
];

fn lines(label: &str) -> [&str; 4] {
    [label, "Crossing", "Chunk edge", "125"]
}

// Simulate a foreign editor's private field on the unaffected board.
fn extra_field(dir: &Path, seed: bool) -> Result<()> {
    let f = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(dir.join("region/r.0.0.mca"))?;
    let mut region = fastanvil::Region::from_stream(f)?;
    let mut root: Value = fastnbt::from_bytes(&region.read_chunk(0, 0)?.unwrap())?;
    let Value::Compound(t) = &mut root else {
        unreachable!()
    };
    let Some(Value::Compound(level)) = t.get_mut("Level") else {
        unreachable!()
    };
    let Some(Value::List(tiles)) = level.get_mut("TileEntities") else {
        unreachable!()
    };
    let tag = tiles
        .iter_mut()
        .find_map(|tile| {
            if let Value::Compound(t) = tile
                && t.get("x") == Some(&Value::Int(13))
            {
                Some(t)
            } else {
                None
            }
        })
        .unwrap();
    let value = Value::Long(1_252_001);
    if seed {
        tag.insert("ImportedSignNote".into(), value);
        region.write_chunk(0, 0, &fastnbt::to_bytes(&root)?)?;
    } else {
        assert_eq!(tag.get("ImportedSignNote"), Some(&value));
    }
    Ok(())
}

#[tokio::test]
async fn signs_share_text_across_a_seam_and_detach_in_a_chain_after_restart() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        {
            let mut world = World::open_mode(dir, Some(Mode::Survival))?;
            world.fixture_blocks(&[(p(15, 4, 9), 85, 0), (p(13, 4, 7), 50, 5)])?;
            supplies(
                &world,
                "author",
                [14.5, 4., 6.5],
                &[
                    (323, 1, 0),
                    (323, 1, 0),
                    (323, 1, 0),
                    (323, 1, 0),
                    (279, 1, 0),
                ],
            )?;
            supplies(&world, "reader", [17.5, 4., 6.5], &[])?;
        }
        let game = Running::start(dir).await?;
        let mut a = Peer::join(game.addr, "Author").await?;
        let mut b = Peer::join(game.addr, "Reader").await?;
        a.use_face(13, 4, 7, 1).await?;
        for (slot, ([x, y, z], face, pos, id, meta, label)) in MOUNTS.into_iter().enumerate() {
            held(&mut a, slot as u8, 323, 0).await?;
            a.use_face(x, y as u8, z, face).await?;
            for peer in [&mut a, &mut b] {
                peer.expect_change(pos, id, meta).await?;
            }
            write_text(&mut a, &mut b, pos, label).await?;
        }
        game.stop().await?;
        extra_field(dir, true)?;
        if let Some(out) = std::env::var_os("KOUSAKA_QA_SIGN_EXPORT") {
            export_region_fixture(dir, Path::new(&out))?;
        }
        let game = Running::start(dir).await?;
        let mut a = Peer::join(game.addr, "Author").await?;
        let mut b = Peer::join(game.addr, "Reader").await?;
        for peer in [&a, &b] {
            assert_eq!(peer.at(13, 5, 7).id, 0);
            for (_, _, pos, _, _, label) in MOUNTS {
                assert_eq!(peer.signs[&pos], lines(label));
            }
        }
        assert!(a.initial_inventory[36..40].iter().all(Option::is_none));
        held(&mut a, 4, 279, 0).await?;
        enchanted_tools::mine(&mut a, [15, 4, 9]).await?;
        for peer in [&mut a, &mut b] {
            for (_, _, pos, _, _, _) in &MOUNTS[..3] {
                peer.expect_change(*pos, 0, 0).await?;
            }
        }
        // Each peer may receive chunk batches in a different order.
        let mut seen = Vec::new();
        for peer in [&mut a, &mut b] {
            let mut drops = Vec::new();
            for _ in 0..3 {
                drops.push(peer.spawned_item((323, 1, 0)).await?);
            }
            drops.sort_unstable();
            drops.dedup();
            assert_eq!(drops.len(), 3);
            seen.push(drops);
        }
        assert_eq!(seen[0], seen[1]);
        game.stop().await?;
        extra_field(dir, false)?;
        let game = Running::start(dir).await?;
        let mut a = Peer::join(game.addr, "Author").await?;
        let mut b = Peer::join(game.addr, "Reader").await?;
        for peer in [&a, &b] {
            assert_eq!(peer.signs.len(), 1);
            assert_eq!(peer.signs[&[13, 4, 9]], lines("Keep"));
            for (_, _, [x, y, z], _, _, _) in MOUNTS.into_iter().take(3) {
                assert_eq!(peer.at(x, y as u8, z).id, 0);
            }
        }
        held(&mut a, 4, 279, 1).await?;
        enchanted_tools::mine(&mut a, [13, 4, 9]).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([13, 4, 9], 0, 0).await?;
        }
        game.stop().await
    })
    .await?
}

pub(super) async fn write_text(
    a: &mut Peer,
    b: &mut Peer,
    pos: [i32; 3],
    label: &str,
) -> Result<()> {
    let mut packet = vec![0x82];
    packet.extend(pos[0].to_be_bytes());
    packet.extend((pos[1] as i16).to_be_bytes());
    packet.extend(pos[2].to_be_bytes());
    for line in lines(label) {
        utf(&mut packet, line);
    }
    a.socket.write_all(&packet).await?;
    for peer in [a, b] {
        loop {
            peer.packet(0x82).await?;
            let (location, text) = sign(&mut peer.socket).await?;
            if location == pos && text[0] == label {
                assert_eq!(text, lines(label));
                break;
            }
        }
    }
    Ok(())
}
