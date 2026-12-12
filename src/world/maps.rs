//! Native map series and protocol 29 column updates.
use super::{BlockPos, Dimension, Tags, World, storage};
use crate::{inventory::PlayerState, play::Pose};
use anyhow::{Context, Result, ensure};
use fastnbt::{ByteArray, Value};
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use std::{
    collections::HashMap,
    fs,
    io::{Read, Write},
    path::Path,
    sync::Mutex,
};
use tempfile::NamedTempFile;

// All three dimensions share the same native data directory.
static ALLOCATE: Mutex<()> = Mutex::new(());
const AREA: usize = 128 * 128;

pub(super) struct Chart {
    root: Tags,
    center: [i32; 2],
    dimension: i32,
    scale: u8,
    colors: Vec<i8>,
    dirty: bool,
}
fn store(dir: &Path, name: &str, root: &Tags, gzip: bool) -> Result<()> {
    let mut tmp = NamedTempFile::new_in(dir)?;
    let data = fastnbt::to_bytes(root)?;
    if gzip {
        let mut enc = GzEncoder::new(tmp.as_file_mut(), Compression::fast());
        enc.write_all(&data)?;
        enc.finish()?;
    } else {
        tmp.write_all(&data)?;
    }
    tmp.as_file().sync_all()?;
    tmp.persist(dir.join(name))?;
    storage::sync_dir(dir)
}
impl Chart {
    fn new(pose: Pose, dim: Dimension) -> Self {
        let center = [pose.pos[0].floor() as i32, pose.pos[2].floor() as i32];
        let data = Tags::from([
            ("xCenter".into(), Value::Int(center[0])),
            ("zCenter".into(), Value::Int(center[1])),
            ("dimension".into(), Value::Byte(dim as i8)),
            ("scale".into(), Value::Byte(3)),
            ("width".into(), Value::Short(128)),
            ("height".into(), Value::Short(128)),
        ]);
        Self {
            root: Tags::from([("data".into(), Value::Compound(data))]),
            center,
            dimension: dim as i32,
            scale: 3,
            colors: vec![0; AREA],
            dirty: true,
        }
    }
    fn save(&mut self, dir: &Path, id: i16) -> Result<()> {
        if !self.dirty {
            return Ok(());
        }
        let Some(Value::Compound(data)) = self.root.get_mut("data") else {
            unreachable!()
        };
        data.insert(
            "colors".into(),
            Value::ByteArray(ByteArray::new(self.colors.clone())),
        );
        store(dir, &format!("map_{id}.dat"), &self.root, true)?;
        self.dirty = false;
        Ok(())
    }
    fn read(dir: &Path, id: i16) -> Result<Option<Self>> {
        let path = dir.join(format!("map_{id}.dat"));
        if !path.try_exists()? {
            return Ok(None);
        }
        let mut raw = vec![];
        GzDecoder::new(fs::File::open(path)?)
            .take(1048576)
            .read_to_end(&mut raw)?;
        let root: Tags = fastnbt::from_bytes(&raw)?;
        let Some(Value::Compound(t)) = root.get("data") else {
            return Ok(None);
        };
        let num = |k: &str| t.get(k).and_then(Value::as_i64);
        let Some(Value::ByteArray(bytes)) = t.get("colors") else {
            return Ok(None);
        };
        if bytes.len() != AREA || num("width") != Some(128) || num("height") != Some(128) {
            return Ok(None);
        }
        let Some(scale @ 0..=4) = num("scale") else {
            return Ok(None);
        };
        let center = [
            num("xCenter").context("map x")? as i32,
            num("zCenter").context("map z")? as i32,
        ];
        ensure!(
            center.iter().all(|x| x.unsigned_abs() <= 30000000),
            "map outside world"
        );
        Ok(Some(Self {
            colors: bytes.to_vec(),
            dimension: num("dimension").context("map dimension")? as i32,
            scale: scale as u8,
            center,
            root,
            dirty: false,
        }))
    }
}
impl World {
    pub(super) fn save_maps(&mut self) -> Result<()> {
        for (&id, c) in &mut self.charts {
            c.save(&self.map_dir, id)?;
        }
        Ok(())
    }
    pub(crate) fn number_maps(
        &mut self,
        old: &PlayerState,
        new: &mut PlayerState,
        pose: Pose,
    ) -> Result<()> {
        for (before, after) in old
            .slots
            .iter()
            .chain([&old.cursor])
            .zip(new.slots.iter_mut().chain([&mut new.cursor]))
        {
            if before.is_some() {
                continue;
            }
            let Some(map) = after.as_mut().filter(|s| s.id == 358) else {
                continue;
            };
            let _guard = ALLOCATE.lock().unwrap();
            let dir = &self.map_dir;
            fs::create_dir_all(dir)?;
            let counter = dir.join("idcounts.dat");
            let mut counts: Tags = if counter.try_exists()? {
                fastnbt::from_bytes(&fs::read(counter)?)?
            } else {
                Tags::new()
            };
            let mut id = i16::try_from(counts.get("map").and_then(Value::as_i64).unwrap_or(-1))?;
            loop {
                id = id.checked_add(1).context("map series exhausted")?;
                if !dir.join(format!("map_{id}.dat")).try_exists()? {
                    break;
                }
            }
            let mut chart = Chart::new(pose, self.dimension);
            chart.save(dir, id)?;
            counts.insert("map".into(), Value::Short(id));
            store(dir, "idcounts.dat", &counts, false)?;
            map.damage = id;
        }
        Ok(())
    }
}

