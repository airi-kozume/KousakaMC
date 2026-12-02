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
            a.attack(animal.id).await?;
            for p in [&mut a, &mut b] {
                p.status(animal.id, 2).await?;
                let velocity = p.velocity(animal.id).await?;
                assert!(
                    velocity[0] >= 3150 && velocity[1] == 2886 && velocity[2].abs() < 300,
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
