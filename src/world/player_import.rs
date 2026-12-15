//! Explicit offline conversion only. Login never consults world/players.
use super::{Dimension, Tags, World, storage};
use crate::inventory::{Item, known_item};
use anyhow::{Context, Result, ensure};
use fastnbt::Value;
use flate2::read::GzDecoder;
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::Path,
};
use tempfile::NamedTempFile;

impl World {
    pub(crate) fn import_player(&self, source: &Path, account: &str) -> Result<()> {
        ensure!(
            self.dimension == Dimension::Overworld,
            "import requires the Overworld lock"
        );
        ensure!(
            crate::access::player_name(account),
            "invalid Ely.by account name"
        );
        let dir = self.player_dir();
        let path = dir.join(format!("player-{}.dat", account.to_ascii_lowercase()));
        ensure!(
            !path.try_exists()?,
            "destination already has a player record"
        );
        for realm in ["", "DIM1", "DIM-1"] {
            ensure!(
                !self.dir.join(realm).join("kousaka-pending").try_exists()?,
                "finish pending saves before import"
            );
        }

        let mut bytes = Vec::new();
        const LIMIT: u64 = 2 * 1024 * 1024;
        GzDecoder::new(File::open(source)?)
            .take(LIMIT + 1)
            .read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() as u64 <= LIMIT,
            "oversized native player record"
        );
        let mut data: Tags = fastnbt::from_bytes(&bytes)?;
        ensure!(
            !data.contains_key("DataVersion")
                && matches!(data.get("playerGameType"), Some(Value::Int(0 | 1))),
            "expected a 1.2.5 player record"
        );
        for reserved in [
            "KousakaFlying",
            "Cursor",
            "EnchantItem",
            "EnchantOpen",
            "DropCursorOnClose",
            "Workbench",
        ] {
            ensure!(
                !data.contains_key(reserved),
                "unexpected Kousaka field {reserved}"
            );
        }
        let Some(Value::Compound(abilities)) = data.remove("abilities") else {
            anyhow::bail!("missing native abilities")
        };
        // The local server mode controls all privileges. Only the flight toggle carries over.
        let flying = self.creative && abilities.get("flying") == Some(&Value::Byte(1));
        let Some(Value::List(items)) = data.insert("Inventory".into(), Value::List(Vec::new()))
        else {
            anyhow::bail!("missing native inventory")
        };
        let (pose, mut inv) = self.decode_player(&fastnbt::to_bytes(&data)?)?;
        ensure!(pose.valid(), "invalid player position");
        inv.flying = flying;
        for stack in items {
            let (slot, item) = Item::from_native(&stack)?;
            let target = match slot {
                0..=8 => slot + 36,
                9..=35 => slot,
                100..=103 => 108 - slot,
                _ => anyhow::bail!("unsupported native inventory slot {slot}"),
            };
            ensure!(
                known_item(item.id) && item.count <= 64,
                "invalid native stack in slot {slot}"
            );
            ensure!(inv.slots[target].is_none(), "duplicate native slot {slot}");
            inv.slots[target] = Some(item);
        }
        let bytes = Self::player_bytes(&pose, &inv)?;
        // Check the converted record with the same decoder used by authenticated login.
        let mut check = Vec::new();
        GzDecoder::new(bytes.as_slice()).read_to_end(&mut check)?;
        ensure!(
            check.len() as u64 <= LIMIT,
            "converted player record too large"
        );
        self.decode_player(&check)
            .context("invalid converted record")?;
        fs::create_dir_all(&dir)?;
        let mut tmp = NamedTempFile::new_in(&dir)?;
        tmp.write_all(&bytes)?;
        tmp.as_file().sync_all()?;
        tmp.persist_noclobber(path)?;
        storage::sync_dir(&dir)
    }
}
