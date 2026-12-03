//! A multi-region edit becomes visible through one rename of its staged directory.
//! A remaining staged file overlays the corresponding region until installation finishes.
use super::{Chunk, World};
use anyhow::{Context, Result, ensure};
use fastanvil::Region;
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{Seek, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

pub(super) fn sync_dir(dir: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        File::open(dir)?.sync_all()?;
    }
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}
impl World {
    fn pending(&self) -> PathBuf {
        self.dir.join("kousaka-pending")
    }
    pub(super) fn read_region(&self, path: &Path) -> Result<Option<File>> {
        let overlay = self
            .pending()
            .join(path.file_name().context("region filename")?);
        for p in [overlay.as_path(), path] {
            match File::open(p) {
                Ok(file) => return Ok(Some(file)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.into()),
            }
        }
        Ok(None)
    }
    pub(crate) fn finish_pending(&self) -> Result<()> {
        let pending = self.pending();
        if !pending.try_exists()? {
            return Ok(());
        }
        let region_dir = self.dir.join("region");
        for entry in fs::read_dir(&pending)? {
            let entry = entry?;
            let name = entry.file_name();
            let name = name.to_str().context("invalid staged region name")?;
            if let Some(user) = name
                .strip_prefix("player-")
                .and_then(|n| n.strip_suffix(".dat"))
            {
                ensure!(
                    !user.is_empty()
                        && user.len() <= 16
                        && user.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
                        && entry.file_type()?.is_file(),
                    "invalid staged player"
                );
                let dir = self.player_dir();
                fs::create_dir_all(&dir)?;
                fs::rename(entry.path(), dir.join(name))?;
                sync_dir(&dir)?;
                continue;
            }
            let fields: Vec<_> = name.split('.').collect();
            ensure!(
                fields.len() == 4
                    && fields[0] == "r"
                    && fields[1].parse::<i32>().is_ok()
                    && fields[2].parse::<i32>().is_ok()
                    && fields[3] == "mca"
                    && entry.file_type()?.is_file(),
                "invalid staged region"
            );
            fs::rename(entry.path(), region_dir.join(name))?;
        }
        sync_dir(&region_dir)?;
        sync_dir(&pending)?;
        fs::remove_dir(pending)?;
        sync_dir(&self.dir)
    }

    fn write_region(&self, path: &Path, updates: &[&Chunk], out: &mut File) -> Result<()> {
        let mut reg = if let Some(mut original) = self.read_region(path)? {
            std::io::copy(&mut original, out)?;
            Region::from_stream(out)?
        } else {
            Region::create(out)?
        };
        for chunk in updates {
            let col = &chunk.level;
            reg.write_chunk(
                col.x.rem_euclid(32) as usize,
                col.z.rem_euclid(32) as usize,
                &fastnbt::to_bytes(chunk)?,
            )?;
        }
        let file = reg.into_inner()?;
        let len = file.stream_position()?;
        file.set_len(len)?;
        file.sync_all()?;
        Ok(())
    }
    pub(super) fn save_batch<'a>(&self, chunks: impl IntoIterator<Item = &'a Chunk>) -> Result<()> {
        self.save_transaction(chunks, None)
    }
    pub(super) fn save_transaction<'a>(
        &self,
        chunks: impl IntoIterator<Item = &'a Chunk>,
        player: Option<(&str, Vec<u8>)>,
    ) -> Result<()> {
        self.finish_pending()?;
        let mut groups = BTreeMap::<PathBuf, Vec<&Chunk>>::new();
        for chunk in chunks {
            groups
                .entry(self.region((chunk.level.x, chunk.level.z)))
                .or_default()
                .push(chunk);
        }
        if groups.len() == 1 && player.is_none() {
            let (path, updates) = groups.pop_first().unwrap();
            let parent = path.parent().unwrap();
            let mut temp = NamedTempFile::new_in(parent)?;
            self.write_region(&path, &updates, temp.as_file_mut())?;
            temp.persist(&path)?;
            sync_dir(parent)?;
            return Ok(());
        }
        let staged = tempfile::Builder::new()
            .prefix("kousaka-stage-")
            .tempdir_in(&self.dir)?;
        if let Some((name, data)) = player {
            let mut f = File::create(staged.path().join(format!("player-{name}.dat")))?;
            f.write_all(&data)?;
            f.sync_all()?;
        }
        for (path, updates) in groups {
            let mut file = File::options()
                .read(true)
                .write(true)
                .create_new(true)
                .open(staged.path().join(path.file_name().unwrap()))?;
            self.write_region(&path, &updates, &mut file)?;
        }
        sync_dir(staged.path())?;
        fs::rename(staged.path(), self.pending())?;
        sync_dir(&self.dir)?;
        if let Err(e) = self.finish_pending() {
            eprintln!("Region install pending: {e:#}");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::BlockPos;
    #[test]
    fn reopen_finishes_a_partially_installed_region_transaction() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let mut world = World::open(tmp.path())?;
        let keys = [(-1, 0), (0, 0)];
        fs::create_dir(world.pending())?;
        for key in keys {
            world.load(key)?;
            let mut chunk = world.columns[&key].clone();
            chunk.level.set(
                BlockPos {
                    x: key.0 * 16,
                    y: 4,
                    z: 0,
                },
                35,
                9,
            );
            let region = world.region(key);
            let staged = world.pending().join(region.file_name().unwrap());
            // Build the two final region images as the writer does before publishing.
            let scratch = NamedTempFile::new_in(tmp.path())?;
            world.write_region(&region, &[&chunk], &mut scratch.reopen()?)?;
            scratch.persist(staged)?;
        }
        let first = world.region(keys[0]);
        fs::rename(world.pending().join(first.file_name().unwrap()), first)?;
        drop(world);
        let mut world = World::open(tmp.path())?;
        assert!(!world.pending().exists());
        for key in keys {
            world.load(key)?;
            assert_eq!(
                world.block(BlockPos {
                    x: key.0 * 16,
                    y: 4,
                    z: 0
                }),
                (35, 9)
            );
        }
        Ok(())
    }
}
