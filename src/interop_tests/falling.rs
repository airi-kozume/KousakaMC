//! Protocol 29 uses separate object IDs for sand and gravel.
use super::{
    environment::{held, p, supplies},
    *,
};
use crate::{config::Mode, world::World};

#[tokio::test]
async fn dig_out_a_stack_watch_the_objects_then_resume_both_falls_after_shutdown() -> Result<()> {
    timeout(Duration::from_secs(18), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Creative))?;
            w.fixture_blocks(&[
                (p(16, 21, 8), 1, 0),
                (p(16, 22, 8), 12, 0),
                (p(16, 23, 8), 13, 0),
            ])?;
            supplies(&w, "miner", [14.5, 20., 8.5], &[])?;
            supplies(&w, "watcher", [18.5, 20., 8.5], &[])?;
        }
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Miner").await?;
        let mut b = Peer::join(g.addr, "Watcher").await?;
        a.dig(16, 21, 8).await?;
        for (kind, y) in [(70, 22), (71, 23)] {
            let body = a.object(kind, 0).await?;
            assert_eq!(body, b.object(kind, 0).await?);
            assert_eq!(body.pos, [528, 32 * y + 16, 272]);
            for peer in [&mut a, &mut b] {
                assert_eq!(peer.velocity(body.id).await?, [0; 3]);
                peer.expect_change([16, y, 8], 0, 0).await?;
            }
        }
        g.stop().await?;
        if let Some(dest) = std::env::var_os("KOUSAKA_EXPORT_FALL") {
            export_region_fixture(dir.path(), Path::new(&dest))?;
        }
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Miner").await?;
        let mut b = Peer::join(g.addr, "Visitor").await?;
        for (kind, y, tile) in [(70, 4, 12), (71, 5, 13)] {
            let body = a.object(kind, 0).await?;
            assert!(body.pos[1] > 6 * 32);
            for peer in [&mut a, &mut b] {
                let entity = peer.object(kind, 0).await?;
                assert_eq!(entity.id, body.id);
                peer.wait_destroyed(body.id).await?;
                peer.expect_change([16, y, 8], tile, 0).await?;
                assert!(!peer.saw_drop(tile as i16));
            }
        }
        g.stop().await?;
        let g = Running::start(dir.path()).await?;
        let mut b = Peer::join(g.addr, "Watcher").await?;
        b.fence().await?;
        assert_eq!(b.at(16, 4, 8).id, 12);
        assert_eq!(b.at(16, 5, 8).id, 13);
        for y in 21..=23 {
            assert_eq!(b.at(16, y, 8).id, 0);
        }
        assert!(b.objects.iter().all(|o| !matches!(o.kind, 70 | 71)));
        g.stop().await
    })
    .await?
}
#[tokio::test]
async fn sand_turns_into_items_on_a_torch_and_half_slab_but_replaces_water() -> Result<()> {
    timeout(Duration::from_secs(20), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[
                (p(15, 8, 8), 1, 0),
                (p(15, 8, 10), 1, 0),
                (p(15, 8, 12), 1, 0),
                (p(16, 4, 8), 50, 5),
                (p(16, 4, 10), 44, 0),
                (p(16, 4, 12), 9, 0),
                (p(15, 4, 12), 1, 0),
                (p(17, 4, 12), 1, 0),
                (p(16, 4, 11), 1, 0),
                (p(16, 4, 13), 1, 0),
            ])?;
            supplies(&w, "miner", [12.5, 4., 10.5], &[(12, 3, 0)])?;
            supplies(&w, "watcher", [20.5, 4., 10.5], &[])?;
        }
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Miner").await?;
        let mut b = Peer::join(g.addr, "Watcher").await?;
        held(&mut a, 0, 12, 0).await?;
        for z in [8, 10, 12] {
            a.use_face(15, 8, z, 5).await?;
            let body = a.object(70, 0).await?;
            assert_eq!(b.object(70, 0).await?, body);
            for peer in [&mut a, &mut b] {
                peer.wait_destroyed(body.id).await?;
                if z == 12 {
                    peer.expect_change([16, 4, z], 12, 0).await?;
                } else {
                    assert_eq!(peer.drop_of_kind(12).await?.1, (12, 1, 0));
                }
                peer.objects.clear();
            }
        }
        g.stop().await?;
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Miner").await?;
        assert_eq!(a.initial_inventory[36], None);
        assert_eq!(a.at(16, 4, 8).id, 50);
        assert_eq!(a.at(16, 4, 10).id, 44);
        assert_eq!(a.at(16, 4, 12).id, 12);
        a.expect_drops(12, 2).await?;
        g.stop().await
    })
    .await?
}

