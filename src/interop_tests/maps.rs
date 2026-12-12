use super::*;
use crate::{config::Mode, world::World};
impl Peer {
    pub(super) async fn map_update(&mut self) -> Result<()> {
        assert_eq!(self.socket.read_i16().await?, 358);
        let id = self.socket.read_i16().await?;
        let mut payload = vec![0; usize::from(self.socket.read_u8().await?)];
        self.socket.read_exact(&mut payload).await?;
        self.maps.push((id, payload));
        Ok(())
    }
    async fn await_map(&mut self, ready: impl Fn(i16, &[u8]) -> bool) -> Result<()> {
        while !self.maps.iter().any(|(id, p)| ready(*id, p)) {
            self.packet(0x83).await?;
            self.map_update().await?;
        }
        Ok(())
    }
}

#[tokio::test]
async fn two_surveyors_craft_independent_maps_and_return_to_the_same_pixels() -> Result<()> {
    timeout(Duration::from_secs(30), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[(environment::p(10, 4, 9), 58, 0)])?;
            let mut kit = [(339, 1, 0); 9];
            kit[4] = (345, 1, 0);
            environment::supplies(&w, "north", [8.5, 4., 8.5], &kit)?;
            environment::supplies(&w, "south", [12.5, 4., 8.5], &kit)?;
        }
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "North").await?;
        let mut b = Peer::join(g.addr, "South").await?;
        for id in 0..2 {
            if id == 1 {
                b.fence().await?;
                assert!(b.maps.is_empty());
            }
            let p = if id == 0 { &mut a } else { &mut b };
            let (w, slots) = p.open_container([10, 4, 9], 1, 9).await?;
            for i in 0..9i16 {
                assert!(
                    p.click(w, 37 + i, 1 + i * 2, slots[(37 + i) as usize], false)
                        .await?
                        .0
                );
                assert!(p.click(w, 1 + i, 2 + i * 2, None, false).await?.0);
            }
            let (ok, _, cursor) = p.click(w, 0, 19, Some((358, 1, 0)), false).await?;
            assert!(ok);
            assert_eq!(cursor, Some((358, 1, id)));
            assert!(p.click(w, 37, 20, None, false).await?.0);
            p.socket.write_all(&[101, w]).await?;
            p.await_map(|i, v| i == id && v == [1, 0, 0, 0]).await?;
            p.await_map(|i, v| i == id && v.starts_with(&[0, 11, 0]))
                .await?;
            assert_eq!(p.maps[1].1.len(), 131);
            assert_eq!(p.maps[1].1[..3], [0, 0, 0]);
            p.await_map(|i, v| i == id && v.starts_with(&[0, 64, 0]) && v[67] == 5)
                .await?;
            assert!(p.maps.iter().all(|(i, _)| *i == id));
        }
        g.stop().await?;
        if let Some(dest) = std::env::var_os("KOUSAKA_EXPORT_MAPS") {
            let root = Path::new(&dest);
            export_region_fixture(dir.path(), root)?;
            std::fs::create_dir(root.join("data"))?;
            for name in ["map_0.dat", "map_1.dat", "idcounts.dat"] {
                std::fs::copy(
                    dir.path().join("data").join(name),
                    root.join("data").join(name),
                )?;
            }
        }
        let g = Running::start(dir.path()).await?;
        for (id, name) in [(0, "North"), (1, "South")] {
            let mut p = Peer::join(g.addr, name).await?;
            assert_eq!(p.initial_inventory[36], Some((358, 1, id)));
            environment::held(&mut p, 1, -1, 0).await?;
            p.await_map(|i, v| i == id && v.starts_with(&[0, 64, 0]) && v[67] == 5)
                .await?;
        }
        g.stop().await
    })
    .await?
}

