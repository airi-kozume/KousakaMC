use super::*;

#[tokio::test]
async fn all_period_eggs_spawn_for_builder_observer_and_returning_player() -> Result<()> {
    timeout(Duration::from_secs(25), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Keeper").await?;
        let mut b = Peer::join(game.addr, "Watcher").await?;
        let kinds = [
            50, 51, 52, 54, 55, 56, 57, 58, 59, 60, 61, 62, 90, 91, 92, 93, 94, 95, 96, 98, 120,
        ];
        for kind in kinds {
            a.select(383, i16::from(kind)).await?;
            a.use_face(10, 3, 8, 1).await?;
            let first = a.mob().await?;
            let other = b.mob().await?;
            assert_eq!(
                (first.kind, other.kind, other.id, other.meta),
                (kind, kind, first.id, first.meta.clone())
            );
            assert_eq!(first.meta[&1], 300);
            if kind == 50 {
                assert_eq!((first.meta[&16], first.meta[&17]), (-1, 0));
            }
        }
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut b = Peer::join(game.addr, "NewVisitor").await?;
        let mut actual = Vec::new();
        for _ in kinds {
            actual.push(b.mob().await?.kind);
        }
        actual.sort();
        assert_eq!(actual, kinds);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn night_beds_wait_for_everyone_then_wake_both_and_keep_respawn_points() -> Result<()> {
    timeout(Duration::from_secs(25), async {
        let dir = tempfile::tempdir()?;
        let game = Running::with_operators(dir.path(), &["Keeper"]).await?;
        let mut a = Peer::join(game.addr, "Keeper").await?;
        let mut b = Peer::join(game.addr, "Guest").await?;
        let (aid, bid) = (a.entity, b.entity);
        a.select(355, 0).await?;
        for x in [8, 10] {
            a.use_face(x, 3, 9, 1).await?;
            for p in [&mut a, &mut b] {
                p.expect_change([x, 4, 10], 26, 8).await?;
            }
        }
        a.use_face(8, 4, 9, 1).await?;
        a.packet(3).await?;
        assert_eq!(text(&mut a.socket).await?, "You can only sleep at night");
        a.chat("/time set 15000").await?;
        a.fence().await?;
        a.use_face(8, 4, 9, 1).await?;
        for p in [&mut a, &mut b] {
            p.sleeping_at(aid, [8, 4, 10]).await?;
            p.expect_change([8, 4, 10], 26, 12).await?;
        }
        b.use_face(8, 4, 10, 1).await?;
        b.packet(3).await?;
        assert_eq!(text(&mut b.socket).await?, "This bed is occupied");
        let mut leave = vec![0x13];
        leave.extend(aid.to_be_bytes());
        leave.push(3);
        a.socket.write_all(&leave).await?;
        for p in [&mut a, &mut b] {
            p.woke(aid).await?;
            p.expect_change([8, 4, 10], 26, 8).await?;
        }
        a.use_face(8, 4, 9, 1).await?;
        a.sleeping_at(aid, [8, 4, 10]).await?;
        tokio::time::sleep(Duration::from_millis(5200)).await;
        let mut observer = Peer::join(game.addr, "Late").await?;
        assert!((15000..16000).contains(&observer.initial_time));
        observer.sleeping_at(aid, [8, 4, 10]).await?;
        drop(observer);
        b.use_face(10, 4, 10, 1).await?;
        for p in [&mut a, &mut b] {
            p.sleeping_at(bid, [10, 4, 10]).await?;
            p.woke(aid).await?;
            p.woke(bid).await?;
        }
        game.stop().await?;
        let w = crate::world::World::open(dir.path())?;
        for (name, x) in [("keeper", 8), ("guest", 10)] {
            let (pose, state) = w.player(name)?.unwrap();
            assert_eq!(
                state.bed_spawn.map(|p| [p.x, i32::from(p.y), p.z]),
                Some([x, 4, 10])
            );
            assert!(pose.pos[1] >= 4.);
        }
        assert!((24000..24200).contains(&w.time()));
        drop(w);
        let game = Running::start(dir.path()).await?;
        let a = Peer::join(game.addr, "Keeper").await?;
        assert_eq!(a.at(8, 4, 10).meta, 8);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn wide_horizon_streams_and_spawns_natural_animals_and_night_monsters() -> Result<()> {
    timeout(Duration::from_secs(25), async {
        let dir = tempfile::tempdir()?;
        let game = Running::settings(dir.path(), &["Ranger"], None, 15, true).await?;
        let mut a = Peer::join(game.addr, "Ranger").await?;
        for (x, z) in [(-15, -15), (15, 15), (0, -15), (15, 0)] {
            assert!(a.loaded((x, z)));
        }
        assert!(!a.loaded((16, 0)));
        assert!((a.entry_y - 5.62).abs() < 1e-5);
        let animal = loop {
            let candidate = a.mob().await?;
            if candidate.kind != 55 {
                break candidate;
            }
        };
        assert!(matches!(animal.kind, 90..=93));
        let d = animal.pos.map(|n| n as f64 / 32.);
        assert!((d[0] - 8.5).hypot(d[2] - 8.5) > 23.);
        a.chat("/time set 16000").await?;
        let monster = loop {
            let m = a.mob().await?;
            if m.kind < 90 && m.kind != 55 {
                break m;
            }
        };
        assert!(matches!(monster.kind, 50 | 51 | 52 | 54 | 58));
        a.travel([20.5, 4., 8.5], false).await?;
        a.fence().await?;
        assert!(a.loaded((16, 0)) && !a.loaded((-15, 0)));
        let mut b = Peer::join(game.addr, "Spotter").await?;
        loop {
            let m = b.mob().await?;
            if m.id == monster.id {
                assert_eq!(m.kind, monster.kind);
                break;
            }
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn returning_player_is_lifted_above_a_floor_built_while_away() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let game = Running::start(dir.path()).await?;
    let mut a = Peer::join(game.addr, "Resident").await?;
    a.travel([10.5, 4., 8.5], false).await?;
    a.fence().await?;
    game.stop().await?;
    let game = Running::start(dir.path()).await?;
    let mut b = Peer::join(game.addr, "Builder").await?;
    b.select(1, 0).await?;
    b.use_face(10, 3, 8, 1).await?;
    b.expect_change([10, 4, 8], 1, 0).await?;
    let a = Peer::join(game.addr, "Resident").await?;
    assert_eq!(a.pos, [10.5, 5., 8.5]);
    game.stop().await
}

#[tokio::test]
async fn saved_feet_beside_a_bed_can_walk_on_the_first_grounded_step() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let game = Running::start(dir.path()).await?;
    let mut a = Peer::join(game.addr, "Resident").await?;
    a.select(355, 0).await?;
    a.use_face(10, 3, 7, 1).await?;
    a.expect_change([10, 4, 8], 26, 8).await?;
    let saved = [9.699999988079071, 4., 8.315405233241425];
    a.step(saved, true).await?;
    a.fence().await?;
    game.stop().await?;
    let game = Running::start(dir.path()).await?;
    let mut a = Peer::join(game.addr, "Resident").await?;
    assert_eq!(a.pos, saved);
    assert_eq!(a.at(9, 3, 8).id, 2);
    assert_eq!(a.at(10, 4, 8).id, 26);
    a.step([9.45, a.pos[1], saved[2]], true).await?;
    a.fence().await?;
    game.stop().await?;
    let world = crate::world::World::open(dir.path())?;
    assert_eq!(
        world.player("resident")?.unwrap().0.pos,
        [9.45, 4., saved[2]]
    );
    Ok(())
}