const CONTACTS: [(i32, i32); 8] = [
    (2, 2),
    (3, 2),
    (6, 2),
    (8, 2),
    (2, 6),
    (4, 6),
    (4, 9),
    (6, 9),
];
fn contact_course(dir: &std::path::Path) -> Result<()> {
    let mut w = World::open_mode(dir, Some(Mode::Creative))?;
    let mut terrain = Vec::new();
    let mut vehicles = Vec::new();
    for (i, (x, z)) in CONTACTS.into_iter().enumerate() {
        terrain.push((p(x, 7, z), 1, 0));
        terrain.push((p(x, 8, z), 12 + (i % 2) as u8, 0));
        if i < 2 {
            terrain.push((p(x, 4, z), 30, 0));
        }
    }
    use fastnbt::Value;
    for (x, z, name) in [
        (6.5, 2.5, "Minecart"),
        (8.5, 2.5, "Minecart"),
        (2.5, 6.5, "Boat"),
        (4.5, 6.5, "Boat"),
        (10.5, 2.5, "Minecart"),
    ] {
        vehicles.push(super::encounters::native_mob(
            name,
            [x, 4.501, z],
            &[
                ("Type", Value::Int(0)),
                ("Motion", Value::List(vec![Value::Double(0.); 3])),
                ("Rotation", Value::List(vec![Value::Float(0.); 2])),
                ("OnGround", Value::Byte(1)),
            ],
        ));
    }
    for (x, z) in [(2.5, 6.5), (4.5, 6.5), (10.5, 2.5), (12.5, 2.5)] {
        vehicles.push(super::encounters::native_mob(
            "Item",
            [x, 5.75, z],
            &[
                ("Motion", Value::List(vec![Value::Double(0.); 3])),
                ("Rotation", Value::List(vec![Value::Float(0.); 2])),
                ("Health", Value::Short(5)),
                ("Age", Value::Short(30)),
                (
                    "Item",
                    Value::Compound(crate::inventory::Item::new(264, 1, 0).native_stack()?),
                ),
            ],
        ));
    }
    for x in 2..=9 {
        for z in [8, 10] {
            terrain.push((p(x, 4, z), 1, 0));
        }
        terrain.push((p(x, 4, 9), 9, (x - 2) as u8));
    }
    for x in [1, 10] {
        terrain.push((p(x, 4, 9), 1, 0));
    }
    for x in [4, 6, 8] {
        terrain.push((p(x, 6, 5), 1, 0));
    }
    w.fixture_blocks(&terrain)?;
    for (name, x) in [("miner", 4.5), ("watcher", 6.5), ("visitor", 8.5)] {
        supplies(&w, name, [x, 7., 5.5], &[])?;
    }
    drop(w);
    super::encounters::seed_entities(dir, vehicles)?;
    if let Some(dest) = std::env::var_os("KOUSAKA_QA_FALL_CONTACT") {
        export_region_fixture(dir, std::path::Path::new(&dest))?;
    }
    Ok(())
}

async fn check_decks(peer: &mut Peer) -> Result<()> {
    let mut markers = peer
        .expect_drops(264, 4)
        .await?
        .into_iter()
        .map(|(id, _, _)| peer.movement[&id])
        .collect::<Vec<_>>();
    markers.sort_unstable();
    assert_eq!(
        markers,
        [
            [80, 151, 208],
            [144, 151, 208],
            [336, 132, 80],
            [400, 132, 80]
        ]
    );
    peer.expect_drops(12, 1).await?;
    peer.expect_drops(13, 1).await?;
    Ok(())
}

