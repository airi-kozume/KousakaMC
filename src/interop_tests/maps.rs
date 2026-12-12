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