// Measured in eight-by-eight material pads on the original server.
fn color(id: u16) -> usize {
    match id {
        0 | 20 | 89 | 102 => 0,
        2 | 110 => 1,
        12 | 13 | 88 => 2,
        35 => 3,
        10 | 11 | 51 => 4,
        79 => 5,
        41 | 42 | 57 => 6,
        18 | 86 | 91 | 103 => 7,
        78 | 80 => 8,
        82 => 9,
        3 | 60 => 10,
        8 | 9 => 12,
        5 | 17 | 47 | 53 | 54 | 58 | 85 => 13,
        _ => 11,
    }
}
// Measured with pairs of scale-three map pixels on the original server.
// The thresholds alternate along both axes and reverse on descent.
fn shade(base: usize, depth: i32, rise: f64, even: bool) -> usize {
    if base == 12 {
        return match (even, depth) {
            (true, ..=3) | (false, ..=1) => 2,
            (true, 9..) | (false, 6..) => 0,
            _ => 1,
        };
    }
    let (down, up) = if even { (-1.2, 2.4) } else { (-2.4, 1.2) };
    if rise > up {
        2
    } else if rise < down {
        0
    } else {
        1
    }
}

fn sample(w: &World, x: i32, z: i32, size: i32) -> Option<(usize, f64, i32)> {
    // The vote is per block ID, even for IDs sharing a palette color.
    // Imported extended IDs use the fallback stone color.
    let mut counts = [0; 256];
    let mut winner = 0;
    let mut total = 0;
    let mut water = 0;
    for x in x..x + size {
        for z in z..z + size {
            let mut p = BlockPos { x, y: 0, z };
            let col = &w.columns.get(&p.column())?.level;
            let mut h = col.height_map[p.index() % 256].min(256);
            while h > 0 {
                p.y = (h - 1) as u8;
                let id = u8::try_from(col.read(p).0).unwrap_or(1);
                let base = color(id.into());
                if base != 0 {
                    counts[id as usize] += 1;
                    if counts[id as usize] > counts[winner as usize]
                        || (counts[id as usize] == counts[winner as usize] && id < winner)
                    {
                        winner = id;
                    }
                    total += h;
                    if base == 12 {
                        water += 1;
                        while p.y > 0 {
                            p.y -= 1;
                            if !matches!(col.read(p).0, 8 | 9) {
                                break;
                            }
                            water += 1;
                        }
                    }
                    break;
                }
                h -= 1;
            }
        }
    }
    (winner != 0).then_some((
        color(winner.into()),
        f64::from(total) / f64::from(size * size),
        water / (size * size),
    ))
}

