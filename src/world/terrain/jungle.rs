//! Dense undergrowth and layered jungle crowns in warm forest districts.
use super::{BlockPos, Column, Draw, Features, SEA, Terrain, apply_tree, structures::Village};
use crate::world::trees;
use std::collections::BTreeMap;

pub(super) const WARM: f64 = 0.45;
// A side crown can reach eight blocks east or south.
pub(super) const REACH: i32 = 8;

impl Terrain {
    pub(super) fn jungle(self, c: &mut Column, villages: &[Village], features: Features) {
        if features.canopies < 3 {
            return;
        }
        let (ox, oz) = (16 * c.x, 16 * c.z);
        let key = (c.x, c.z);
        let floor = |x: i32, z: i32| {
            if self.noise(x, z, 360, 132) <= WARM {
                return None;
            }
            let (y, base) = self.surface(x, z);
            if y <= SEA + 1
                || !matches!(
                    self.land_biome(key, features, (x, z), (y, base), villages),
                    21 | 22
                )
                || self.gallery_mouth(x, z, y)
                || self
                    .ravine((x.div_euclid(16), z.div_euclid(16)))
                    .and_then(|r| r.span(x, z))
                    .is_some_and(|(low, high)| (low..=high).contains(&y))
            {
                return None;
            }
            Some(y as u8)
        };
        for gz in (oz - REACH).div_euclid(3)..=(oz + 15 + REACH).div_euclid(3) {
            for gx in (ox - REACH).div_euclid(3)..=(ox + 15 + REACH).div_euclid(3) {
                let mut r = Draw(self.hash(gx, gz, 0x4a554e474c45));
                let roll = r.next(100);
                if roll >= 64 {
                    continue;
                }
                let giant = roll < 2;
                let span = if giant { 2 } else { 3 };
                let (x, z) = (gx * 3 + r.next(span), gz * 3 + r.next(span));
                let Some(y) = floor(x, z) else { continue };
                let mut root = BlockPos { x, y: y + 1, z };
                let mut tree = BTreeMap::new();
                if giant {
                    // Keep all four roots inside this candidate's grid cell.
                    let (Some(east), Some(south), Some(diagonal)) =
                        (floor(x + 1, z), floor(x, z + 1), floor(x + 1, z + 1))
                    else {
                        continue;
                    };
                    let sites = [(0, 0, y), (1, 0, east), (0, 1, south), (1, 1, diagonal)];
                    let high = y.max(east).max(south).max(diagonal);
                    if sites.iter().any(|&(_, _, h)| high - h > 1) {
                        continue;
                    }
                    root.y = high + 1;
                    let height = 11 + r.next(21);
                    trees::jungle_canopy(&mut tree, root, height, &mut r);
                    for (dx, dz, h) in sites {
                        if h < high {
                            super::put(c, x + dx, i32::from(high), z + dz, 3, 0);
                        }
                        for dy in root.y..root.y + (height as u8) - u8::from(dx != 0 || dz != 0) {
                            tree.insert(
                                BlockPos {
                                    x: x + dx,
                                    y: dy,
                                    z: z + dz,
                                },
                                (17, 3),
                            );
                        }
                    }
                } else if roll < 13 {
                    let (species, height) = if roll < 6 { (0, 4) } else { (3, 4 + r.next(9)) };
                    trees::broadleaf_canopy(&mut tree, root, height, species, &mut r);
                    for dy in 0..height as u8 {
                        tree.insert(
                            BlockPos {
                                y: root.y + dy,
                                ..root
                            },
                            (17, species),
                        );
                    }
                } else {
                    // Original shrubs have jungle wood and oak leaves.
                    for dy in 0..=2 {
                        let radius = 2_i32 - dy;
                        for dx in -radius..=radius {
                            for dz in -radius..=radius {
                                if radius > 0
                                    && dx.abs() == radius
                                    && dz.abs() == radius
                                    && r.next(2) == 0
                                {
                                    continue;
                                }
                                tree.insert(
                                    BlockPos {
                                        x: x + dx,
                                        y: root.y + dy as u8,
                                        z: z + dz,
                                    },
                                    (18, 0),
                                );
                            }
                        }
                    }
                    tree.insert(root, (17, 3));
                }
                trees::mark_wood_neighbors(&mut tree);
                apply_tree(c, tree);
            }
        }
        for i in 0..256 {
            if !matches!(c.biomes[i], 21 | 22) {
                continue;
            }
            let x = ox + i as i32 % 16;
            let z = oz + i as i32 / 16;
            let mut r = Draw(self.hash(x, z, 0x4645524e));
            if r.next(4) != 0 {
                continue;
            }
            let p = BlockPos {
                x,
                y: (self.surface(x, z).0 + 1) as u8,
                z,
            };
            if c.read(p).0 == 0 && c.read(p.adjacent(0).unwrap()).0 == 2 {
                c.set(p, 31, if r.next(4) == 0 { 2 } else { 1 });
            }
        }
    }
}

