//! Kousaka terrain revision 1. Every feature has a world-space origin. A
//! column evaluates just the origins whose footprints could intersect it.
mod coast;
mod dungeon;
mod end;
mod features;
mod fortress;
mod island;
mod jungle;
mod marsh;
mod nether;
mod ponds;
mod springs;
mod stronghold;
pub(super) use features::Features;
pub(super) use stronghold::frame;
mod ravine;
mod repair;
mod ridges;
mod river;
mod structures;
mod winter;
use super::{BlockPos, Column, Coord, Section, Tags, array};
use fastnbt::{IntArray, Value};

const SEA: i32 = 62;
// The longest oak limb extends five blocks and its leaves another two.
const CROWN_REACH: i32 = 7;

#[derive(Clone, Copy)]
pub(super) struct Terrain {
    pub seed: i64,
}

use super::random::{Draw, mix};
fn smooth(t: f64) -> f64 {
    t * t * (3. - 2. * t)
}
fn blend(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

impl Terrain {
    fn hash(self, x: i32, z: i32, salt: u64) -> u64 {
        mix((self.seed as u64)
            ^ (x as u64).wrapping_mul(0x517cc1b727220a95)
            ^ (z as u64).wrapping_mul(0x9e3779b97f4a7c15)
            ^ salt.wrapping_mul(0xd1b54a32d192ed03))
    }
    fn noise(self, x: i32, z: i32, scale: i32, salt: u64) -> f64 {
        let (a, b) = (x.div_euclid(scale), z.div_euclid(scale));
        let tx = smooth(x.rem_euclid(scale) as f64 / scale as f64);
        let tz = smooth(z.rem_euclid(scale) as f64 / scale as f64);
        let sample = |i, j| (self.hash(i, j, salt) >> 11) as f64 / (1u64 << 52) as f64 - 1.;
        blend(
            blend(sample(a, b), sample(a + 1, b), tx),
            blend(sample(a, b + 1), sample(a + 1, b + 1), tx),
            tz,
        )
    }
    fn surface(self, x: i32, z: i32) -> (i32, i8) {
        let land = self.noise(x, z, 192, 1);
        let ridges = self.noise(x, z, 120, 2).max(0.);
        let hill = ridges * (land + 0.6).clamp(0., 1.);
        let h = (68.
            + 26. * land
            + 41. * hill
            + (5. + 12. * hill) * self.noise(x, z, 49, 3)
            + 2.8 * self.noise(x, z, 17, 4))
        .round() as i32;
        let biome = if h < SEA - 3 {
            0
        } else if hill > 0.46 {
            3
        } else if self.noise(x, z, 160, 5) > 0.43 {
            2
        } else if self.noise(x, z, 100, 6) > 0.12 {
            4
        } else {
            1
        };
        (h, biome)
    }
    pub(super) fn spawn(self) -> anyhow::Result<[i32; 3]> {
        // Inspect finished terrain so an entrance, roof or tree cannot occupy the spawn.
        for ring in 0i32.. {
            for dz in -ring..=ring {
                for dx in -ring..=ring {
                    if dx.abs().max(dz.abs()) != ring {
                        continue;
                    }
                    let (x, z) = (dx * 16 + 8, dz * 16 + 8);
                    let (h, _) = self.surface(x, z);
                    if h <= SEA {
                        continue;
                    }
                    let c = self.column((dx, dz))?;
                    for y in (SEA + 1..=h + 6).rev() {
                        let read = |y| c.read(BlockPos { x, y: y as u8, z }).0;
                        if matches!(read(y), 2 | 3 | 12 | 13)
                            && matches!(read(y + 1), 0 | 78)
                            && read(y + 2) == 0
                        {
                            return Ok([x, y + 1, z]);
                        }
                    }
                }
            }
        }
        unreachable!()
    }
    pub(super) fn column(self, key: Coord) -> anyhow::Result<Column> {
        self.generate(key, true, Features::CURRENT)
    }
    fn column_layout(self, key: Coord, raised: bool) -> anyhow::Result<Column> {
        self.generate(key, raised, Features::LEGACY)
    }
    pub(super) fn generate(
        self,
        key: Coord,
        raised: bool,
        features: Features,
    ) -> anyhow::Result<Column> {
        let ravine = (features.ravines == 1).then(|| self.ravine(key)).flatten();
        let (ox, oz) = (key.0 * 16, key.1 * 16);
        let mut c = Column {
            x: key.0,
            z: key.1,
            sections: Vec::new(),
            biomes: array(256, 1),
            height_map: IntArray::new(vec![0; 256]),
            extra: Tags::from([
                ("KousakaRavines".into(), Value::Byte(features.ravines)),
                ("KousakaSprings".into(), Value::Byte(features.springs)),
                ("KousakaMines".into(), Value::Byte(features.mines)),
                ("KousakaResidents".into(), Value::Byte(features.residents)),
                ("KousakaWinter".into(), Value::Byte(features.winter)),
                ("KousakaCanopies".into(), Value::Byte(features.canopies)),
                (
                    "KousakaStrongholds".into(),
                    Value::Byte(features.strongholds),
                ),
                ("LastUpdate".into(), Value::Long(0)),
                ("TerrainPopulated".into(), Value::Byte(1)),
                ("Entities".into(), Value::List(vec![])),
                ("TileEntities".into(), Value::List(vec![])),
            ]),
        };
        let villages = self.villages(key);
        let island = self.mushroom_island(key, features);
        for z in oz..oz + 16 {
            for x in ox..ox + 16 {
                let (mut h, biome) = if let Some(land) = island.and_then(|site| site.surface(x, z))
                {
                    land
                } else {
                    self.land_surface(key, features, x, z, &villages)
                };
                let mushroom = matches!(biome, 14 | 15);
                let mut road = false;
                for village in &villages {
                    h = village.grade(x, z, h);
                    if let Some((height, paved)) = village.approach(self, key, features, x, z, h) {
                        h = height;
                        road |= paved;
                    }
                }
                let village_floor = road || villages.iter().any(|v| v.distance(x, z) <= 21);
                let biome = if matches!(biome, 2..=4)
                    && features.ridges_at(key, x, z)
                    && !villages.iter().any(|v| v.distance(x, z) <= 32)
                {
                    self.ridge_biome(x, z, h, biome)
                } else {
                    biome
                };
                let idx = ((z - oz) * 16 + x - ox) as usize;
                c.biomes[idx] = if self.wetland(x, z, h, biome)
                    && !villages.iter().any(|v| v.distance(x, z) <= 32)
                {
                    6
                } else {
                    biome
                };
                let top = h.max(SEA);
                c.height_map[idx] = top + 1;
                while c.sections.len() <= top as usize / 16 {
                    c.sections.push(Section::empty(c.sections.len() as i8));
                }
                let grain = self.hash(x, z, 7);
                let channel = matches!(biome, 7 | 10 | 11);
                let marsh = c.biomes[idx] == 6 && features.marsh_at(key, x, z);
                let sand = if marsh {
                    let patch = self.noise(x, z, 11, 0x53414e44);
                    if h < SEA {
                        patch > -0.12
                    } else {
                        h <= SEA + 1 && patch > 0.65
                    }
                } else if mushroom || channel {
                    h < SEA && self.noise(x, z, 11, 0x53414e44) > 0.
                } else {
                    matches!(biome, 2 | 16 | 17) || h <= SEA + 1
                };
                let (soil, sandstone) = if marsh {
                    (4, 0)
                } else if matches!(biome, 16 | 17) {
                    self.dune_layers(x, z, grain)
                } else {
                    (4, 2)
                };
                // Three winding, vertically undulating galleries. The upper gallery
                // can break through hillsides; retain a bed beneath surface water.
                let mut tunnels = [(0, 0); 3];
                for (n, (axis, depth, scale, radius)) in
                    [(17, 17, 41, 3.7), (23, 36, 53, 4.4), (29, 60, 62, 4.0)]
                        .into_iter()
                        .enumerate()
                {
                    let lateral =
                        self.noise(x, z, scale, axis) * 24. + self.noise(x, z, 19, axis + 1) * 4.;
                    let span = radius * radius - lateral * lateral;
                    if span > 0. {
                        let center = depth as f64 + self.noise(x, z, 42, axis + 2) * 11.;
                        tunnels[n] = (
                            (center - span.sqrt()).ceil() as i32,
                            (center + span.sqrt()).floor() as i32,
                        );
                    }
                }
                let cut = ravine.as_ref().and_then(|r| r.span(x, z));
                for y in 0..=top {
                    let id = if y > h {
                        9
                    } else if y == 0 || (y < 4 && (grain >> (y * 3)) & 3 >= y as u64) {
                        7
                    } else if ((!mushroom && !village_floor && h > SEA + 1) || y < h - 4)
                        && y > 4
                        && (tunnels.iter().any(|&(lo, hi)| (lo..=hi).contains(&y))
                            || cut.is_some_and(|(lo, hi)| (lo..=hi).contains(&y)))
                    {
                        if y < 10 { 11 } else { 0 }
                    } else if y == h {
                        if road {
                            13
                        } else if sand {
                            12
                        } else if (marsh || channel) && h < SEA {
                            3
                        } else if mushroom {
                            if h >= SEA { 110 } else { 3 }
                        } else {
                            2
                        }
                    } else if y > h - soil {
                        if sand && (!marsh || y == h - 1) {
                            12
                        } else {
                            3
                        }
                    } else if sand && y > h - soil - sandstone {
                        24
                    } else {
                        1
                    };
                    c.sections[y as usize / 16].blocks[(y as usize % 16) * 256 + idx] = id;
                }
            }
        }
        for section in &mut c.sections {
            section.recount_ticks();
        }
        self.veins(&mut c);
        self.clay(&mut c, features);
        self.vegetation(&mut c, &villages, features);
        self.jungle(&mut c, &villages, features);
        self.marsh(&mut c, &villages, features);
        if let Some(site) = island {
            site.decorate(&mut c);
        }
        self.stalks(&mut c, &villages);
        self.dead_bushes(&mut c, &villages);
        self.lily_pads(&mut c);
        self.hanging_vines(&mut c);
        self.pumpkin_patches(&mut c, &villages);
        self.cave_mushrooms(&mut c);
        self.mines(&mut c, features)?;
        self.dungeon(&mut c)?;
        for &village in &villages {
            village.build(&mut c, self, raised, features)?;
            village.smithy(&mut c, self, features)?;
            village.specialists(&mut c, self, features)?;
        }
        if features.strongholds >= 1
            && let Some(site) = self
                .strongholds()
                .into_iter()
                .find(|s| s.cell() == (key.0.div_euclid(8), key.1.div_euclid(8)))
        {
            site.build(&mut c, self, features.strongholds)?;
        }
        self.springs(&mut c, &villages, features);
        self.pond(&mut c, &villages, features);
        if features.winter != 0 {
            winter::cover(&mut c);
        }
        Ok(c)
    }

    fn veins(self, c: &mut Column) {
        // Each walk starts in its owner chunk and stays within a one-chunk halo.
        for cz in c.z - 1..=c.z + 1 {
            for cx in c.x - 1..=c.x + 1 {
                let mut r = Draw(self.hash(cx, cz, 44));
                // (block, starts per chunk, vertical range, steps, radius)
                for (id, starts, ceiling, steps, wide) in [
                    (3, 8, 110, 9, 2),
                    (13, 6, 90, 8, 2),
                    (16, 20, 128, 15, 0),
                    (15, 20, 64, 6, 0),
                    (14, 2, 32, 5, 0),
                    (73, 8, 16, 5, 0),
                    (56, 1, 16, 5, 0),
                    (21, 1, 32, 5, 0),
                ] {
                    for _ in 0..starts {
                        let mut x = cx * 16 + r.next(16);
                        let mut z = cz * 16 + r.next(16);
                        let mut y = if id == 21 {
                            r.next(16) + r.next(16)
                        } else {
                            r.next(ceiling)
                        };
                        for _ in 0..steps {
                            if x + wide >= c.x * 16
                                && x - wide < c.x * 16 + 16
                                && z + wide >= c.z * 16
                                && z - wide < c.z * 16 + 16
                            {
                                for dz in -wide..=wide {
                                    for dx in -wide..=wide {
                                        for dy in -wide..=wide {
                                            if dx * dx + dy * dy + dz * dz > wide * wide {
                                                continue;
                                            }
                                            let (px, py, pz) = (x + dx, y + dy, z + dz);
                                            if py < 1 || py >= ceiling || !inside(c, px, pz) {
                                                continue;
                                            }
                                            if let Some(section) =
                                                c.sections.get_mut(py as usize / 16)
                                            {
                                                let i = (py as usize % 16) * 256
                                                    + (pz.rem_euclid(16) * 16 + px.rem_euclid(16))
                                                        as usize;
                                                if section.blocks[i] == 1 {
                                                    section.blocks[i] = id;
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            x += r.next(3) - 1;
                            z += r.next(3) - 1;
                            y += r.next(3) - 1;
                        }
                    }
                }
            }
        }
    }

    fn cave_mushrooms(self, c: &mut Column) {
        // Replay each patch's draws in all intersecting chunks. Only consider
        // sheltered floors above the lava layer, before structures carve rooms.
        for gz in c.z * 2 - 1..=c.z * 2 + 2 {
            for gx in c.x * 2 - 1..=c.x * 2 + 2 {
                let mut rng = Draw(self.hash(gx, gz, 0x46554e47));
                if rng.next(22) != 0 {
                    continue;
                }
                let kind = 39 + rng.next(2) as u8;
                let (cx, cz) = (gx * 8 + rng.next(8), gz * 8 + rng.next(8));
                let center = 14 + rng.next(36);
                for _ in 0..12 {
                    let x = cx + rng.next(7) - 3;
                    let z = cz + rng.next(7) - 3;
                    if !inside(c, x, z) {
                        continue;
                    }
                    let block = |y: i32| c.read(BlockPos { x, y: y as u8, z }).0;
                    for y in (center - 5).max(13)..=center + 5 {
                        if block(y) == 0
                            && matches!(block(y - 1), 1 | 3)
                            && block(y + 1) == 0
                            && (2..=12).any(|dy| block(y + dy) == 1)
                        {
                            put(c, x, y, z, kind, 0);
                            break;
                        }
                    }
                }
            }
        }
    }

    fn wetland(self, x: i32, z: i32, h: i32, biome: i8) -> bool {
        biome == 1 && (SEA - 3..=SEA + 4).contains(&h) && self.noise(x, z, 112, 0x5357414d50) > 0.39
    }

    fn pumpkin_patches(self, c: &mut Column, villages: &[structures::Village]) {
        // Re-evaluate the same sparse cluster on either side of a column seam.
        const SPACING: i32 = 96;
        let (ox, oz) = (c.x * 16, c.z * 16);
        for gz in (oz - 4).div_euclid(SPACING)..=(oz + 19).div_euclid(SPACING) {
            for gx in (ox - 4).div_euclid(SPACING)..=(ox + 19).div_euclid(SPACING) {
                let mut rng = Draw(self.hash(gx, gz, 0x47555244));
                let x = gx * SPACING + rng.next(SPACING);
                let z = gz * SPACING + rng.next(SPACING);
                for _ in 0..3 + rng.next(4) {
                    let (x, z, facing) =
                        (x + rng.next(9) - 4, z + rng.next(9) - 4, rng.next(4) as u8);
                    if !inside(c, x, z) || villages.iter().any(|v| v.distance(x, z) <= 32) {
                        continue;
                    }
                    let i = ((z - oz) * 16 + x - ox) as usize;
                    if c.biomes[i] != 1 {
                        continue;
                    }
                    let ground = BlockPos {
                        x,
                        y: (c.height_map[i] - 1) as u8,
                        z,
                    };
                    if c.read(ground).0 == 2
                        && let Some(pos) = ground.adjacent(1)
                        && c.read(pos).0 == 0
                    {
                        c.set(pos, 86, facing);
                    }
                }
            }
        }
    }

    fn hanging_vines(self, c: &mut Column) {
        // Decorate exposed leaves after every local canopy has been built.
        // Never attach to a guessed leaf in an already explored neighbor.
        for i in 0..256 {
            let jungle = matches!(c.biomes[i], 21 | 22);
            if c.biomes[i] != 6 && !jungle {
                continue;
            }
            let x = c.x * 16 + i as i32 % 16;
            let z = c.z * 16 + i as i32 / 16;
            let mut rng = Draw(self.hash(x, z, 0x56494e45));
            let top = c.sections.last().map_or(0, |s| s.y as u8 * 16 + 15);
            for y in (SEA as u8 + 1..=top).rev() {
                let p = BlockPos { x, y, z };
                let (block, meta) = c.read(p);
                if !(block == 18 || jungle && block == 17) || jungle && meta & 3 != 3 {
                    continue;
                }
                for (face, mask) in super::interaction::VINE_WALLS {
                    let Some(mut cell) = p.adjacent(face) else {
                        continue;
                    };
                    if !inside(c, cell.x, cell.z) || rng.next(if jungle { 3 } else { 5 }) != 0 {
                        continue;
                    }
                    let len = 1 + rng.next(5);
                    for _ in 0..len {
                        if cell.y == 0 || c.read(cell).0 != 0 {
                            break;
                        }
                        c.set(cell, 106, mask);
                        cell.y -= 1;
                    }
                }
            }
        }
    }

    fn lily_pads(self, c: &mut Column) {
        for i in 0..256 {
            let x = c.x * 16 + i as i32 % 16;
            let z = c.z * 16 + i as i32 / 16;
            let odds = match c.biomes[i] {
                6 => 28,
                7 if self.noise(x, z, 112, 0x5357414d50) > 0.39 => 140,
                _ => continue,
            };
            let p = BlockPos { x, y: SEA as u8, z };
            if Draw(self.hash(x, z, 0x4c494c59)).next(odds) == 0
                && c.read(p) == (9, 0)
                && c.read(p.adjacent(1).unwrap()).0 == 0
            {
                put(c, x, SEA + 1, z, 111, 0);
            }
        }
    }

    fn clay(self, c: &mut Column, features: Features) {
        // Draw the same submerged patch on both sides of a column boundary.
        for gz in c.z - 1..=c.z + 1 {
            for gx in c.x - 1..=c.x + 1 {
                let mut rng = Draw(self.hash(gx, gz, 0x434c4159));
                let (cx, cz) = (gx * 16 + rng.next(16), gz * 16 + rng.next(16));
                let level = self.surface(cx, cz).0;
                if level >= SEA {
                    continue;
                }
                let radius = 2 + rng.next(2);
                for z in cz - radius..=cz + radius {
                    for x in cx - radius..=cx + radius {
                        if !inside(c, x, z) || (x - cx).pow(2) + (z - cz).pow(2) > radius * radius {
                            continue;
                        }
                        let bed = self.surface(x, z).0;
                        if bed >= SEA
                            || (bed - level).abs() > 1
                            || c.read(BlockPos {
                                x,
                                y: (bed + 1) as u8,
                                z,
                            })
                            .0 != 9
                        {
                            continue;
                        }
                        let i = (x.rem_euclid(16) + z.rem_euclid(16) * 16) as usize;
                        let marsh = c.biomes[i] == 6 && features.marsh_at((c.x, c.z), x, z);
                        if marsh && (x - cx).pow(2) + (z - cz).pow(2) > 4 {
                            continue;
                        }
                        for y in level.min(bed)..=bed {
                            let id = c.read(BlockPos { x, y: y as u8, z }).0;
                            if id == 12 || marsh && id == 3 {
                                put(c, x, y, z, 82, 0);
                            }
                        }
                    }
                }
            }
        }
    }

    fn stalks(self, c: &mut Column, villages: &[structures::Village]) {
        // Independent draws keep decoration stable across exploration order.
        // Sample the actual sand and water after caves and trees are present.
        for i in 0..256 {
            let y = c.height_map[i] - 1;
            let x = c.x * 16 + i as i32 % 16;
            let z = c.z * 16 + i as i32 / 16;
            let desert =
                matches!(c.biomes[i], 2 | 17) || (c.biomes[i] == 16 && self.surface(x, z).1 == 2);
            if y < SEA || (y != SEA && !desert) || matches!(c.biomes[i], 5 | 10..=13 | 19) {
                continue;
            }
            let mut rng = Draw(self.hash(x, z, 0x5354414c4b));
            let cane = y == SEA && rng.next(if desert { 20 } else { 65 }) == 0;
            let cactus = desert && rng.next(320) == 0;
            if !(cane || cactus) || villages.iter().any(|v| v.distance(x, z) <= 32) {
                continue;
            }
            let base = BlockPos { x, y: y as u8, z };
            if c.read(base).0 != 12 {
                continue;
            }
            // Only use a water neighbor actually present in this column. A
            // previously explored adjoining shore may have been drained.
            let sides = || (2..6).filter_map(|face| base.adjacent(face));
            let (id, height) = if cane && sides().any(|p| inside(c, p.x, p.z) && c.read(p).0 == 9) {
                (83, 2 + rng.next(3))
            } else if cactus
                && sides()
                    .all(|p| inside(c, p.x, p.z) && p.adjacent(1).is_some_and(|q| c.read(q).0 == 0))
            {
                let range = 1 + rng.next(3);
                (81, 1 + rng.next(range))
            } else {
                continue;
            };
            if (1..=height).all(|dy| {
                c.read(BlockPos {
                    x,
                    y: (y + dy) as u8,
                    z,
                })
                .0 == 0
            }) {
                for dy in 1..=height {
                    put(c, x, y + dy, z, id, 0);
                }
            }
        }
    }

    fn dead_bushes(self, c: &mut Column, villages: &[structures::Village]) {
        // Small groups on exposed desert sand. Evaluate the same candidate
        // offsets from either side of a column seam, after cactus and cane.
        let (ox, oz) = (c.x * 16, c.z * 16);
        for gz in (oz - 3).div_euclid(24)..=(oz + 18).div_euclid(24) {
            for gx in (ox - 3).div_euclid(24)..=(ox + 18).div_euclid(24) {
                let mut r = Draw(self.hash(gx, gz, 0x42555348));
                let center = (gx * 24 + r.next(24), gz * 24 + r.next(24));
                for _ in 0..=r.next(3) {
                    let (x, z) = (center.0 + r.next(7) - 3, center.1 + r.next(7) - 3);
                    if !inside(c, x, z) || villages.iter().any(|v| v.distance(x, z) <= 32) {
                        continue;
                    }
                    let i = ((z - oz) * 16 + x - ox) as usize;
                    if !matches!(c.biomes[i], 2 | 17) {
                        continue;
                    }
                    let sand = BlockPos {
                        x,
                        y: (c.height_map[i] - 1) as u8,
                        z,
                    };
                    if c.read(sand).0 == 12
                        && let Some(pos) = sand.adjacent(1)
                        && c.read(pos).0 == 0
                    {
                        c.set(pos, 32, 0);
                    }
                }
            }
        }
    }

    fn gallery_mouth(self, x: i32, z: i32, h: i32) -> bool {
        let lateral = self.noise(x, z, 62, 29) * 24. + self.noise(x, z, 19, 30) * 4.;
        let dh = h as f64 - (60. + self.noise(x, z, 42, 31) * 11.);
        lateral * lateral + dh * dh <= 16.
    }

    fn vegetation(self, c: &mut Column, villages: &[structures::Village], features: Features) {
        let (ox, oz) = (c.x * 16, c.z * 16);
        let reach = if features.canopies == 0 {
            2
        } else {
            CROWN_REACH
        };
        for gz in (oz - reach).div_euclid(5)..=(oz + 15 + reach).div_euclid(5) {
            for gx in (ox - reach).div_euclid(5)..=(ox + 15 + reach).div_euclid(5) {
                let mut r = Draw(self.hash(gx, gz, 52));
                let (x, z) = (gx * 5 + r.next(5), gz * 5 + r.next(5));
                let (h, b) = self.land_surface((c.x, c.z), features, x, z, villages);
                if h <= SEA + 1
                    || matches!(b, 2 | 16 | 21 | 22)
                    || villages.iter().any(|v| v.distance(x, z) <= 32)
                {
                    continue;
                }
                // Evaluate the same gallery mouth at a tree origin even when it lies across a seam.
                if self.gallery_mouth(x, z, h) {
                    continue;
                }
                let tree = r.next(match b {
                    1 if self.wetland(x, z, h, b) => 8,
                    4 => 3,
                    5 | 19 => 2,
                    12 | 13 => 180,
                    _ => 27,
                }) == 0;
                let new_crown = matches!(b, 3..=5 | 19) && features.canopy_at((c.x, c.z), x, z);
                // Forest surveys found about six trunks per chunk. Keep all
                // established sites and use two fifths of the remaining grid.
                let extra = new_crown && b == 4 && self.hash(gx, gz, 0x43414e4f5059) % 5 < 2;
                if tree || extra {
                    let height = 4 + r.next(3);
                    let wood = match b {
                        5 | 19 => 1,
                        4 if r.next(5) == 0 => 2,
                        _ => 0,
                    };
                    if new_crown {
                        let root = BlockPos {
                            x,
                            y: (h + 1) as u8,
                            z,
                        };
                        forest_tree(c, root, wood, height, &mut r);
                        continue;
                    }
                    for dy in height - 2..=height + 1 {
                        let w = if dy >= height { 1i32 } else { 2 };
                        for dz in -w..=w {
                            for dx in -w..=w {
                                if dx.abs() == w
                                    && dz.abs() == w
                                    && (dy == height + 1 || r.next(3) == 0)
                                {
                                    continue;
                                }
                                let p = BlockPos {
                                    x: x + dx,
                                    y: (h + dy) as u8,
                                    z: z + dz,
                                };
                                if inside(c, p.x, p.z) && c.read(p).0 == 0 {
                                    c.set(p, 18, wood);
                                }
                            }
                        }
                    }
                    for dy in 1..=height {
                        put(c, x, h + dy, z, 17, wood);
                    }
                } else if inside(c, x, z) && c.read(BlockPos { x, y: h as u8, z }).0 == 2 {
                    let (id, m) = match r.next(20) {
                        0 => (37, 0),
                        1 => (38, 0),
                        _ => (31, 1),
                    };
                    put(c, x, h + 1, z, id, m);
                }
            }
        }
    }
}
// Build the whole shape from its origin before clipping to the current
// column, so loading adjacent columns in either order gives the same branches.
fn forest_tree(c: &mut Column, root: BlockPos, wood: u8, height: i32, rng: &mut Draw) {
    let mut tree = std::collections::BTreeMap::new();
    let logs = if wood == 1 {
        super::trees::wild_spruce(&mut tree, root, rng)
    } else if wood == 0 && rng.next(10) == 0 {
        let top = 5 + rng.next(11);
        super::trees::oak_canopy(&mut tree, root, top, rng)
    } else {
        let top = height + i32::from(wood == 2);
        super::trees::broadleaf_canopy(&mut tree, root, top, wood, rng);
        top
    };
    for dy in 0..logs {
        tree.insert(
            BlockPos {
                y: root.y + dy as u8,
                ..root
            },
            (17, wood),
        );
    }
    if wood == 1 {
        super::trees::mark_wood_neighbors(&mut tree);
    }
    apply_tree(c, tree);
}
fn apply_tree(c: &mut Column, tree: std::collections::BTreeMap<BlockPos, (u8, u8)>) {
    for (p, (id, meta)) in tree {
        if inside(c, p.x, p.z) {
            let old = c.read(p).0;
            if old == 0 || (id == 17 && matches!(old, 18 | 31 | 37 | 38)) {
                c.set(p, id, meta);
            }
        }
    }
}

fn inside(c: &Column, x: i32, z: i32) -> bool {
    (x.div_euclid(16), z.div_euclid(16)) == (c.x, c.z)
}
fn put(c: &mut Column, x: i32, y: i32, z: i32, id: u8, m: u8) {
    if inside(c, x, z) && (0..256).contains(&y) {
        c.set(BlockPos { x, y: y as u8, z }, id, m);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    #[test]
    fn seeded_strata_and_features() {
        let terrain = Terrain { seed: 12613 };
        let mut counts = BTreeMap::<u16, (usize, u8, u8)>::new();
        for cz in -2..=2 {
            for cx in -2..=2 {
                let c = terrain.column((cx, cz)).unwrap();
                for section in &c.sections {
                    for (i, &id) in section.blocks.iter().enumerate() {
                        let y = section.y as u8 * 16 + (i / 256) as u8;
                        if y == 0 {
                            assert_eq!(id, 7);
                        }
                        let row = counts.entry(id as u16).or_insert((0, 255, 0));
                        row.0 += 1;
                        row.1 = row.1.min(y);
                        row.2 = row.2.max(y);
                    }
                }
            }
        }
        for (id, cap) in [(16, 127), (15, 63), (14, 31), (21, 31), (73, 15), (56, 15)] {
            let (n, min, max) = counts[&id];
            assert!(
                n > 0 && min > 0 && max <= cap,
                "ore {id} count {n}, Y {min}..{max}"
            );
        }
        let spawn = terrain.spawn().unwrap();
        eprintln!("spawn {spawn:?}, ore counts {counts:?}");
        let sampled = |seed| {
            Terrain { seed }.column((-1, -2)).unwrap().sections[1]
                .blocks
                .clone()
        };
        assert_ne!(sampled(-1), sampled(12613));
        assert_eq!(sampled(12613), sampled(12613));
    }
    #[test]
    fn region_seams_survive_reversed_exploration_and_old_generators_reopen() -> anyhow::Result<()> {
        use crate::{config::Generator, world::World};
        use fastnbt::Value;
        let a = tempfile::tempdir()?;
        let b = tempfile::tempdir()?;
        let keys = [(31, -33), (32, -33), (31, -32), (32, -32)];
        let sample = |path: &std::path::Path, reversed: bool| -> anyhow::Result<Vec<_>> {
            let mut world = World::open_generated(path, None, Generator::Overworld, Some(-783))?;
            let mut visits = keys;
            if reversed {
                visits.reverse();
            }
            let mut view = Default::default();
            for key in visits {
                view = world.view(1, key, 1, &view)?.unwrap().0;
            }
            drop(world);
            let mut world = World::open_generated(path, None, Generator::Flat, Some(19))?;
            keys.iter()
                .map(|&key| {
                    assert!(world.load(key)?);
                    let col = &world.columns[&key].level;
                    Ok((col.packet()?, col.height_map.clone()))
                })
                .collect()
        };
        assert_eq!(sample(a.path(), false)?, sample(b.path(), true)?);
        let flat = tempfile::tempdir()?;
        drop(World::open(flat.path())?);
        let mut flat = World::open_generated(flat.path(), None, Generator::Overworld, Some(-783))?;
        assert_eq!(flat.level_type(), "flat");
        assert!(flat.load((40, -41))?);
        assert_eq!(
            flat.block(BlockPos {
                x: 640,
                y: 3,
                z: -656
            })
            .0,
            2
        );

        // A historical default save has no Kousaka revision tag.
        let mut imported = World::open(a.path())?;
        if let Value::Compound(root) = &mut imported.level
            && let Some(Value::Compound(data)) = root.get_mut("Data")
        {
            data.remove("KousakaTerrainVersion");
        }
        imported.save_level()?;
        drop(imported);
        let mut imported = World::open_generated(a.path(), None, Generator::Overworld, Some(-783))?;
        assert!(imported.load(keys[0])?);
        assert!(!imported.load((102, -190))?);
        Ok(())
    }
}

#[cfg(test)]
mod canopy_tests {
    use super::*;
    use crate::{
        config::{Generator, Mode},
        world::{Chunk, World},
    };
    use anyhow::Result;

    #[test]
    fn forest_density_and_birch_heights() -> Result<()> {
        let terrain = Terrain { seed: 12613 };
        let (mut cells, mut oak, mut birch) = (0, 0, 0);
        for cx in 36..44 {
            for cz in 58..66 {
                let c = terrain.column((cx, cz))?;
                for i in 0..256 {
                    if c.biomes[i] != 4 {
                        continue;
                    }
                    let x = cx * 16 + i as i32 % 16;
                    let z = cz * 16 + i as i32 / 16;
                    let read = |y| c.read(BlockPos { x, y, z });
                    let Some(y) = (64..150).rev().find(|y| matches!(read(*y).0, 2 | 3)) else {
                        continue;
                    };
                    cells += 1;
                    match read(y + 1) {
                        (17, 2) => {
                            let height = (y + 1..180).take_while(|i| read(*i) == (17, 2)).count();
                            assert!((5..=7).contains(&height), "{x} {y} {z}: {height}");
                            birch += 1;
                        }
                        (17, 0) => oak += 1,
                        _ => {}
                    }
                }
            }
        }
        eprintln!("Forest floor {cells}, rooted oak {oak}, birch {birch}");
        let density = (oak + birch) as f64 * 256. / cells as f64;
        assert!(cells > 2048 && birch > 5 && (4.0..8.0).contains(&density));
        Ok(())
    }

    #[test]
    fn upgraded_canopy_stops_at_legacy_cells_without_rewriting_edits() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let terrain = Terrain { seed: 12613 };
        let old = (39, 62);
        let fresh = (40, 62);
        let legacy = Features {
            canopies: 0,
            ..Features::CURRENT
        };
        let before;
        {
            let w = World::open_generated(
                dir.path(),
                Some(Mode::Survival),
                Generator::Overworld,
                Some(terrain.seed),
            )?;
            let mut level = terrain.generate(old, true, legacy)?;
            level.extra.remove("KousakaCanopies");
            level.set(
                BlockPos {
                    x: 639,
                    y: 89,
                    z: 998,
                },
                5,
                2,
            );
            w.save_batch([&Chunk {
                level,
                extra: Default::default(),
            }])?;
            before = w.saved_column(old)?.unwrap();
        }
        let expected = terrain.generate(fresh, true, legacy)?;
        for _ in 0..2 {
            let mut w = World::open(dir.path())?;
            assert_eq!(w.terrain_features((38, 62))?.canopies, 0);
            let f = w.terrain_features(fresh)?;
            assert_eq!(f.canopies, Features::CURRENT.canopies);
            assert!(!f.canopy_at(fresh, 639, 998));
            assert!(!f.canopy_at(fresh, 646, 998));
            assert!(f.canopy_at(fresh, 647, 998));
            w.load(fresh)?;
            let c = &w.columns[&fresh];
            assert_eq!(
                c.level.extra["KousakaCanopies"],
                Value::Byte(Features::CURRENT.canopies)
            );
            for z in 994..1004 {
                for y in 77..=93 {
                    let p = BlockPos { x: 640, y, z };
                    assert_eq!(c.level.read(p), expected.read(p), "{p:?}");
                }
            }
            w.save_batch([c])?;
            assert_eq!(w.saved_column(old)?.as_ref(), Some(&before));
        }
        Ok(())
    }
}
