use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{
    net::{IpAddr, SocketAddr},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Survival,
    Creative,
}
impl Mode {
    pub fn creative(self) -> bool {
        matches!(self, Self::Creative)
    }
}

#[derive(Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Generator {
    #[default]
    Flat,
    Overworld,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(skip)]
    pub source: PathBuf,
    #[serde(skip)]
    pub using_defaults: bool,
    pub bind: SocketAddr,
    pub motd: String,
    #[serde(default = "default_distance")]
    pub view_distance: i32,
    #[serde(default = "enabled")]
    pub spawn_animals: bool,
    #[serde(default = "enabled")]
    pub spawn_monsters: bool,
    #[serde(default)]
    pub village_sieges: bool,
    #[serde(default)]
    pub restart_brewing_on_load: bool,
    // Older worlds may have unprotected wooden builds next to permanent fires.
    #[serde(default)]
    pub fire_spread: bool,
    #[serde(default)]
    pub enderman_blocks: bool,
    #[serde(default)]
    pub silverfish_blocks: bool,
    #[serde(default)]
    pub dragon_blocks: bool,
    pub max_players: u8,
    pub world: PathBuf,
    #[serde(default)]
    pub world_generator: Generator,
    pub world_seed: Option<i64>,
    pub game_mode: Option<Mode>,
    #[serde(default)]
    pub whitelist: Vec<String>,
    pub whitelist_enabled: Option<bool>,
    #[serde(default)]
    pub operators: Vec<String>,
    #[serde(default)]
    pub give_players: Vec<String>,
    #[serde(default)]
    pub spawn_protection: u32,
    #[serde(default = "easy")]
    pub difficulty: u8,
    #[serde(default)]
    pub banned_players: Vec<String>,
    #[serde(default)]
    pub banned_ips: Vec<IpAddr>,
}

fn easy() -> u8 {
    1
}
fn enabled() -> bool {
    true
}
fn default_distance() -> i32 {
    10
}
impl Config {
    // Starting without a settings file may reopen an older ./world. Require
    // an explicit opt-in before spreading fires, even when an administrative
    // command later writes the first server.toml.
    pub(crate) fn implicit_settings() -> Result<String> {
        let mut settings =
            include_str!("../server.example.toml").parse::<toml_edit::DocumentMut>()?;
        settings["fire_spread"] = toml_edit::value(false);
        Ok(settings.to_string())
    }

    pub fn load(path: Option<PathBuf>) -> Result<Self> {
        let default = Path::new("server.toml");
        let settings = match path.as_deref() {
            Some(path) => std::fs::read_to_string(path)
                .with_context(|| format!("reading {}", path.display()))?,
            None if default.try_exists()? => std::fs::read_to_string(default)?,
            None => Self::implicit_settings()?,
        };
        let mut config: Self = toml::from_str(&settings)?;
        ensure!(config.difficulty <= 3, "difficulty must be 0..3");
        let source = path.as_deref().unwrap_or(default);
        config.using_defaults = path.is_none() && !source.try_exists()?;
        config.source = if config.using_defaults {
            std::env::current_dir()?.join(source)
        } else {
            source.canonicalize()?
        };
        ensure!(
            config.max_players > 0 && config.max_players <= 127,
            "max_players must be 1..127"
        );
        ensure!(
            config.motd.encode_utf16().count() <= 59
                && !config.motd.contains('§')
                && !config.motd.chars().any(char::is_control),
            "invalid MOTD"
        );
        ensure!(
            (1..=15).contains(&config.view_distance),
            "view_distance must be 1..15"
        );
        Ok(config)
    }
}
