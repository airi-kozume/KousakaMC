//! Punch a large fireball while another player watches the same object.
use super::*;

async fn start(dir: &Path, pitch: f32) -> Result<(Running, Peer, Peer, i32, i32)> {
    let (game, mut a, mut b) = encounters::prepare_encounter(dir, 56, 2, false).await?;
    a.use_face(11, 3, 8, 1).await?;
    let ghast = a.mob().await?.id;
    assert_eq!(b.mob().await?.id, ghast);
    a.travel([4.5, 4., 8.5], false).await?;
    let mut look = vec![0x0c];
    look.extend((-90f32).to_be_bytes());
    look.extend(pitch.to_be_bytes());
    look.push(1);
    a.socket.write_all(&look).await?;
    let shot = a.object(63, ghast).await?;
    a.attack(shot.id).await?;
    assert_eq!(b.object(63, ghast).await?, shot);
    Ok((game, a, b, ghast, shot.id))
}

#[tokio::test]
async fn a_returned_fireball_kills_the_ghast_and_earns_five_experience() -> Result<()> {
    timeout(Duration::from_secs(17), async {
        let dir = tempfile::tempdir()?;
        let (game, mut a, mut b, ghast, shot) = start(dir.path(), 0.).await?;
        for p in [&mut a, &mut b] {
            p.wait_destroyed(shot).await?;
            assert!(p.velocities.contains(&(shot, [8000, 0, 0])));
            p.status(ghast, 2).await?;
            p.status(ghast, 3).await?;
            p.wait_destroyed(ghast).await?;
            while p.orbs.len() < 3 {
                p.packet(0x1a).await?;
                p.read_orb().await?;
            }
            let mut xp = p.orbs.values().map(|v| v.1).collect::<Vec<_>>();
            xp.sort();
            assert_eq!(xp, [1, 1, 3]);
            assert_eq!(p.vitals.unwrap().0, 20);
        }
        // Independent subscriptions can first see moving orbs on different ticks.
        for (id, (_, xp)) in &a.orbs {
            assert_eq!(b.orbs[id].1, *xp);
        }
        let blast = a.blast().await?;
        assert_eq!(blast.radius, 1.);
        assert_eq!(blast, b.blast().await?);
        game.stop().await?;
        let saved = splash::saved_creatures(dir.path(), (0, 0))?;
        assert!(!saved.contains_key("Ghast"));
        Ok::<_, anyhow::Error>(())
    })
    .await?
}

#[tokio::test]
async fn a_new_observer_sees_the_reflector_as_owner_and_a_distant_punch_is_ignored() -> Result<()> {
    timeout(Duration::from_secs(15), async {
        let dir = tempfile::tempdir()?;
        let (game, mut a, mut b, _, shot) = start(dir.path(), -70.).await?;
        for p in [&mut a, &mut b] {
            loop {
                let v = p.velocity(shot).await?;
                if v[1] > 0 {
                    assert_eq!(v, [2736, 7517, 0]);
                    break;
                }
            }
        }
        b.attack(shot).await?;
        b.fence().await?;
        // Wait until the first movement tick after the immediate turn.
        assert!(a.velocity(shot).await?[1] > 7517);
        let mut late = Peer::join(game.addr, "Scout").await?;
        let reflected = late.object(63, a.entity).await?;
        assert_eq!(reflected.id, shot);
        assert_eq!(reflected.motion, Some([273, 751, 0]));
        assert!(reflected.pos[1] > 208);
        game.stop().await
    })
    .await?
}

#[tokio::test]
async fn fire_resistance_blocks_ghast_contact_but_not_its_blast() -> Result<()> {
    // Same aim at launch. Stepping up into the shot moves the player's feet
    // inside the blast radius, with a different blast strength at each range.
    for (x, rise, protected, expected_hp) in [
        (2.5, false, true, 20),
        (2.5, false, false, 16),
        (2.5, true, true, 18),
        (2.5, true, false, 16),
        (-0.5, true, false, 15),
        (-0.5, true, true, 15),
    ] {
        intercept(x, rise, protected, expected_hp..=expected_hp, None).await?;
    }
    Ok(())
}

#[tokio::test]
async fn ghast_contact_and_excess_blast_damage_apply_matching_armor_protection() -> Result<()> {
    for enchantment in [1, 4] {
        intercept(2.5, false, false, 18..=19, Some((enchantment, 1))).await?;
    }
    // Blast Protection reduces only the extra damage unless the direct
    // hit is prevented entirely, in which case the whole blast is reduced.
    intercept(-0.5, true, false, 16..=17, Some((3, 2))).await?;
    intercept(-0.5, true, true, 18..=19, Some((3, 1))).await
}

async fn intercept(
    x: f64,
    rise: bool,
    protected: bool,
    expected: std::ops::RangeInclusive<i16>,
    armor: Option<(i16, i16)>,
) -> Result<()> {
    timeout(Duration::from_secs(16), async {
        let dir = tempfile::tempdir()?;
        let mut kit = crate::inventory::PlayerState::empty();
        if let Some((enchantment, _)) = armor {
            kit.slots[5] = enchanted_tools::tool(298, &[(enchantment, 4)])?.into();
            kit.slots[8] = enchanted_tools::tool(301, &[(enchantment, 4)])?.into();
        }
        let (game, mut a, mut b) =
            encounters::prepare_equipped_encounter(dir.path(), 56, 2, protected, kit).await?;
        a.use_face(11, 3, 8, 1).await?;
        let ghast = a.mob().await?.id;
        assert_eq!(b.mob().await?.id, ghast);
        a.travel([x, 4., 8.5], false).await?;
        let shot = a.object(63, ghast).await?;
        if rise {
            a.step([x, 4.42, 8.5], false).await?;
            a.step([x, 4.75, 8.5], false).await?;
            a.step([x, 5., 8.5], false).await?;
        }
        assert_eq!(b.object(63, ghast).await?, shot);
        let blast = a.blast().await?;
        assert_eq!(blast, b.blast().await?);
        let [bx, by, bz] = blast.center;
        let distance = (bx - x).hypot(by - a.pos[1]).hypot(bz - 8.5);
        eprintln!("target {x} rise {rise} resistance {protected} blast distance {distance}");
        assert_eq!(distance < 2., rise);
        for p in [&mut a, &mut b] {
            p.wait_destroyed(shot.id).await?;
            p.fence().await?;
        }
        if !expected.contains(&20) {
            b.status(a.entity, 2).await?;
        }
        a.fence().await?;
        assert!(expected.contains(&a.vitals.unwrap().0), "{:?}", a.vitals);
        if let Some((_, wear)) = armor {
            let (_, bag, _) = a.click(0, 9, 1, None, false).await?;
            for slot in [5, 8] {
                assert_eq!(bag[slot].unwrap().2, wear);
            }
        }
        assert!(!b.statuses.contains(&(a.entity, 2)));
        game.stop().await
    })
    .await?
}
