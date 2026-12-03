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
        for section in &mut col.sections {
            section.sky_light.fill(0);
        }
        col
    }
}
