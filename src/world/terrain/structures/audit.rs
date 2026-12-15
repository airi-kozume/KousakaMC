//! Check generated geometry, independent of the lane planner's height estimates.
use super::{Draw, Terrain, Village};
use crate::world::terrain::Features;
use std::collections::BTreeMap;

#[test]
fn dangerous_road_ends_fall_back_to_the_short_village() {
    // The original extended road would drop two blocks onto a river bank,
    // or six to seven into an open cave, just beyond the final gravel row.
    for (seed, x, z) in [
        (1, -852i32, -966i32),
        (2, 1377, 1618),
        (12, -54, -1238),
        (20, -1200, 392),
        (20, 1878, 714),
    ] {
        let t = Terrain { seed };
        for dz in [0, 47, 48] {
            let key = (x.div_euclid(16), (z + dz).div_euclid(16));
            let sites = t.planned_villages(key, Features::CURRENT);
            assert!(sites == t.villages(key), "seed {seed} column {key:?}");
            if dz == 0 {
                assert!(sites.iter().any(|v| (v.x, v.z) == (x, z)));
            }
        }
    }
}

#[test]
fn south_lane_sample() {
    let full = std::env::var_os("KOUSAKA_QA_VILLAGE_SWEEP").is_some();
    let mut counts = [0usize; 4];
    let mut sample = |seed, gx, gz| {
        let t = Terrain { seed };
        let (x, z, _) = t.village_candidate(gx, gz);
        let key = (x.div_euclid(16), z.div_euclid(16));
        let origin = |v: &Village| v.x == x && v.z == z;
        let old = t.villages(key).into_iter().find(origin);
        let new = t
            .planned_villages(key, Features::CURRENT)
            .into_iter()
            .find(origin);
        assert_eq!(old.map(|v| (v.y, v.mirrors)), new.map(|v| (v.y, v.mirrors)));
        counts[0] += 1;
        let Some(site) = new else { return };
        counts[1] += 1;
        if !site.long_lane {
            return;
        }
        counts[2] += 1;
        counts[3] += inspect(t, site);
    };
    if full {
        for seed in 1..=32 {
            for gx in -8..8 {
                for gz in -8..8 {
                    sample(seed, gx, gz);
                }
            }
        }
    } else {
        for (seed, gx, gz) in [(7261, 0, 0), (1, -4, 6), (1, 1, 7), (2, -3, -3)] {
            sample(seed, gx, gz);
        }
        assert_eq!(counts[2], 4);
    }
    println!("candidates, villages, long lanes, inspected columns: {counts:?}");
}

fn inspect(t: Terrain, s: Village) -> usize {
    let mut columns = BTreeMap::new();
    let mut block = |u, dy, v| {
        let p = s.at(u, dy, v);
        columns
            .entry(p.column())
            .or_insert_with(|| t.column(p.column()).unwrap())
            .read(p)
    };
    let context = (t.seed, s.x, s.z);
    for side in [-1, 1] {
        for u in 3..=8 {
            for v in 28..=34 {
                assert_eq!(block(u * side, 0, v), (4, 0), "{context:?}");
                assert!(
                    !matches!(block(u * side, -1, v).0, 0 | 8..=11),
                    "{context:?}"
                );
            }
        }
        for u in 2..=9 {
            for v in 27i32..=35 {
                let y = 4 + (3 - (v - 31).abs()).max(0);
                let roof = block(u * side, y, v);
                if v == 31 {
                    assert_eq!(roof.0, 5, "{context:?}");
                } else {
                    assert_eq!(roof, (53, if v < 31 { 2 } else { 3 }), "{context:?}");
                }
                assert!(
                    (y + 1..=18).all(|dy| block(u * side, dy, v).0 == 0),
                    "{context:?}"
                );
            }
        }
        let m = if (side < 0) ^ s.mirrors { 2 } else { 0 };
        assert_eq!(block(3 * side, 1, 31), (64, m), "{context:?}");
        assert_eq!(block(3 * side, 2, 31), (64, 8), "{context:?}");
        for u in [1, 2, 4, 5, 6] {
            assert!(
                (1..=2).all(|dy| block(u * side, dy, 31).0 == 0),
                "{context:?}"
            );
        }
    }
    let width = 7 + 6 * Draw(t.hash(s.x, s.z, 0x43524f50)).next(2);
    for i in 0..width {
        let u = i - 21;
        for v in 26..=34 {
            let id = if i % 6 == 0 || matches!(v, 26 | 34) {
                17
            } else if i % 6 == 3 {
                9
            } else {
                60
            };
            assert_eq!(block(u, 1, v), (id, 0), "{context:?}");
            assert!(!matches!(block(u, 0, v).0, 0 | 8..=11), "{context:?}");
            if id == 60 {
                assert!(matches!(block(u, 2, v), (59, 2..=7)), "{context:?}");
            }
            assert!(
                (3..=16).all(|dy| !matches!(block(u, dy, v).0, 17 | 18 | 106)),
                "{context:?}"
            );
        }
    }
    for u in -18..=-2 {
        for v in [24, 25] {
            assert_eq!(block(u, 0, v).0, 13, "{context:?}");
            assert!((1..=2).all(|dy| block(u, dy, v).0 == 0), "{context:?}");
        }
    }
    for u in -1..=1 {
        let mut h = 0;
        for v in 21..=53 {
            let top = (-18i32..=18)
                .rev()
                .find(|&dy| matches!(block(u, dy, v).0, 1..=3 | 12 | 13 | 24))
                .unwrap();
            assert!(
                (top - h).abs() <= 1,
                "{context:?} offset {u},{v} height {h} to {top}"
            );
            if v > 47 {
                let above = block(u, top + 1, v).0;
                if !matches!(above, 0 | 31 | 32 | 37 | 38 | 78) {
                    println!("Outside road {context:?} {u} {v} {above}");
                }
            }
            if v <= 47 {
                assert_eq!(block(u, top, v).0, 13, "{context:?}");
                assert!(!matches!(block(u, top - 1, v).0, 0 | 8..=11), "{context:?}");
                assert!(
                    (1..=2).all(|dy| block(u, top + dy, v).0 == 0),
                    "{context:?}"
                );
            }
            h = top;
        }
    }
    columns.len()
}