#[tokio::test]
async fn two_miners_release_sand_and_gravel_over_webs_vehicles_and_running_water() -> Result<()> {
    timeout(Duration::from_secs(25), async {
        let dir = tempfile::tempdir()?;
        contact_course(dir.path())?;
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Miner").await?;
        let mut b = Peer::join(g.addr, "Watcher").await?;
        for peer in [&mut a, &mut b] {
            peer.expect_drops(264, 4).await?;
            assert_eq!(peer.at(4, 4, 9).meta, 2);
            assert_eq!(peer.at(6, 4, 9).meta, 4);
        }
        for (x, z) in CONTACTS {
            a.dig(x, 7, z).await?;
        }
        let mut actors = vec![];
        for (i, (x, z)) in CONTACTS.into_iter().enumerate() {
            let pos = [x * 32 + 16, 272, z * 32 + 16];
            let kind = 70 + (i % 2) as u8;
            let first = a.object_at(kind, pos).await?;
            assert_eq!(first, b.object_at(kind, pos).await?);
            actors.push(first.id);
        }
        for peer in [&mut a, &mut b] {
            for (i, (x, z)) in CONTACTS.into_iter().enumerate().skip(2) {
                peer.wait_destroyed(actors[i]).await?;
                let block = 12 + (i % 2) as u8;
                if i == 4 || i == 5 {
                    let d = peer.expect_drops(i16::from(block), 1).await?;
                    assert_eq!(d[0].2, [x * 32 + 16, 162, z * 32 + 16]);
                } else {
                    peer.expect_change([x, 4, z], block, 0).await?;
                }
            }
            assert!(!peer.removed.contains(&actors[0]));
            assert!(!peer.removed.contains(&actors[1]));
            check_decks(peer).await?;
        }
        let mut visitor = Peer::join(g.addr, "Visitor").await?;
        check_decks(&mut visitor).await?;
        for (i, &id) in actors[..2].iter().enumerate() {
            let held = visitor.object(70 + i as u8, 0).await?;
            assert_eq!(held.id, id);
            assert!((154..=167).contains(&held.pos[1]), "{held:?}");
        }
        g.stop().await?;

        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Miner").await?;
        let mut b = Peer::join(g.addr, "Watcher").await?;
        for peer in [&mut a, &mut b] {
            check_decks(peer).await?;
        }
        for (i, (x, z)) in CONTACTS[..2].iter().copied().enumerate() {
            let id = a.object(70 + i as u8, 0).await?.id;
            assert_eq!(id, b.object(70 + i as u8, 0).await?.id);
            a.dig(x, 4, z).await?;
            for peer in [&mut a, &mut b] {
                peer.wait_destroyed(id).await?;
                peer.expect_change([x, 4, z], 12 + i as u8, 0).await?;
            }
        }
        g.stop().await?;
        let g = Running::start(dir.path()).await?;
        let mut c = Peer::join(g.addr, "Visitor").await?;
        check_decks(&mut c).await?;
        for (i, (x, z)) in CONTACTS.into_iter().enumerate() {
            assert_eq!(
                c.at(x, 4, z).id,
                if i == 4 || i == 5 {
                    0
                } else {
                    12 + (i % 2) as u16
                }
            );
        }
        assert!(c.objects.iter().all(|o| !matches!(o.kind, 70 | 71)));
        g.stop().await
    })
    .await?
}

