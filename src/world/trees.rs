//! Grow player-planted trees as one edit across every affected column.
use super::{BlockPos, World, interaction::Change, random::Draw};
use std::collections::BTreeMap;

fn offset(p: BlockPos, x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos {
        x: p.x + x,
        y: (i32::from(p.y) + y) as u8,
        z: p.z + z,
    }
}

impl World {
    pub(super) fn grow_sapling(
        &self,
        p: BlockPos,
        species: u8,
        rng: &mut Draw,
        changes: &mut Vec<Change>,
    ) {
        let read = |q| self.planned(changes, q);
        let square = (species == 3)
            .then(|| {
                [(0, 0), (-1, 0), (0, -1), (-1, -1)]
                    .into_iter()
                    .map(|(x, z)| offset(p, x, 0, z))
                    .find(|&root| {
                        (0..2).all(|x| {
                            (0..2).all(|z| {
                                let (id, m) = read(offset(root, x, 0, z));
                                id == 6 && m & 3 == 3
                            })
                        })
                    })
            })
            .flatten();
        let root = square.unwrap_or(p);
        let width = if square.is_some() { 2 } else { 1 };
        let large_oak = species == 0 && rng.next(10) == 0;
        let height = match (species, width) {
            (3, 2) => 12 + rng.next(20),
            (1, _) => 6 + rng.next(4),
            (2, _) => 5 + rng.next(3),
            (3, _) => 4 + rng.next(9),
            _ if large_oak => 5 + rng.next(11),
            _ => 4 + rng.next(3),
        };
        if root.y == 0 || i32::from(root.y) + height + 2 > 255 {
            return;
        }
        let mut tree = BTreeMap::new();
        for dx in 0..width {
            for dz in 0..width {
                let soil = offset(root, dx, -1, dz);
                if !matches!(read(soil).0, 2 | 3) {
                    return;
                }
                tree.insert(soil, (3, 0));
            }
        }

        let mut trunk_height = height;
        if width == 2 {
            jungle_canopy(&mut tree, root, height, rng);
        } else if large_oak {
            trunk_height = oak_canopy(&mut tree, root, height, rng);
        } else if species == 1 {
            // The clearance extends beyond the actual branches on narrow tiers.
            let base = 1 + rng.next(2);
            let span = 2 + rng.next(2);
            for y in base..=height {
                for x in -span..=span {
                    for z in -span..=span {
                        let q = offset(root, x, y, z);
                        if !self.contains(q) || !matches!(read(q).0, 0 | 18) {
                            return;
                        }
                    }
                }
            }
            trunk_height = height - rng.next(3);
            spruce_canopy(&mut tree, root, height, base, span, rng.next(2));
        } else {
            broadleaf_canopy(&mut tree, root, height, species, rng);
        }
        for dx in 0..width {
            for dz in 0..width {
                let logs = trunk_height - i32::from(width == 2 && (dx != 0 || dz != 0));
                for dy in 0..logs {
                    tree.insert(offset(root, dx, dy, dz), (17, species));
                }
            }
        }
        // Refuse the entire growth when its trunk or crown intersects a building.
        // Unloaded borders are eligible again after the neighboring column is streamed.
        if tree.keys().any(|&q| {
            !self.contains(q)
                || q.y >= root.y
                    && !matches!(read(q).0, 0 | 18 | 31 | 106)
                    && !(q.y == root.y
                        && (root.x..root.x + width).contains(&q.x)
                        && (root.z..root.z + width).contains(&q.z)
                        && read(q).0 == 6)
        }) {
            return;
        }
        mark_wood_neighbors(&mut tree);
        if width == 2 {
            // Giant jungle trunks carry intermittent wall vines above the base.
            // Add them after clearance so a blocked face never cancels growth.
            for dy in 1..height - 3 {
                for dx in 0..2 {
                    for dz in 0..2 {
                        let log = offset(root, dx, dy, dz);
                        for (face, mask) in super::interaction::VINE_WALLS {
                            let Some(q) = log.adjacent(face) else {
                                continue;
                            };
                            if !tree.contains_key(&q)
                                && self.contains(q)
                                && read(q).0 == 0
                                && rng.next(3) != 0
                            {
                                tree.insert(q, (106, mask));
                            }
                        }
                    }
                }
            }
        }
        let growth: Vec<_> = tree
            .into_iter()
            .filter(|&(q, (id, m))| read(q) != (id.into(), m))
            .map(|(q, (id, m))| Change::new(q, id, m))
            .collect();
        changes.extend(growth);
    }
}

pub(super) fn mark_wood_neighbors(tree: &mut BTreeMap<BlockPos, (u8, u8)>) {
    // Leaf snapshots beside the growing trunk carry the check bit.
    let wood: Vec<_> = tree
        .iter()
        .filter_map(|(&q, &(id, _))| (id == 17).then_some(q))
        .collect();
    for log in wood {
        for dx in -1..=1 {
            for dz in -1..=1 {
                for dy in -1..=1 {
                    if let Some((18, m)) = tree.get_mut(&offset(log, dx, dy, dz)) {
                        *m |= 8;
                    }
                }
            }
        }
    }
}