// Coordinates are in world space, independent of the lot transforms. A villager
// can be standing under the *opposite* cottage's roof while still on the street.
#[test]
fn occupied_entrances_have_clear_approaches_and_more_cover_inside() {
    use crate::world::{BlockPos, light::opacity};
    let mut columns = BTreeMap::new();
    // Door, inward step, five exterior samples (nearest first, 1 means shaded).
    for (seed, y, x, z, dx, dz, shade) in [
        (13, 82, 198, 35, 0, -1, 0b01111),
        (31, 76, 224, 206, 0, -1, 0b01111),
        (12, 93, 109, 162, 0, -1, 0b01111),
        (12, 93, 95, 170, 0, -1, 0),
        (12, 93, 90, 178, 0, 1, 0b10000),
        (13, 82, 215, 64, 1, 0, 0b10000),
        (31, 76, 207, 235, -1, 0, 0b10000),
        (18, 66, 68, 36, 0, 1, 0b10000),
        (18, 66, 47, 28, 0, -1, 0b10000),
        (12613, 72, 66, 34, 0, -1, 0b10000),
        (12613, 72, 87, 42, 0, 1, 0b10000),
        (12613, 72, 90, 34, 0, -1, 0b10000),
        (7261, 91, 171, 127, -1, 0, 0b10001),
        (7261, 91, 177, 127, 1, 0, 0b10001),
    ] {
        let mut block = |x, y, z| {
            let p = BlockPos { x, y, z };
            columns
                .entry((seed, p.column()))
                .or_insert_with(|| Terrain { seed }.column(p.column()).unwrap())
                .read(p)
        };
        let context = (seed, x, z);
        let meta = match (dx, dz) {
            (1, 0) => 0,
            (0, -1) => 1,
            (-1, 0) => 2,
            (0, 1) => 3,
            _ => unreachable!(),
        };
        assert_eq!(block(x, y, z), (64, meta), "{context:?}");
        assert_eq!(block(x, y + 1, z), (64, 8), "{context:?}");
        for d in [-1, 1] {
            let (a, b) = (x + d * dx, z + d * dz);
            assert_eq!(
                block(a, y - 1, b).0,
                if d < 0 { 13 } else { 4 },
                "{context:?}"
            );
            assert_eq!(block(a, y, b).0, 0, "{context:?}");
            assert_eq!(block(a, y + 1, b).0, 0, "{context:?}");
        }
        let mut cover = |side| {
            (1..=5).fold(0, |mask, i| {
                let (a, b) = (x + side * i * dx, z + side * i * dz);
                let roof = (y..=255).any(|h| opacity(block(a, h, b).0) > 0);
                (mask << 1) | i32::from(roof)
            })
        };
        assert_eq!(cover(1), 0b11111, "{context:?}");
        assert_eq!(cover(-1), shade, "{context:?}");
        // Both buildings can serve the visitor starting at (95, 174).
        if seed == 12 && matches!(x, 90 | 95) {
            let across = (x..=95).map(|a| (a, 174));
            let approach = (1..=3).map(|d| (x, z - d * dz));
            for (a, b) in across.chain(approach) {
                assert_eq!(block(a, y - 1, b).0, 13);
                assert!((y..=y + 1).all(|h| block(a, h, b).0 == 0));
            }
        }
        // The rear eave is above grass. One step north leads onto the open
        // gravel strip running east-west immediately outside the butcher.
        let eaves: &[(i32, u8, u16)] = match (seed, x) {
            (13, 198) => &[(198, 88, 5), (199, 87, 53)],
            (31, 224) => &[(220, 79, 53)],
            _ => &[],
        };
        for &(a, roof, id) in eaves {
            assert_eq!(block(a, y - 1, z + 2).0, 2);
            assert!((y..roof).all(|h| block(a, h, z + 2).0 == 0));
            assert_eq!(block(a, roof, z + 2).0, id);
            for u in x.min(a)..=x.max(a) {
                assert_eq!(block(u, y - 1, z + 1).0, 13);
                assert!((y..=255).all(|h| block(u, h, z + 1).0 == 0));
            }
        }
    }
}