#[derive(Default)]
struct Seen {
    marker: Vec<u8>,
    countdown: u8,
    step: u8,
    scan: u8,
    sent: HashMap<usize, [u8; 128]>,
}
#[derive(Default)]
pub(crate) struct MapView(HashMap<i16, Seen>);
impl MapView {
    pub(crate) fn active(&self) -> bool {
        !self.0.is_empty()
    }
    pub(crate) fn update(
        &mut self,
        w: &mut World,
        player: i32,
        pose: Pose,
        ids: &[(i16, bool)],
    ) -> Result<Vec<u8>> {
        self.0.retain(|id, _| ids.iter().any(|(k, _)| k == id));
        if ids.is_empty() {
            w.map_carriers.remove(&player);
            return Ok(vec![]);
        }
        w.map_carriers
            .insert(player, (pose.pos, ids.iter().map(|(id, _)| *id).collect()));
        let mut out = vec![];
        for &(id, held) in ids {
            let seen = self.0.entry(id).or_default();
            if let std::collections::hash_map::Entry::Vacant(entry) = w.charts.entry(id) {
                let Some(chart) = Chart::read(&w.map_dir, id)? else {
                    continue;
                };
                entry.insert(chart);
            }
            let c = &w.charts[&id];

            let size = 1 << c.scale;
            let [cx, cz] = c.center;
            let dx = (pose.pos[0] - f64::from(cx)) / f64::from(size);
            let dz = (pose.pos[2] - f64::from(cz)) / f64::from(size);
            let local = c.dimension == w.dimension as i32;
            if held && local && w.dimension == Dimension::Overworld && c.scale == 3 {
                // Terrain aligns to the pixel grid toward zero. Carrier
                // icons and the saved center retain the exact block position.
                let [grid_x, grid_z] = c.center.map(|v| v / size * size);
                let mut updates = vec![];
                let px = 64 + dx.floor() as i32;
                let pz = 64 + dz.floor() as i32;
                for x in (px - 15).max(0)..=(px + 15).min(127) {
                    if x % 16 != i32::from(seen.scan) {
                        continue;
                    }
                    let mut prev = None;
                    for z in (pz - 16).max(0)..=(pz + 15).min(127) {
                        let Some((base, h, depth)) =
                            sample(w, grid_x + (x - 64) * size, grid_z + (z - 64) * size, size)
                        else {
                            prev = None;
                            continue;
                        };
                        let rise = h - prev.replace(h).unwrap_or(h);
                        let r = (x - px).pow(2) + (z - pz).pow(2);
                        if r >= 256 || r > 144 && (x + z) % 2 == 0 {
                            continue;
                        }
                        let shade = shade(base, depth, rise, (x + z) % 2 == 0);
                        updates.push(((z * 128 + x) as usize, (base * 4 + shade) as i8));
                    }
                }
                seen.scan = (seen.scan + 1) % 16;
                let chart = w.charts.get_mut(&id).unwrap();
                for (i, value) in updates {
                    chart.dirty |= chart.colors[i] != value;
                    chart.colors[i] = value;
                }
            }
            let c = &w.charts[&id];
            let mut data = vec![];
            if seen.countdown == 0 {
                seen.countdown = 4;
                let mut icons = vec![1];
                if local {
                    // On protocol 29 each recipient sees their own heading on every icon.
                    let heading = ((pose.look[0].rem_euclid(360.) / 22.5).round() as u8) << 4;
                    for (pos, maps) in w.map_carriers.values() {
                        if !maps.contains(&id) || icons.len() >= 253 {
                            continue;
                        }
                        let x = (pos[0] - f64::from(cx)) / f64::from(size);
                        let z = (pos[2] - f64::from(cz)) / f64::from(size);
                        if x.abs() <= 64. && z.abs() <= 64. {
                            icons.extend([
                                heading,
                                (2. * x + 0.5) as i8 as u8,
                                (2. * z + 0.5) as i8 as u8,
                            ]);
                        }
                    }
                }
                if icons != seen.marker {
                    seen.marker = icons.clone();
                    data = icons;
                }
            } else {
                seen.countdown -= 1;
            }
            if data.is_empty() {
                for _ in 0..8 {
                    let x = usize::from(seen.step);
                    seen.step = (seen.step + 11) % 128;
                    let strip = std::array::from_fn(|z| c.colors[z * 128 + x] as u8);
                    // A new holder needs the entire column. Later packets
                    // cover the first through last changed row, inclusively.
                    let (start, end) = if let Some(previous) = seen.sent.get(&x) {
                        let mut changed = (0..128).filter(|&row| previous[row] != strip[row]);
                        let Some(first) = changed.next() else {
                            continue;
                        };
                        (first, changed.next_back().unwrap_or(first))
                    } else {
                        (0, 127)
                    };
                    data.extend([0, x as u8, start as u8]);
                    data.extend(&strip[start..=end]);
                    seen.sent.insert(x, strip);
                    break;
                }
            }
            if !data.is_empty() {
                out.push(0x83);
                out.extend(358i16.to_be_bytes());
                out.extend(id.to_be_bytes());
                out.push(data.len() as u8);
                out.extend(data);
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod shading {
    use super::shade;

    #[test]
    fn stone_pixels_match_the_original_fractional_step_edges() {
        for (extra, bright, dark) in [
            (76, [1, 1], [1, 1]),
            (77, [1, 2], [0, 1]),
            (153, [1, 2], [0, 1]),
            (154, [2, 2], [0, 0]),
        ] {
            let rise = f64::from(extra) / 64.;
            assert_eq!([true, false].map(|even| shade(11, 0, rise, even)), bright);
            assert_eq!([true, false].map(|even| shade(11, 0, -rise, even)), dark);
        }
    }
}
