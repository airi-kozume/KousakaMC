//! A single suspended end-stone island surrounded by void. No later outer islands.
use super::{BlockPos, Column, Coord, IntArray, Tags, Terrain, Value, array};
impl Terrain {
    pub(in crate::world) fn end_column(self, key: Coord) -> Column {
        let mut col = Column {
            x: key.0,
            z: key.1,
            sections: vec![],
            biomes: array(256, 9),
            height_map: IntArray::new(vec![0; 256]),
            extra: Tags::from([
                ("LastUpdate".into(), Value::Long(0)),
                ("TerrainPopulated".into(), Value::Byte(1)),
                ("Entities".into(), Value::List(vec![])),
                ("TileEntities".into(), Value::List(vec![])),
            ]),
        };
        for x in key.0 * 16..key.0 * 16 + 16 {
            for z in key.1 * 16..key.1 * 16 + 16 {
                let radius = f64::from(x).hypot(f64::from(z));
                if radius > 157. {
                    continue;
                }
                let edge =
                    121. + 20. * self.noise(x, z, 41, 0x454e44) + 7. * self.noise(x, z, 11, 61);
                if radius >= edge {
                    continue;
                }
                let thickness = ((edge - radius) / 45.).clamp(0., 1.).sqrt();
                let top = (51.
                    + 8. * thickness
                    + 6. * self.noise(x, z, 27, 77)
                    + 2. * self.noise(x, z, 7, 91))
                .round() as u8;
                let bottom = (f64::from(top) - thickness * (37. + 13. * self.noise(x, z, 24, 25)))
                    .max(1.)
                    .round() as u8;
                for y in bottom..=top {
                    col.set(BlockPos { x, y, z }, 121, 0);
                }
            }
        }
        self.end_spire(key, &mut col);
        if key == (0, 0)
            && let Some(Value::List(list)) = col.extra.get_mut("Entities")
        {
            list.push(crate::world::mob::dragon::newborn());
        }
        for section in &mut col.sections {
            section.sky_light.fill(0);
        }
        col
    }

    fn end_spire(self, key: Coord, col: &mut Column) {
        // Keep the whole footprint in one generated column. Existing saved columns
        // can then border new terrain without acquiring a partial tower.
        let h = self.hash(key.0, key.1, 0x53504952);
        if !h.is_multiple_of(7) {
            return;
        }
        let x = key.0 * 16 + 5 + ((h >> 9) % 6) as i32;
        let z = key.1 * 16 + 5 + ((h >> 17) % 6) as i32;
        let distance = f64::from(x).hypot(f64::from(z));
        if !(17.0..=100.0).contains(&distance) || (x - 100).abs() < 8 && z.abs() < 8 {
            return;
        }
        let radius = 2 + ((h >> 24) % 3) as i32;
        let y = 71 + ((h >> 36) % 34) as u8;
        for dx in -radius..=radius {
            for dz in -radius..=radius {
                if dx * dx + dz * dz > radius * radius + 1 {
                    continue;
                }
                let mut p = BlockPos {
                    x: x + dx,
                    y: y - 2,
                    z: z + dz,
                };
                while p.y > 1 && col.read(p).0 == 0 {
                    col.set(p, 49, 0);
                    p.y -= 1;
                }
            }
        }
        let center = BlockPos { x, y, z };
        col.set(BlockPos { y: y - 1, ..center }, 7, 0);
        col.set(center, 51, 0);
        // Every generated column starts with a native Entities list.
        if let Some(Value::List(list)) = col.extra.get_mut("Entities") {
            list.push(crate::world::crystal::native(center));
        }
    }
}