#[tokio::test]
async fn dragon_egg_lands_on_grass_or_drops_intact_over_a_torch() -> Result<()> {
    timeout(Duration::from_secs(25), async {
        let dir = tempfile::tempdir()?;
        {
            let mut w = World::open_mode(dir.path(), Some(Mode::Survival))?;
            w.fixture_blocks(&[
                (p(15, 8, 8), 1, 0),
                (p(15, 8, 10), 1, 0),
                (p(16, 4, 10), 50, 5),
            ])?;
            supplies(&w, "miner", [12.5, 4., 9.5], &[(122, 2, 0)])?;
            supplies(&w, "watcher", [20.5, 4., 9.5], &[])?;
        }
        let g = Running::start(dir.path()).await?;
        let mut a = Peer::join(g.addr, "Miner").await?;
        let mut b = Peer::join(g.addr, "Watcher").await?;
        held(&mut a, 0, 122, 0).await?;
        for z in [8, 10] {
            a.use_face(15, 8, z, 5).await?;
            let obj = a.object(74, 0).await?;
            assert_eq!(obj, b.object(74, 0).await?);
            assert_eq!(obj.pos, [528, 272, z * 32 + 16]);
            for peer in [&mut a, &mut b] {
                peer.wait_destroyed(obj.id).await?;
                if z == 8 {
                    peer.expect_change([16, 4, z], 122, 0).await?;
                } else {
                    assert_eq!(peer.drop_of_kind(122).await?.1, (122, 1, 0));
                }
                peer.objects.clear();
            }
        }
        g.stop().await?;
        let g = Running::start(dir.path()).await?;
        let a = Peer::join(g.addr, "Miner").await?;
        assert_eq!(a.at(16, 4, 8).id, 122);
        assert_eq!(a.at(16, 4, 10).id, 50);
        assert_eq!(a.initial_inventory[36], None);
        g.stop().await
    })
    .await?
}

#[tokio::test]
async fn dragon_egg_survival_clicks_relocate_and_creative_dig_removes() -> Result<()> {
    timeout(Duration::from_secs(45), async {
        for (mode, dig) in [
            (Mode::Survival, true),
            (Mode::Survival, false),
            (Mode::Creative, true),
            (Mode::Creative, false),
        ] {
            let dir = tempfile::tempdir()?;
            {
                let mut w = World::open_mode(dir.path(), Some(mode))?;
                w.fixture_blocks(&[(p(15, 4, 8), 122, 0)])?;
                supplies(&w, "keeper", [12.5, 4., 8.5], &[])?;
                supplies(&w, "witness", [18.5, 4., 8.5], &[])?;
            }
            let g = Running::start(dir.path()).await?;
            let mut a = Peer::join(g.addr, "Keeper").await?;
            let mut b = Peer::join(g.addr, "Witness").await?;
            if dig {
                a.dig(15, 4, 8).await?;
            } else {
                a.use_face(15, 4, 8, 1).await?;
            }
            for peer in [&mut a, &mut b] {
                peer.expect_change([15, 4, 8], 0, 0).await?;
            }
            let removed = matches!(mode, Mode::Creative) && dig;
            if !removed {
                let [x, y, z] = a.next_block_of_kind(122).await?;
                b.expect_change([x, y, z], 122, 0).await?;
                assert!((x - 15).abs() <= 15 && (z - 8).abs() <= 15 && (4..=11).contains(&y));
                if y > 4 {
                    let fall = a.object(74, 0).await?;
                    assert_eq!(fall, b.object(74, 0).await?);
                    for peer in [&mut a, &mut b] {
                        peer.wait_destroyed(fall.id).await?;
                        peer.expect_change([x, 4, z], 122, 0).await?;
                    }
                }
            }
            for peer in [&mut a, &mut b] {
                peer.fence().await?;
                assert!(!peer.saw_drop(122));
            }
            g.stop().await?;
            let g = Running::start(dir.path()).await?;
            let c = Peer::join(g.addr, "Keeper").await?;
            let eggs = (0..=30)
                .flat_map(|x| (-7..=23).map(move |z| (x, z)))
                .filter(|&(x, z)| c.at(x, 4, z).id == 122)
                .count();
            assert_eq!(eggs, usize::from(!removed));
            g.stop().await?;
        }
        Ok(())
    })
    .await?
}
