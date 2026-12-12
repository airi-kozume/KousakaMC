use super::{
    environment::{p, supplies},
    *,
};
use crate::{config::Mode, world::World};
use fastnbt::Value;

async fn pen(dir: &Path, enabled: bool) -> Result<Running> {
    let mut cfg: Config = toml::from_str(include_str!("../../server.example.toml"))?;
    cfg.view_distance = 2;
    cfg.spawn_animals = false;
    cfg.spawn_monsters = false;
    cfg.enderman_blocks = enabled;
    cfg.spawn_protection = 0;
    cfg.world = dir.to_owned();
    let g = Running::listen(cfg).await?;
    g.state.upgrade().unwrap().seed_carry(351);
    Ok(g)
}
async fn exercise(source: u8, enabled: bool) -> Result<()> {
    let lift = source != 0;
    let dir = tempfile::tempdir()?;
    {
        let mut w = World::open_mode(dir.path(), Some(Mode::Creative))?;
        let mut pen = vec![(p(16, 3, 8), if source == 37 { 2 } else { 1 }, 0)];
        for (x, z) in [(15, 7), (15, 9), (14, 8), (16, 8)] {
            for y in 5..=6 {
                pen.push((p(x, y, z), 20, 0));
            }
        }
        w.fixture_blocks(&pen)?;
        supplies(
            &w,
            "keeper",
            [18.5, 4., 8.5],
            &[(i16::from(source.max(3)), 1, 0)],
        )?;
        supplies(&w, "visitor", [14.5, 4., 5.5], &[])?;
    }
    let (block, data) = if lift { (0, 0) } else { (35, 12) };
    encounters::seed_entities(
        dir.path(),
        vec![encounters::native_mob(
            "Enderman",
            [15.5, 4., 8.5],
            &[
                ("carried", Value::Short(block)),
                ("carriedData", Value::Short(data)),
            ],
        )],
    )?;
    let g = pen(dir.path(), enabled).await?;
    let mut a = Peer::join(g.addr, "Keeper").await?;
    let mut b = Peer::join(g.addr, "Visitor").await?;
    let m = a.mob().await?;
    let n = b.mob().await?;
    assert_eq!((m.kind, m.id), (58, n.id));
    for mob in [&m, &n] {
        assert_eq!(mob.meta[&16], i32::from(block));
        assert_eq!(mob.meta[&17], i32::from(data));
    }
    if lift {
        a.use_face(16, 3, 8, 1).await?;
        for peer in [&mut a, &mut b] {
            peer.expect_change([16, 4, 8], source, 0).await?;
        }
    }
    let (new, hand) = match (lift, enabled) {
        (true, true) => (0, i32::from(source)),
        (false, true) => (35, 0),
        (true, false) => (source, 0),
        (false, false) => (0, 35),
    };
    g.state
        .upgrade()
        .unwrap()
        .seed_carry(if lift { 4088 } else { 341655 });
    if enabled {
        for peer in [&mut a, &mut b] {
            peer.expect_change([16, 4, 8], new, data as u8).await?;
            peer.field(m.id, 16, hand).await?;
            peer.field(m.id, 17, i32::from(data)).await?;
        }
    } else {
        tokio::time::sleep(Duration::from_millis(500)).await;
        a.fence().await?;
        b.fence().await?;
    }
    g.stop().await?;
    let g = pen(dir.path(), false).await?;
    for name in ["Visitor", "Archivist"] {
        let mut peer = Peer::join(g.addr, name).await?;
        let mob = peer.mob().await?;
        assert_eq!(mob.meta[&16], hand);
        assert_eq!(mob.meta[&17], i32::from(data));
        assert_eq!(peer.at(16, 4, 8).id, u16::from(new));
    }
    g.stop().await
}
#[tokio::test]
async fn enderman_lifts_dirt_and_restores_colored_wool_in_a_neighboring_chunk() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        exercise(3, true).await?;
        exercise(37, true).await?;
        exercise(0, true).await
    })
    .await?
}
#[tokio::test]
async fn disabled_enderman_edits_preserve_both_the_hand_and_the_build() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        exercise(3, false).await?;
        exercise(0, false).await
    })
    .await?
}
