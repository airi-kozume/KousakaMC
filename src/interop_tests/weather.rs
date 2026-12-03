//! Operators, travelers and sleepers see the native Overworld weather clock over TCP.
use super::*;
use crate::{
    inventory::PlayerState,
    play::Pose,
    world::{Dimension, World},
};
use fastnbt::Value;
use std::fs::File;

fn saved_level(dir: &Path) -> Result<Value> {
    Ok(fastnbt::from_reader(flate2::read::GzDecoder::new(
        File::open(dir.join("level.dat"))?,
    ))?)
}

pub(super) fn prepare(dir: &Path, thunder: bool, rain_ticks: i32) -> Result<()> {
    drop(World::open(dir)?);
    let mut root = saved_level(dir)?;
    let Value::Compound(ref mut tags) = root else {
        unreachable!()
    };
    let Some(Value::Compound(data)) = tags.get_mut("Data") else {
        unreachable!()
    };
    data.extend([
        ("raining".into(), Value::Byte(1)),
        ("rainTime".into(), Value::Int(rain_ticks)),
        ("thundering".into(), Value::Byte(thunder.into())),
        ("thunderTime".into(), Value::Int(6000)),
        ("Time".into(), Value::Long(6000)),
    ]);
    let mut gzip = flate2::write::GzEncoder::new(
        File::create(dir.join("level.dat"))?,
        flate2::Compression::default(),
    );
    fastnbt::to_writer(&mut gzip, &root)?;
    gzip.finish()?;
    Ok(())
}

async fn change(p: &mut Peer, reason: u8) -> Result<()> {
    if !p.weather.contains(&(reason, 0)) {
        p.packet(0x46).await?;
        let transition = (p.socket.read_u8().await?, p.socket.read_u8().await?);
        p.weather.push(transition);
    }
    assert_eq!(p.weather.last(), Some(&(reason, 0)));
    Ok(())
}

#[tokio::test]
async fn an_operator_calls_for_rain_and_the_same_weather_reaches_a_traveler_and_a_returning_player()
-> Result<()> {
    timeout(Duration::from_secs(30), async {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path().join("rainy-day");
        {
            let w = World::open(&dir)?;
            let mut inv = PlayerState::empty();
            inv.dimension = Dimension::Nether;
            w.save_player(
                "miner",
                &Pose {
                    pos: [1.5, 70., 1.5],
                    look: [0.; 2],
                },
                &inv,
            )?;
        }
        let game = Running::with_operators(&dir, &["Farmer"]).await?;
        let mut a = Peer::join(game.addr, "Farmer").await?;
        let mut b = Peer::join(game.addr, "Guest").await?;
        let mut miner = Peer::join_dimension(game.addr, "Miner", "flat", -1).await?;
        assert!(a.weather.is_empty() && b.weather.is_empty() && miner.weather.is_empty());
        b.chat("/toggledownfall").await?;
        b.packet(3).await?;
        assert_eq!(text(&mut b.socket).await?, "Permission denied");
        let start = std::time::Instant::now();
        a.chat("/toggledownfall").await?;
        change(&mut a, 1).await?;
        let start_delay = start.elapsed();
        assert!(
            start_delay >= Duration::from_millis(750),
            "rain started after {start_delay:?}"
        );
        for p in [&mut b, &mut miner] {
            change(p, 1).await?;
        }
        let c = Peer::join(game.addr, "Late").await?;
        assert_eq!(c.weather, [(1, 0)]);
        let mut quit = vec![0xff];
        utf(&mut quit, "Returning to the Nether");
        miner.socket.write_all(&quit).await?;
        tokio::io::copy(&mut miner.socket, &mut tokio::io::sink()).await?;
        let miner = Peer::join_dimension(game.addr, "Miner", "flat", -1).await?;
        assert!(miner.weather.is_empty());
        game.stop().await?;
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_WET_WORLD") {
            export_region_fixture(&dir, Path::new(&dest))?;
        }
        let Value::Compound(top) = saved_level(&dir)? else {
            unreachable!()
        };
        let Some(Value::Compound(data)) = top.get("Data") else {
            unreachable!()
        };
        assert_eq!(data.get("raining"), Some(&Value::Byte(1)));
        assert!(matches!(
            data.get("rainTime"),
            Some(Value::Int(11000..=24000))
        ));
        let game = Running::with_operators(&dir, &["Farmer"]).await?;
        let mut a = Peer::join(game.addr, "Farmer").await?;
        let mut b = Peer::join(game.addr, "Guest").await?;
        for p in [&a, &b] {
            assert_eq!(p.weather, [(1, 0)]);
        }
        let start = std::time::Instant::now();
        a.chat("/toggledownfall").await?;
        change(&mut a, 2).await?;
        let clear_delay = start.elapsed();
        assert!(
            clear_delay >= Duration::from_millis(3600),
            "rain cleared after {clear_delay:?}"
        );
        change(&mut b, 2).await?;
        let c = Peer::join(game.addr, "Late").await?;
        assert!(c.weather.is_empty());
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_saved_shower_expires_while_two_builders_remain_outside() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path().join("shower");
        prepare(&dir, false, 100)?;
        let game = Running::start(&dir).await?;
        let mut a = Peer::join(game.addr, "Keeper").await?;
        let mut b = Peer::join(game.addr, "Guest").await?;
        for peer in [&a, &b] {
            assert_eq!(peer.weather, [(1, 0)]);
        }
        a.select(355, 0).await?;
        a.use_face(8, 3, 9, 1).await?;
        b.expect_change([8, 4, 10], 26, 8).await?;
        a.use_face(8, 4, 9, 1).await?;
        a.packet(3).await?;
        assert_eq!(text(&mut a.socket).await?, "You can only sleep at night");
        for p in [&mut a, &mut b] {
            change(p, 2).await?;
        }
        game.stop().await?;
        let game = Running::start(&dir).await?;
        let a = Peer::join(game.addr, "Keeper").await?;
        assert!(a.weather.is_empty());
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn two_farmers_sleep_through_a_daytime_thunderstorm() -> Result<()> {
    timeout(Duration::from_secs(23), async {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path().join("storm");
        prepare(&dir, true, 6000)?;
        let game = Running::start(&dir).await?;
        let mut a = Peer::join(game.addr, "Keeper").await?;
        let mut b = Peer::join(game.addr, "Guest").await?;
        a.select(355, 0).await?;
        for x in [8, 10] {
            a.use_face(x, 3, 9, 1).await?;
            b.expect_change([x, 4, 10], 26, 8).await?;
        }
        let (aid, bid) = (a.entity, b.entity);
        a.use_face(8, 4, 9, 1).await?;
        b.sleeping_at(aid, [8, 4, 10]).await?;
        b.use_face(10, 4, 9, 1).await?;
        for p in [&mut a, &mut b] {
            p.sleeping_at(bid, [10, 4, 10]).await?;
            p.woke(aid).await?;
            p.woke(bid).await?;
            change(p, 2).await?;
        }
        game.stop().await?;
        let w = World::open(&dir)?;
        assert!((24000..24300).contains(&w.time()));
        assert!(!w.weather.storm() && !w.weather.raining());
        Ok(())
    })
    .await?
}