pub(super) fn broadleaf_canopy(
    tree: &mut BTreeMap<BlockPos, (u8, u8)>,
    root: BlockPos,
    height: i32,
    species: u8,
    rng: &mut Draw,
) {
    for (dy, radius) in [
        (height - 3, 2_i32),
        (height - 2, 2),
        (height - 1, 1),
        (height, 1),
    ] {
        for dx in -radius..=radius {
            for dz in -radius..=radius {
                if dx.abs() == radius && dz.abs() == radius && (dy == height || rng.next(2) == 0) {
                    continue;
                }
                tree.insert(offset(root, dx, dy, dz), (18, species));
            }
        }
    }
}

/// Large oaks have overlapping four-level leaf clusters. Their outer
/// boughs rise toward the base of each cluster. The shortest forms
/// carry small side crowns without separate visible limbs.
pub(super) fn oak_canopy(
    tree: &mut BTreeMap<BlockPos, (u8, u8)>,
    root: BlockPos,
    top: i32,
    rng: &mut Draw,
) -> i32 {
    let trunk = top - if top < 7 { 1 } else { 2 };
    let mut centers = vec![offset(root, 0, top - 3, 0)];
    let per_level = match top {
        5..=10 => 1,
        11..=13 => 2,
        _ => 3,
    };
    for level in ((top + 1) * 3 / 10..=top - 4).rev() {
        for _ in 0..per_level {
            let angle = f64::from(rng.next(4096)) * std::f64::consts::TAU / 4096.;
            let reach = f64::from(top) * f64::from(9 + rng.next(28)) / 100.;
            let x = (reach * angle.cos()).round() as i32;
            let z = (reach * angle.sin()).round() as i32;
            centers.push(offset(root, x, level, z));
            let steps = x.abs().max(z.abs());
            let rise = (steps + 1) / 2;
            if level - rise < top / 4 + 1 {
                continue;
            }
            for i in 1..=steps {
                let interpolate = |n: i32| (f64::from(i * n) / f64::from(steps)).round() as i32;
                let y = level - rise + interpolate(rise);
                tree.insert(offset(root, interpolate(x), y, interpolate(z)), (17, 0));
            }
        }
    }
    for center in centers {
        for (dy, r) in [(0, 1_i32), (1, 2), (2, 2), (3, 1)] {
            for x in -r..=r {
                for z in -r..=r {
                    if x.abs() == r && z.abs() == r {
                        continue;
                    }
                    tree.entry(offset(center, x, dy, z)).or_insert((18, 0));
                }
            }
        }
    }
    trunk
}

/// Top-down spruce tiers observed on planted trees. A single-block
/// apex delays the widening pattern by one level.
fn spruce_canopy(
    tree: &mut BTreeMap<BlockPos, (u8, u8)>,
    root: BlockPos,
    top: i32,
    base: i32,
    span: i32,
    apex: i32,
) {
    let pattern = match span {
        2 => [0_i32, 1, 0, 1, 2, 1, 2, 1, 2, 1],
        _ => [0, 1, 0, 1, 2, 1, 2, 3, 1, 2],
    };
    for dy in base..=top {
        let radius = pattern[(apex + top - dy) as usize];
        spruce_tier(tree, root, dy, radius);
    }
}

fn spruce_tier(tree: &mut BTreeMap<BlockPos, (u8, u8)>, root: BlockPos, dy: i32, radius: i32) {
    for x in -radius..=radius {
        for z in -radius..=radius {
            if radius > 0 && x.abs() == radius && z.abs() == radius {
                continue;
            }
            tree.insert(offset(root, x, dy, z), (18, 1));
        }
    }
}

/// Natural taiga includes the planted silhouette and a second tall
/// form with a short crown and a long length of exposed trunk.
pub(super) fn wild_spruce(
    tree: &mut BTreeMap<BlockPos, (u8, u8)>,
    root: BlockPos,
    rng: &mut Draw,
) -> i32 {
    if rng.next(2) == 0 {
        let top = 6 + rng.next(4);
        spruce_canopy(
            tree,
            root,
            top,
            1 + rng.next(2),
            2 + rng.next(2),
            rng.next(2),
        );
        return top - rng.next(3);
    }
    let logs = 6 + rng.next(5);
    let radii: &[i32] = match rng.next(9) {
        0 => &[0, 1, 1],
        1 => &[0, 1, 1, 1],
        2..=4 => &[0, 1, 2, 1],
        5..=6 => &[0, 1, 2, 2, 1],
        _ => &[0, 1, 2, 3, 2],
    };
    for (depth, &radius) in radii.iter().enumerate() {
        spruce_tier(tree, root, logs + 1 - depth as i32, radius);
    }
    logs
}

