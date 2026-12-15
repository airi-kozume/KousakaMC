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
