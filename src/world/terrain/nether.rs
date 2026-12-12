//! Seeded 128-block caverns under the Nether roof. Coordinates are world-relative
//! so floors, hanging shelves and lava seas meet across column boundaries.
use super::{Column, Coord, IntArray, Section, Tags, Terrain, Value, array};

impl Terrain {
    pub(in crate::world) fn nether_column(self, key: Coord, fortresses: bool) -> Column {
        let mut sections: Vec<_> = (0..8).map(Section::empty).collect();
        for s in &mut sections {
            s.sky_light.fill(0);
        }
        for iz in 0..16 {
            for ix in 0..16 {
                let x = key.0 * 16 + ix;
                let z = key.1 * 16 + iz;
                let salt = 0x4e455400;
                let detail = self.noise(x, z, 9, salt);
                let floor = (32. + 23. * self.noise(x, z, 46, salt + 1) + 5. * detail) as i32;
                let ceiling = (97. + 15. * self.noise(x, z, 35, salt + 2) + 6. * detail) as i32;
                let middle = (61. + 14. * self.noise(x, z, 45, salt + 3)) as i32;
                let shelf = (22. * self.noise(x, z, 28, salt + 4) + 5. * detail) as i32;
                let pillar = ((self.noise(x, z, 21, salt + 5).abs() - 0.63).max(0.) * 140.) as i32;
                let surface = self.noise(x, z, 18, salt + 6);
                let top = if floor <= 40 && surface > 0.24 {
                    88
                } else if surface < -0.48 {
                    13
                } else {
                    87
                };
                let h = self.hash(x, z, salt + 7);
                let glow =
                    self.noise(x, z, 5, salt + 8) > 0.68 && self.noise(x, z, 21, salt + 9) > 0.28;
                for y in 0..128 {
                    let id = if y <= (h % 5) as i32 || 127 - y <= ((h >> 8) % 5) as i32 {
                        7
                    } else if y == floor && pillar == 0 {
                        top
                    } else if y <= floor + pillar
                        || y >= ceiling - pillar
                        || (y - middle).abs() <= shelf
                    {
                        87
                    } else if y <= 31 {
                        11
                    } else if glow && y >= ceiling - pillar - 1 - ((h >> 17) % 3) as i32 {
                        89
                    } else if y == floor + 1 && top == 87 && h.is_multiple_of(167) {
                        51
                    } else if y == floor + 1 && h.is_multiple_of(137) {
                        if h & 256 == 0 { 39 } else { 40 }
                    } else {
                        0
                    };
                    sections[y as usize / 16].blocks[((y % 16) * 256 + iz * 16 + ix) as usize] = id;
                }
            }
        }
        for section in &mut sections {
            section.recount_ticks();
        }
        let mut column = Column {
            x: key.0,
            z: key.1,
            sections,
            biomes: array(256, 8),
            height_map: IntArray::new(vec![128; 256]),
            extra: Tags::from([
                ("LastUpdate".into(), Value::Long(0)),
                ("TerrainPopulated".into(), Value::Byte(1)),
                (
                    "KousakaFortresses".into(),
                    Value::Byte(i8::from(fortresses)),
                ),
                ("Entities".into(), Value::List(vec![])),
                ("TileEntities".into(), Value::List(vec![])),
            ]),
        };
        if fortresses {
            self.build_fortress(key, &mut column);
        }
        column
    }
}