/// Fit three observed foliage tiers to the main crown and each branch.
pub(super) fn jungle_canopy(
    tree: &mut BTreeMap<BlockPos, (u8, u8)>,
    root: BlockPos,
    height: i32,
    rng: &mut Draw,
) {
    let mut crowns = vec![(offset(root, 0, height, 0), 3)];
    let mut tip = height - 3 - rng.next(4);
    while tip >= height / 2 {
        let angle = std::f64::consts::TAU * f64::from(rng.next(4096)) / 4096.;
        let (south, east) = angle.sin_cos();
        // The observed limb rises twice. Its outer block is offset
        // one east and one south of the small crown's reference cell.
        for (reach, rise) in [(1., -2), (2., -1), (3., -1), (4., 0)] {
            let x = (1.5 + reach * east) as i32;
            let z = (1.5 + reach * south) as i32;
            tree.insert(offset(root, x, tip + rise, z), (17, 3));
            if rise == 0 {
                crowns.push((offset(root, x - 1, tip + 1, z - 1), 1));
            }
        }
        tip -= 2 + rng.next(4);
    }
    for (center, top) in crowns {
        for depth in 0..3 {
            let radius = top + depth;
            for x in -radius..=radius + 1 {
                for z in -radius..=radius + 1 {
                    // The northwest quadrant is shorter. The interior
                    // fills consistently, while the rim has gaps.
                    let outer = radius + i32::from(x >= 0 || z >= 0);
                    let d2 = x * x + z * z;
                    if d2 > outer * outer || d2 > (radius - 1) * (radius - 1) && rng.next(4) == 0 {
                        continue;
                    }
                    tree.entry(offset(center, x, -depth, z)).or_insert((18, 3));
                }
            }
        }
    }
}

#[test]
fn giant_growth_respects_buildings_on_branches_and_outer_canopy() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let mut world = World::open_mode(dir.path(), Some(crate::config::Mode::Survival))?;
    let root = BlockPos { x: 15, y: 4, z: 15 };
    let sites = [(0, 0), (0, 1), (1, 0), (1, 1)].map(|(x, z)| offset(root, x, 0, z));
    world.fixture_blocks(&sites.map(|p| (p, 6, 3)))?;
    let mut counts = [0_usize; 3];
    let mut heights = std::collections::BTreeSet::new();
    for seed in 0..80 {
        let mut shape = Vec::new();
        world.grow_sapling(root, 3, &mut Draw(seed), &mut shape);
        let height = shape.iter().map(|c| c.pos.y).max().unwrap() - root.y;
        heights.insert(height);
        for (level, n) in counts.iter_mut().enumerate() {
            *n += shape
                .iter()
                .filter(|c| c.id == 18 && c.pos.y == root.y + height - level as u8)
                .count();
        }
        for id in [17, 18] {
            let target = shape
                .iter()
                .filter(|c| c.id == id && !sites.iter().any(|s| (s.x, s.z) == (c.pos.x, c.pos.z)))
                .max_by_key(|c| c.pos.x.abs_diff(root.x) + c.pos.z.abs_diff(root.z))
                .unwrap()
                .pos;
            let mut blocked = vec![Change::new(target, 4, 0)];
            world.grow_sapling(root, 3, &mut Draw(seed), &mut blocked);
            assert_eq!(blocked.len(), 1, "seed {seed}, planned {id} at {target:?}");
            assert_eq!(world.planned(&blocked, target), (4, 0));
            for site in sites {
                assert_eq!(world.planned(&blocked, site), (6, 3));
            }
        }
    }
    eprintln!(
        "80 giant samples, heights {heights:?}, crown averages {:?}",
        counts.map(|n| n as f64 / 80.)
    );
    assert_eq!(heights.first(), Some(&12));
    assert_eq!(heights.last(), Some(&31));
    Ok(())
}

#[test]
fn broadleaf_tops_and_branch_obstruction() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let mut w = World::open_mode(dir.path(), Some(crate::config::Mode::Survival))?;
    let root = BlockPos { x: 8, y: 4, z: 8 };
    for species in [0, 2, 3] {
        w.fixture_blocks(&[(root, 6, species)])?;
        let mut tops = std::collections::BTreeSet::new();
        for seed in 0..512 {
            let mut tree = vec![];
            w.grow_sapling(root, species, &mut Draw(seed), &mut tree);
            let top = tree.iter().map(|c| c.pos.y).max().unwrap();
            tops.insert(top - root.y);
            let crown: Vec<_> = tree.iter().filter(|c| c.pos.y == top).collect();
            assert_eq!(crown.len(), 5);
            for c in crown {
                assert_eq!((c.id, c.meta & 7), (18, species));
                assert!(c.pos.x.abs_diff(root.x) + c.pos.z.abs_diff(root.z) <= 1);
            }
            if let Some(limb) = tree
                .iter()
                .find(|c| c.id == 17 && (c.pos.x != root.x || c.pos.z != root.z))
            {
                assert_eq!(species, 0);
                let mut blocked = vec![Change::new(limb.pos, 4, 0)];
                w.grow_sapling(root, species, &mut Draw(seed), &mut blocked);
                assert_eq!(blocked.len(), 1);
                assert_eq!(w.planned(&blocked, root), (6, 0));
                assert_eq!(w.planned(&blocked, limb.pos), (4, 0));
            }
        }
        let range = match species {
            0 => 4..=15,
            2 => 5..=7,
            _ => 4..=12,
        };
        assert_eq!(tops, range.collect());
    }
    Ok(())
}
