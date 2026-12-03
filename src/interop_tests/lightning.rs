//! Seed the normal storm clock while independent protocol players change its strike surface.
use super::{environment::supplies, *};
use crate::world::World;

// With the local players in chunk (0, 0), the first selected cell is (15, 8).
pub(super) const STRIKE: u64 = 0x2983_451e_d110_0a5a;

#[tokio::test]
async fn storm_over_two_pens_changes_the_pig_and_creeper_then_survivors_face_the_charged_blast()
-> Result<()> {
    timeout(Duration::from_secs(35), async {
        let tmp = tempfile::tempdir()?;
        weather::prepare(tmp.path(), true, 12000)?;
        {
            let mut w = World::open(tmp.path())?;
            let mut walls = Vec::new();
            for (x, z) in [(14, 8), (16, 8), (14, 14)] {
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    for y in [4, 5] {
                        walls.push((
                            crate::world::BlockPos {
                                x: x + dx,
                                y,
                                z: z + dz,
                            },
                            20,
                            0,
                        ));
                    }
                }
            }
            w.fixture_blocks(&walls)?;
            for (name, x) in [("keeper", 13.5), ("witness", 11.5), ("visitor", 10.5)] {
                supplies(&w, name, [x, 4., 10.5], &[])?;
            }
        }
        let game = Running::start(tmp.path()).await?;
        let mut a = Peer::join(game.addr, "Keeper").await?;
        let mut b = Peer::join(game.addr, "Witness").await?;
        let mut ids = Vec::new();
        for (kind, x, z) in [(90, 14, 8), (50, 16, 8), (90, 14, 14)] {
            a.select(383, kind).await?;
            a.use_face(x, 3, z, 1).await?;
            let m = a.mob().await?;
            assert_eq!(m.kind, kind as u8);
            assert_eq!(m.id, b.mob().await?.id);
            if kind == 50 {
                assert_eq!(m.meta[&17], 0);
            }
            ids.push(m.id);
        }
        game.state.upgrade().unwrap().replay_lightning(STRIKE)?;
        let impact = [15, 6, 8];
        assert_eq!(a.bolt(impact).await?, b.bolt(impact).await?);
        for p in [&mut a, &mut b] {
            p.wait_destroyed(ids[0]).await?;
            p.field(ids[1], 17, 1).await?;
            assert!(!p.removed.contains(&ids[2]));
        }
        let pigman = a.mob().await?;
        assert_eq!((pigman.kind, b.mob().await?.id), (57, pigman.id));
        assert_ne!(pigman.id, ids[0]);
        for p in [&mut a, &mut b] {
            p.travel([9.5, 4., 20.5], false).await?;
            p.fence().await?;
        }
        let mut visitor = Peer::join(game.addr, "Visitor").await?;
        verify_herd(&mut visitor).await?;
        game.stop().await?;
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_CHARGED_FIELD") {
            export_region_fixture(tmp.path(), Path::new(&dest))?;
        }
        let game =
            Running::configured(tmp.path(), &[], Some(crate::config::Mode::Survival)).await?;
        let mut a = Peer::join(game.addr, "Keeper").await?;
        let mut b = Peer::join(game.addr, "Witness").await?;
        let charged = verify_herd(&mut a).await?;
        assert_eq!(verify_herd(&mut b).await?, charged);
        a.travel([16.5, 4., 8.5], false).await?;
        for p in [&mut a, &mut b] {
            p.field(charged, 16, 1).await?;
        }
        let blast = b.blast().await?;
        assert_eq!(blast, a.blast().await?);
        assert_eq!(blast.radius, 6.);
        assert!(!blast.cells.is_empty());
        for p in [&mut a, &mut b] {
            p.wait_destroyed(charged).await?;
        }
        game.stop().await
    })
    .await?
}

async fn verify_herd(p: &mut Peer) -> Result<i32> {
    let mut kinds = Vec::new();
    let mut charged = None;
    for _ in 0..3 {
        let mob = p.mob().await?;
        kinds.push(mob.kind);
        if mob.kind == 50 {
            assert_eq!(mob.meta[&17], 1);
            charged = Some(mob.id);
        }
    }
    kinds.sort_unstable();
    assert_eq!(kinds, [50, 57, 90]);
    Ok(charged.unwrap())
}

#[tokio::test]
async fn storm_watchers_raise_a_glass_tower_and_see_the_bolt_land_at_its_new_height() -> Result<()>
{
    timeout(Duration::from_secs(25), async {
        let tmp = tempfile::tempdir()?;
        weather::prepare(tmp.path(), true, 12000)?;
        {
            let w = World::open(tmp.path())?;
            for (name, x) in [
                ("builder", 13.5),
                ("lookout", 11.5),
                ("distant", 526.),
                ("beyond", 527.),
            ] {
                supplies(&w, name, [x, 4., 8.5], &[])?;
            }
        }
        let game = Running::start(tmp.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Lookout").await?;
        let mut c = Peer::join(game.addr, "Distant").await?;
        let mut d = Peer::join(game.addr, "Beyond").await?;
        assert!(!c.loaded((0, 0)));
        let state = game.state.upgrade().unwrap();
        state.replay_lightning(STRIKE)?;
        let ground = [15, 4, 8];
        let first = a.bolt(ground).await?;
        assert_eq!(b.bolt(ground).await?, first);
        assert_eq!(c.bolt(ground).await?, first);
        a.select(20, 0).await?;
        for y in 3..7 {
            a.use_face(15, y, 8, 1).await?;
            b.expect_change([15, i32::from(y) + 1, 8], 20, 0).await?;
        }
        state.replay_lightning(STRIKE)?;
        let top = [15, 8, 8];
        let next = b.bolt(top).await?;
        assert_ne!(first, next);
        assert_eq!(a.bolt(top).await?, next);
        assert_eq!(c.bolt(top).await?, next);
        d.fence().await?;
        assert!(
            d.lightning
                .iter()
                .all(|(id, _)| *id != first && *id != next)
        );
        let mut late = Peer::join(game.addr, "Visitor").await?;
        assert_eq!(late.at(15, 7, 8).id, 20);
        late.fence().await?;
        assert!(late.lightning.iter().all(|(id, _)| *id != next));
        drop(state);
        game.stop().await?;
        if let Some(dest) = std::env::var_os("KOUSAKA_QA_STORM_CLIENT") {
            let out = Path::new(&dest);
            export_region_fixture(tmp.path(), out)?;
            World::open(out)?.save_player(
                "houseprobe",
                &crate::play::Pose {
                    pos: [8.5, 4., 8.5],
                    look: [-90., -28.],
                },
                &crate::inventory::PlayerState::empty(),
            )?;
        }
        let game = Running::start(tmp.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Lookout").await?;
        game.state.upgrade().unwrap().replay_lightning(STRIKE)?;
        assert_eq!(a.bolt(top).await?, b.bolt(top).await?);
        game.stop().await
    })
    .await?
}