#[tokio::test]
async fn shared_map_icons_use_each_recipients_heading_and_remove_a_departing_holder() -> Result<()>
{
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            let pose = crate::play::Pose {
                pos: [8.5, 4., 8.5],
                look: [0., 0.],
            };
            let old = crate::inventory::PlayerState::empty();
            let mut new = old.clone();
            new.slots[36] = Some(crate::inventory::Item::new(358, 1, 0));
            w.number_maps(&old, &mut new, pose)?;
            w.save_player("north", &pose, &new)?;
            environment::supplies(&w, "south", [12.5, 4., 8.5], &[(358, 1, 0)])?;
        }
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "North").await?;
        let mut b = Peer::join(g.addr, "South").await?;
        for (p, yaw) in [(&mut a, 90f32), (&mut b, 180f32)] {
            let mut look = vec![12];
            look.extend(yaw.to_be_bytes());
            look.extend(0f32.to_be_bytes());
            look.push(1);
            p.socket.write_all(&look).await?;
        }
        a.await_map(|_, v| v == [1, 64, 0, 0, 64, 1, 0]).await?;
        b.await_map(|_, v| v == [1, 128, 0, 0, 128, 1, 0]).await?;
        drop(a);
        b.await_map(|_, v| v == [1, 128, 1, 0]).await?;
        g.stop().await
    })
    .await?
}

#[tokio::test]
async fn two_surveyors_read_water_depth_and_stone_relief_at_both_pixel_parities() -> Result<()> {
    timeout(Duration::from_secs(60), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            let mut blocks = Vec::new();
            for i in 0..9 {
                for dx in 0..8 {
                    for dz in 0..16 {
                        let x = -24 + i * 8 + dx;
                        for y in 4..=13 {
                            let id = if y >= 13 - i { 9 } else { 1 };
                            blocks.push((environment::p(x, y as u8, 16 + dz), id, 0));
                        }
                    }
                }
            }
            // Swapping the order of two equal areas must not change the result.
            let tiles: [&[u8]; 8] = [
                &[1, 2],
                &[2, 1],
                &[5, 4],
                &[4, 5],
                &[12, 4],
                &[4, 12],
                &[1, 4, 5, 5],
                &[1, 4, 5],
            ];
            for (i, tile) in tiles.iter().enumerate() {
                for cell in 0..64 {
                    let x = -24 + (i % 4) as i32 * 8 + cell % 8;
                    let z = -16 + (i / 4) as i32 * 8 + cell / 8;
                    blocks.push((
                        environment::p(x, 3, z),
                        tile[cell as usize * tile.len() / 64],
                        0,
                    ));
                }
            }
            // Paired stone pixels gain and lose one through four layers.
            for i in 0..8 {
                for dx in 0..8 {
                    for dz in 0..32 {
                        let height = if (8..24).contains(&dz) { 1 + i / 2 } else { 0 };
                        for y in 3..=3 + height {
                            blocks.push((environment::p(-24 + i * 8 + dx, y as u8, 32 + dz), 1, 0));
                        }
                    }
                }
            }
            // Contain the source cells so they cannot flood the relief controls.
            for x in -25..=48 {
                for z in 15..=32 {
                    if x == -25 || x == 48 || z == 15 || z == 32 {
                        for y in 4..=13 {
                            blocks.push((environment::p(x, y, z), 20, 0));
                        }
                    }
                }
            }
            w.fixture_blocks(&blocks)?;
            let old = crate::inventory::PlayerState::empty();
            let mut new = old.clone();
            let pose = crate::play::Pose {
                pos: [8.5, 4., 8.5],
                look: [0., 0.],
            };
            new.slots[36] = Some(crate::inventory::Item::new(358, 1, 0));
            w.number_maps(&old, &mut new, pose)?;
            w.save_player("north", &pose, &new)?;
            environment::supplies(&w, "south", [12.5, 4., 8.5], &[(358, 1, 0)])?;
        }
        let g = Running::settings(dir.path(), &[], Some(Mode::Survival), 3, false).await?;
        let mut a = Peer::join(g.addr, "North").await?;
        let mut b = Peer::join(g.addr, "South").await?;
        async fn survey(peer: &mut Peer) -> Result<()> {
            let up = [45, 45, 45, 46, 46, 46, 46, 46];
            let down = [45, 45, 44, 45, 44, 44, 44, 44];
            let near = [50, 50, 49, 49, 49, 49, 48, 49, 48];
            let far = [50, 49, 50, 49, 49, 48, 49, 48, 48];

            for i in 0..near.len() {
                peer.await_map(|id, v| {
                    if v.starts_with(&[0, 60 + i as u8, 0]) {
                        eprintln!("column {i} {:?}", &v[68..74]);
                    }
                    id == 0
                        && v.starts_with(&[0, 60 + i as u8, 0])
                        && (i >= 4 || v[64..66] == [45, if i == 2 { 53 } else { 45 }])
                        && v[68] == near[i]
                        && v[69] == far[i]
                        && (i == 8 || v[70..74] == [44, up[i], 45, down[i]])
                })
                .await?;
            }
            Ok(())
        }
        tokio::try_join!(survey(&mut a), survey(&mut b))?;
        g.stop().await
    })
    .await?
}

