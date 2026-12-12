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
        let height = match (species, width) {
            (3, 2) => 12 + rng.next(19),
            (1, _) => 6 + rng.next(4),
            (2, _) => 5 + rng.next(3),
            (3, _) => 4 + rng.next(7),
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

        let mut crown = |dy: i32, radius: i32| {
            for dx in -radius..radius + width {
                for dz in -radius..radius + width {
                    let ax = (-dx).max(dx - width + 1).max(0);
                    let az = (-dz).max(dz - width + 1).max(0);
                    if radius > 0
                        && ax == radius
                        && az == radius
                        && (radius >= 3 || rng.next(2) == 0)
                    {
                        continue;
                    }
                    tree.insert(offset(root, dx, dy, dz), (18, species));
                }
            }
        };
        if width == 2 {
            for (dy, r) in [
                (height - 3, 2),
                (height - 2, 3),
                (height - 1, 3),
                (height, 2),
                (height + 1, 1),
            ] {
                crown(dy, r);
            }
        } else if species == 1 {
            for dy in 2..=height + 1 {
                let below_tip = height + 1 - dy;
                let radius = if below_tip == 0 {
                    0
                } else if below_tip < 3 || below_tip % 3 == 0 {
                    1
                } else {
                    2
                };
                crown(dy, radius);
            }
        } else {
            for (dy, r) in [
                (height - 3, 2),
                (height - 2, 2),
                (height - 1, 1),
                (height, 1),
            ] {
                crown(dy, r);
            }
        }
        for dx in 0..width {
            for dz in 0..width {
                let logs = height - i32::from(width == 2 && (dx != 0 || dz != 0));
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
        // Giant jungle trunks carry intermittent wall vines above the base.
        // Add them after clearance so a blocked face never cancels growth.
        if width == 2 {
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
