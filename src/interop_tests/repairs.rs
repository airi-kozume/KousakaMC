//! Repair observations in a personal grid and across opposite bench corners.
use super::{
    environment::{held, p, supplies},
    peer::Stack,
    *,
};
use crate::{config::Mode, inventory::PlayerState, play::Pose, world::World};

// Item, left and right input damage, observed output damage, optional enchantment IDs.
type Pair = (i16, i16, i16, i16, Option<i16>, Option<i16>);
const TOOLS: &[Pair] = &[
    (278, 1000, 1000, 283, None, None),
    (278, 1000, 1000, 283, Some(32), Some(34)),
    (257, 240, 210, 175, Some(32), None),
    (269, 51, 58, 45, None, None),
    (274, 110, 103, 69, None, None),
    (294, 30, 27, 22, None, None),
    (259, 57, 61, 48, None, None),
    (359, 185, 225, 149, None, None),
    (346, 60, 60, 50, None, None),
    (261, 255, 315, 148, Some(48), None),
    (278, 11, 23, 0, None, None),
    (278, 0, 0, 0, None, None),
];
const ARMOR: &[Pair] = &[
    (298, 51, 49, 40, Some(0), None),
    (303, 230, 226, 192, None, None),
    (308, 173, 184, 110, None, None),
    (313, 406, 405, 340, None, Some(0)),
    (314, 75, 71, 62, None, None),
];

#[tokio::test]
async fn restore_tools_and_show_each_repair_to_a_second_player() -> Result<()> {
    timeout(Duration::from_secs(20), repair(TOOLS, false)).await?
}
#[tokio::test]
async fn repair_each_armor_material_then_reload_without_enchantments() -> Result<()> {
    timeout(Duration::from_secs(20), repair(ARMOR, false)).await?
}
#[tokio::test]
async fn combine_enchanted_tools_across_the_workbench() -> Result<()> {
    timeout(Duration::from_secs(20), repair(&TOOLS[1..3], true)).await?
}

async fn repair(rows: &[Pair], bench: bool) -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    {
        let mut w = World::open_mode(dir, Some(Mode::Survival))?;
        w.fixture_blocks(&[(p(9, 4, 8), 58, 0), (p(10, 4, 7), 1, 0)])?;
        let mut inv = PlayerState::empty();
        let mut slot = 9;
        for &(item, left, right, _, first, second) in rows {
            for (wear, enchantment) in [(left, first), (right, second)] {
                let effects: Vec<_> = enchantment.map(|id| (id, 1)).into_iter().collect();
                let mut tool = enchanted_tools::tool(item, &effects)?;
                tool.damage = wear;
                inv.slots[slot] = Some(tool);
                slot += 1;
            }
        }
        for id in [257, 278] {
            inv.slots[slot] = Some(crate::inventory::Item::new(id, 1, 140));
            slot += 1;
        }
        w.save_player(
            "smith",
            &Pose {
                pos: [8.5, 4., 8.5],
                look: [0., 0.],
            },
            &inv,
        )?;
        supplies(&w, "helper", [10.5, 4., 8.5], &[])?;
    }
    let game = Running::start(dir).await?;
    let mut a = Peer::join(game.addr, "Smith").await?;
    let mut b = Peer::join(game.addr, "Helper").await?;
    held(&mut a, 8, -1, 0).await?;
    let w = if bench {
        a.open_container([9, 4, 8], 1, 9).await?.0
    } else {
        0
    };
    let offset = i16::from(bench);
    let mut slot = 9 + offset;
    let out = 44 + offset;
    let mut seq = 0;
    for &(item, left, right, damage, first, second) in rows {
        let start = slot;
        for (wear, ench, cell) in [(left, first, 1), (right, second, if bench { 9 } else { 4 })] {
            assert_eq!(a.slot_tags.contains_key(&(w, slot)), ench.is_some());
            click(&mut a, w, &mut seq, slot, Some((item, 1, wear))).await?;
            click(&mut a, w, &mut seq, cell, None).await?;
            slot += 1;
        }
        let repaired = Some((item, 1, damage));
        assert!(!a.slot_tags.contains_key(&(w, 0)));
        click(&mut a, w, &mut seq, 0, repaired).await?;
        click(&mut a, w, &mut seq, out, None).await?;
        b.equipped(a.entity, 0, (item, damage)).await?;
        click(&mut a, w, &mut seq, out, repaired).await?;
        click(&mut a, w, &mut seq, start, None).await?;
        b.equipped(a.entity, 0, (-1, 0)).await?;
    }
    for (cell, id) in [(1, 257), (2, 278)] {
        click(&mut a, w, &mut seq, slot, Some((id, 1, 140))).await?;
        click(&mut a, w, &mut seq, cell, None).await?;
        slot += 1;
    }
    click(&mut a, w, &mut seq, 0, None).await?;
    for (cell, id) in [(1, 257), (2, 278)] {
        click(&mut a, w, &mut seq, cell, Some((id, 1, 140))).await?;
        click(&mut a, w, &mut seq, slot - 3 + cell, None).await?;
    }
    a.socket.write_all(&[0x65, w]).await?;
    a.fence().await?;
    game.stop().await?;
    let game = Running::start(dir).await?;
    let mut a = Peer::join(game.addr, "Smith").await?;
    for (index, &(id, _, _, damage, _, _)) in rows.iter().enumerate() {
        let n = 9 + index * 2;
        assert_eq!(a.initial_inventory[n], Some((id, 1, damage)));
        assert!(!a.slot_tags.contains_key(&(0, n as i16)));
        assert_eq!(a.initial_inventory[n + 1], None);
    }
    if bench {
        let mut b = Peer::join(game.addr, "Helper").await?;
        click(&mut a, 0, &mut seq, 9, Some((278, 1, 283))).await?;
        click(&mut a, 0, &mut seq, 44, None).await?;
        held(&mut a, 8, 278, 283).await?;
        enchanted_tools::mine(&mut a, [10, 4, 7]).await?;
        b.expect_change([10, 4, 7], 0, 0).await?;
        b.spawned_item((4, 1, 0)).await?;
        b.equipped(a.entity, 0, (278, 284)).await?;
    }
    game.stop().await
}

async fn click(a: &mut Peer, w: u8, seq: &mut i16, slot: i16, expect: Stack) -> Result<()> {
    *seq += 1;
    assert!(a.click(w, slot, *seq, expect, false).await?.0);
    Ok(())
}
