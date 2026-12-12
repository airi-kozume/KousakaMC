use super::*;

#[tokio::test]
async fn observers_see_knockback_and_frightened_livestock_ignore_wheat() -> Result<()> {
    timeout(Duration::from_secs(28), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Rancher").await?;
        let mut b = Peer::join(game.addr, "Observer").await?;
        for (i, kind) in [90, 91, 92, 54].into_iter().enumerate() {
            let z = 8 + i as i32 * 4;
            a.travel([13.5, 4., z as f64 + 0.5], false).await?;
            a.select(383, kind).await?;
            a.use_face(15, 3, z, 1).await?;
            let animal = a.mob().await?;
            assert_eq!(b.mob().await?.id, animal.id);
            a.select(296, 0).await?;
            a.fence().await?;
            let [x, _, observed_z] = a.movement[&animal.id].map(|n| f64::from(n) / 32.);
            a.travel([x - 4., 4., observed_z], false).await?;
            a.attack(animal.id).await?;
            for p in [&mut a, &mut b] {
                p.status(animal.id, 2).await?;
                let velocity = p.velocity(animal.id).await?;
                let horizontal = f64::from(velocity[0]).hypot(f64::from(velocity[2]));
                assert!(
                    (3198.0..=3200.0).contains(&horizontal)
                        && velocity[0] >= 3150
                        && velocity[1] == 2886
                        && velocity[2].abs() < 300,
                    "{velocity:?}"
                );
                p.mob_position(animal.id, |pos| pos[1] > 128).await?;
                p.mob_position(animal.id, |pos| pos[0] >= 16 * 32 && pos[1] == 128)
                    .await?;
                if kind != 54 {
                    p.mob_position(animal.id, |pos| {
                        f64::from(pos[0] - animal.pos[0]).hypot(f64::from(pos[2] - animal.pos[2]))
                            > 5. * 32.
                    })
                    .await?;
                }
            }
        }
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn named_give_permission_drops_matching_items_for_collection_in_survival() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        let mut cfg: Config = toml::from_str(include_str!("../../server.example.toml"))?;
        cfg.spawn_protection = 0;
        cfg.world = dir.path().to_owned();
        cfg.game_mode = Some(crate::config::Mode::Survival);
        cfg.give_players = vec!["stockman".into()];
        cfg.view_distance = 2;
        cfg.spawn_animals = false;
        cfg.spawn_monsters = false;
        let game = Running::listen(cfg).await?;
        let mut a = Peer::join(game.addr, "Stockman").await?;
        let mut b = Peer::join(game.addr, "Farmhand").await?;
        a.travel([13.5, 4., 8.5], false).await?;
        for (peer, cmd) in [(&mut a, "/stop"), (&mut b, "/give Farmhand 383 2 92")] {
            peer.chat(cmd).await?;
            peer.packet(3).await?;
            assert_eq!(text(&mut peer.socket).await?, "Permission denied");
        }
        a.chat("/give Farmhand 383 2 92").await?;
        a.packet(3).await?;
        assert_eq!(text(&mut a.socket).await?, "Gave Farmhand 2 of 383:92");
        let item = b.spawned_item((383, 2, 92)).await?;
        assert_eq!(a.spawned_item((383, 2, 92)).await?.0, item.0);
        tokio::time::sleep(Duration::from_millis(2200)).await;
        b.fence().await?;
        let pos = b.movement.get(&item.0).copied().unwrap_or(item.1);
        b.travel(
            [f64::from(pos[0]) / 32., 4., f64::from(pos[2]) / 32.],
            false,
        )
        .await?;
        b.collected(item.0, b.entity).await?;
        a.collected(item.0, b.entity).await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut b = Peer::join(game.addr, "Farmhand").await?;
        assert_eq!(b.hotbar, 383);
        let [x, _, z] = b.pos;
        b.use_face(x.floor() as i32 + 1, 3, z.floor() as i32, 1)
            .await?;
        assert_eq!(b.mob().await?.kind, 92);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_sheep_hit_near_a_wall_resumes_its_arc_after_restart() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Shepherd").await?;
        let mut b = Peer::join(game.addr, "Observer").await?;
        a.travel([14.5, 4., 8.5], false).await?;
        a.select(1, 0).await?;
        for z in 6..=10 {
            for y in 3..=5 {
                a.use_face(17, y, z, 1).await?;
                a.expect_change([17, i32::from(y) + 1, z], 1, 0).await?;
            }
        }
        a.select(383, 91).await?;
        a.use_face(15, 3, 8, 1).await?;
        let sheep = a.mob().await?;
        assert_eq!(b.mob().await?.id, sheep.id);
        a.attack(sheep.id).await?;
        a.attack(sheep.id).await?;
        b.status(sheep.id, 2).await?;
        b.mob_position(sheep.id, |p| p[1] > 128).await?;
        game.stop().await?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Shepherd").await?;
        let mut b = Peer::join(game.addr, "Visitor").await?;
        let sheep = a.mob().await?;
        assert_eq!(b.mob().await?.id, sheep.id);
        // A body 0.9 blocks wide must stop before the wall at X=17.
        let max_x = ((17.0_f64 - 0.45) * 32.).floor() as i32;
        for p in [&mut a, &mut b] {
            assert_eq!(p.at(17, 5, 8).id, 1);
            let mut reached_wall = false;
            let mut pos = p.movement[&sheep.id];
            loop {
                if (7 * 32..10 * 32).contains(&pos[2]) {
                    assert!(pos[0] <= max_x, "inside the wall: {pos:?}");
                    reached_wall |= pos[0] == max_x;
                }
                if reached_wall && pos[1] == 128 {
                    break;
                }
                pos = p.mob_position(sheep.id, |next| next != pos).await?;
            }
        }
        game.stop().await
    })
    .await?
}