#[test]
fn jungle_density_includes_shrubs_ferns_and_vines() {
    let t = Terrain { seed: 12613 };
    let [
        mut sites,
        mut hills,
        mut shrubs,
        mut tall,
        mut ferns,
        mut vines,
    ] = [0_usize; 6];
    for cx in -4..=4 {
        for cz in -5..=10 {
            let c = t.column((cx, cz)).unwrap();

            for i in 0..256 {
                if !matches!(c.biomes[i], 21 | 22) {
                    continue;
                }
                sites += 1;
                if c.biomes[i] == 22 {
                    hills += 1;
                }
                let x = cx * 16 + i as i32 % 16;
                let z = cz * 16 + i as i32 / 16;
                let read = |y| c.read(BlockPos { x, y, z });
                let Some(y) = (62..148).rev().find(|y| matches!(read(*y).0, 2 | 3)) else {
                    continue;
                };
                if read(y + 1) == (17, 3) {
                    let h = (y + 1..182).take_while(|n| read(*n) == (17, 3)).count();
                    if h == 1 {
                        shrubs += 1;
                    } else {
                        tall += 1;
                    }
                }
                if read(y + 1) == (31, 2) {
                    ferns += 1;
                }
                vines += (y + 1..y + 34).filter(|n| read(*n).0 == 106).count();
            }
        }
    }
    eprintln!(
        "Jungle sites {sites} incl {hills} hills, {shrubs} shrubs, {tall} taller logs, {ferns} ferns and {vines} vines"
    );
    assert!(hills > 500 && sites - hills > 500);
    assert!((10.0..20.0).contains(&(shrubs as f64 * 256. / sites as f64)));
    assert!(tall > 100 && ferns > 100 && vines > 4000);
}

#[test]
fn old_taiga_cells_keep_their_prior_woodlands() -> anyhow::Result<()> {
    use crate::{
        config::{Generator, Mode},
        world::{Chunk, World},
    };
    let dir = tempfile::tempdir()?;
    let terrain = Terrain { seed: 12613 };
    let old = (0, 7);
    let new = (0, 8);
    let original;
    {
        let w = World::open_generated(
            dir.path(),
            Some(Mode::Survival),
            Generator::Overworld,
            Some(terrain.seed),
        )?;
        // This boundary shares its old cell with spawn. Simulate a complete
        // pre-jungle save, including the column created at world creation.
        let prior = Features {
            canopies: 2,
            ..Features::CURRENT
        };
        for key in [(0, 0), old] {
            let level = terrain.generate(key, true, prior)?;
            if key == old {
                assert_eq!(level.biomes[248], 4);
            }
            w.save_batch([&Chunk {
                level,
                extra: Default::default(),
            }])?;
        }
        original = w.saved_column(old)?.unwrap();
    }
    for _ in 0..2 {
        let mut w = World::open(dir.path())?;
        assert_eq!(w.terrain_features((1, 7))?.canopies, 2);
        w.load(new)?;
        let c = &w.columns[&new];
        for dz in 0..16 {
            assert_eq!(c.level.biomes[16 * dz + 8], if dz < 8 { 4 } else { 21 });
        }
        w.save_batch([c])?;
        assert_eq!(w.saved_column(old)?.as_ref(), Some(&original));
    }
    Ok(())
}
