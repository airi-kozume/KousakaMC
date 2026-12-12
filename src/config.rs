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
    #[serde(default)]
    pub banned_players: Vec<String>,
    #[serde(default)]
    pub banned_ips: Vec<IpAddr>,
}

fn enabled() -> bool {
    true
}
fn default_distance() -> i32 {
    10
}
impl Config {
    pub fn load(path: Option<PathBuf>) -> Result<Self> {
        let default = Path::new("server.toml");
        let settings = match path.as_deref() {
            Some(path) => std::fs::read_to_string(path)
                .with_context(|| format!("reading {}", path.display()))?,
            None if default.try_exists()? => std::fs::read_to_string(default)?,
            None => include_str!("../server.example.toml").to_owned(),
        };
        let mut config: Self = toml::from_str(&settings)?;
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