#[tokio::test]
async fn a_builder_recolors_one_pixel_for_the_carrier_and_a_late_viewer_gets_the_whole_column()
-> Result<()> {
    for center in [0.5, 6.5, -1.5] {
        recolor(center).await?;
    }
    Ok(())
}

async fn recolor(center: f64) -> Result<()> {
    timeout(Duration::from_secs(30), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Creative))?;
            let pose = crate::play::Pose {
                pos: [8.5, 4., 8.5],
                look: [0., 0.],
            };
            let before = crate::inventory::PlayerState::empty();
            let mut after = before.clone();
            after.slots[36] = Some(crate::inventory::Item::new(358, 1, 0));
            w.number_maps(
                &before,
                &mut after,
                crate::play::Pose {
                    pos: [center, 4., center],
                    ..pose
                },
            )?;
            w.save_player("north", &pose, &after)?;
            w.save_player("south", &pose, &after)?;
        }
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "North").await?;
        let mut b = Peer::join(g.addr, "Builder").await?;
        b.travel([4., 4., 4.], false).await?;
        a.await_map(|id, v| id == 0 && v.len() == 131 && v[1] == 64 && v[67] == 5)
            .await?;
        b.select(1, 0).await?;
        for x in 0..8 {
            for z in 1..7 {
                if (3..=4).contains(&x) && (3..=4).contains(&z) {
                    continue;
                }
                b.use_face(x, 3, z, 1).await?;
                b.expect_change([x, 4, z], 1, 0).await?;
            }
        }
        a.await_map(|id, v| id == 0 && v == [0, 64, 64, 45]).await?;
        b.fence().await?;
        assert!(b.maps.is_empty());
        let mut c = Peer::join(g.addr, "South").await?;
        c.await_map(|id, v| id == 0 && v.len() == 131 && v[1] == 64 && v[67] == 45)
            .await?;
        g.stop().await
    })
    .await?
}

#[tokio::test]
async fn both_holders_receive_distant_and_foreign_maps_without_local_markers() -> Result<()> {
    use crate::{
        inventory::{Item, PlayerState},
        world::Dimension,
    };
    timeout(Duration::from_secs(25), async {
        let dir = tempfile::tempdir()?;
        let pose = crate::play::Pose {
            pos: [8.5, 4., 8.5],
            look: [0., 0.],
        };
        let mut pack = PlayerState::empty();
        for (i, dim) in [Dimension::Overworld, Dimension::Nether, Dimension::End]
            .into_iter()
            .enumerate()
        {
            let mut world = World::open_realm(dir.path(), Some(Mode::Survival), dim)?;
            let mut next = pack.clone();
            next.slots[36 + i] = Some(Item::new(358, 1, 0));
            let mut center = pose;
            if i == 0 {
                center.pos[0] = 1024.;
            }
            world.number_maps(&pack, &mut next, center)?;
            assert_eq!(next.slots[36 + i].as_ref().unwrap().damage, i as i16);
            pack = next;
        }
        {
            let world = World::open_mode(dir.path(), Some(Mode::Survival))?;
            world.save_player("north", &pose, &pack)?;
            world.save_player("south", &pose, &pack)?;
        }
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "North").await?;
        let mut b = Peer::join(g.addr, "South").await?;
        async fn inspect(p: &mut Peer) -> Result<()> {
            for n in 0..3 {
                p.await_map(|id, v| id == n && v.len() == 131 && v[1] == 64)
                    .await?;
                assert!(p.maps.iter().any(|(id, v)| *id == n && v == &[1]));
            }
            assert!(p.maps.iter().all(|(_, v)| match v[0] {
                1 => v.len() == 1,
                0 => v[3..].iter().all(|&pixel| pixel == 0),
                _ => false,
            }));
            Ok(())
        }
        tokio::try_join!(inspect(&mut a), inspect(&mut b))?;
        g.stop().await
    })
    .await?
}
