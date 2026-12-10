//! Local admission and operator records. Identity verification precedes admission.
use crate::config::Config;
use anyhow::{Context, Result, ensure};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    net::IpAddr,
    path::PathBuf,
};
use tokio::sync::watch;
use toml_edit::{Array, DocumentMut, value};

pub(crate) fn player_name(s: &str) -> bool {
    (1..=16).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

#[derive(Clone, PartialEq)]
struct Rules {
    operators: BTreeSet<String>,
    whitelist: BTreeSet<String>,
    enabled: bool,
    banned: BTreeSet<String>,
    ips: BTreeSet<IpAddr>,
}

impl Rules {
    fn from_config(cfg: &Config) -> Self {
        let names = |v: &[String]| v.iter().map(|s| s.to_ascii_lowercase()).collect();
        Self {
            operators: names(&cfg.operators),
            whitelist: names(&cfg.whitelist),
            enabled: cfg.whitelist_enabled.unwrap_or(!cfg.whitelist.is_empty()),
            banned: names(&cfg.banned_players),
            ips: cfg.banned_ips.iter().copied().collect(),
        }
    }
}

pub(crate) struct Access {
    rules: Rules,
    require_whitelist: bool,
    config: PathBuf,
    using_defaults: bool,
    online: BTreeMap<String, watch::Sender<Option<String>>>,
}

impl Access {
    pub fn new(cfg: &Config) -> Self {
        let rules = Rules::from_config(cfg);
        Self {
            require_whitelist: rules.enabled,
            rules,
            config: cfg.source.clone(),
            using_defaults: cfg.using_defaults,
            online: BTreeMap::new(),
        }
    }
    pub fn operator(&self, sender: Option<&str>) -> bool {
        sender.is_none_or(|s| self.rules.operators.contains(&s.to_ascii_lowercase()))
    }
    pub fn admit(&mut self, name: &str, ip: IpAddr, max: u8) -> Result<(), &'static str> {
        let key = name.to_ascii_lowercase();
        if self.rules.banned.contains(&key) {
            return Err("You are banned from this server!");
        }
        if self.rules.ips.contains(&ip) {
            return Err("Your IP address is banned from this server!");
        }
        if self.require_whitelist
            && !self.rules.operators.contains(&key)
            && !self.rules.whitelist.contains(&key)
        {
            return Err("You are not white-listed on this server!");
        }
        if self.online.len() >= usize::from(max) {
            return Err("Server full");
        }
        if self.online.contains_key(&key) {
            return Err("Already connected");
        }
        self.online.insert(key, watch::channel(None).0);
        Ok(())
    }
    pub fn leave(&mut self, key: &str) {
        self.online.remove(key);
    }
    pub fn count(&self) -> usize {
        self.online.len()
    }
    pub fn kick_signal(&self, name: &str) -> watch::Sender<Option<String>> {
        self.online[&name.to_ascii_lowercase()].clone()
    }
    fn settings(&self) -> Result<String> {
        match fs::read_to_string(&self.config) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && self.using_defaults => {
                Ok(include_str!("../server.example.toml").to_owned())
            }
            s => Ok(s?),
        }
    }

    fn persist(&mut self, next: Rules) -> Result<()> {
        let settings = self.settings()?;
        let disk = Rules::from_config(&toml::from_str(&settings)?);
        ensure!(
            disk == self.rules,
            "moderation settings changed on disk; restart to apply the edited settings"
        );
        if next == self.rules {
            return Ok(());
        }
        let mut doc = settings.parse::<DocumentMut>()?;
        for (key, old, new) in [
            ("operators", &self.rules.operators, &next.operators),
            ("banned_players", &self.rules.banned, &next.banned),
            ("whitelist", &self.rules.whitelist, &next.whitelist),
        ] {
            if old != new {
                doc[key] = value(new.iter().map(String::as_str).collect::<Array>());
            }
        }
        if self.rules.ips != next.ips {
            doc["banned_ips"] = value(next.ips.iter().map(ToString::to_string).collect::<Array>());
        }
        if self.rules.enabled != next.enabled || self.rules.whitelist != next.whitelist {
            doc["whitelist_enabled"] = value(next.enabled);
        }
        let parent = self
            .config
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(std::path::Path::new("."));
        let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
        if let Ok(meta) = fs::metadata(&self.config) {
            tmp.as_file().set_permissions(meta.permissions())?;
        }
        tmp.write_all(doc.to_string().as_bytes())?;
        tmp.as_file().sync_all()?;
        tmp.persist(&self.config)
            .context("replacing server settings")?;
        self.using_defaults = false;
        self.rules = next;
        #[cfg(unix)]
        if let Err(e) = fs::File::open(parent).and_then(|dir| dir.sync_all()) {
            eprintln!("Moderation settings installed; directory sync failed: {e}");
        }
        Ok(())
    }

    pub fn command(
        &mut self,
        sender: Option<&str>,
        command: &str,
        args: &str,
    ) -> Option<Vec<String>> {
        if !matches!(
            command,
            "op" | "deop" | "ban" | "pardon" | "ban-ip" | "pardon-ip" | "whitelist"
        ) {
            return None;
        }
        if !self.operator(sender) {
            return Some(vec!["Permission denied".into()]);
        }
        match self.edit(command, args) {
            Ok(lines) => {
                eprintln!("[{}] {command} {args}", sender.unwrap_or("Console"));
                Some(lines)
            }
            Err(e) => Some(vec![format!("Could not apply command: {e}")]),
        }
    }

    fn edit(&mut self, command: &str, args: &str) -> Result<Vec<String>> {
        let mut next = self.rules.clone();
        let name = args.to_ascii_lowercase();
        let reply = match command {
            "op" | "deop" | "ban" | "pardon" => {
                ensure!(player_name(args), "usage: /{command} <player>");
                match command {
                    "op" => {
                        next.operators.insert(name.clone());
                        format!("Opping {args}")
                    }
                    "deop" => {
                        next.operators.remove(&name);
                        format!("De-opping {args}")
                    }
                    "ban" => {
                        next.banned.insert(name.clone());
                        format!("Banning {args}")
                    }
                    _ => {
                        next.banned.remove(&name);
                        format!("Pardoning {args}")
                    }
                }
            }
            "ban-ip" | "pardon-ip" => {
                let ip = args
                    .parse::<IpAddr>()
                    .with_context(|| format!("usage: /{command} <address>"))?;
                if command == "ban-ip" {
                    next.ips.insert(ip);
                    format!("Banning ip {ip}")
                } else {
                    next.ips.remove(&ip);
                    format!("Pardoning ip {ip}")
                }
            }
            "whitelist" => {
                let words: Vec<_> = args.split_whitespace().collect();
                match words.as_slice() {
                    ["on" | "off"] => {
                        next.enabled = words[0] == "on";
                        format!("Whitelist {} after restart", words[0])
                    }
                    [action @ ("add" | "remove"), who] if player_name(who) => {
                        let who = who.to_ascii_lowercase();
                        if *action == "add" {
                            next.whitelist.insert(who.clone());
                            format!("Added {who} to white-list")
                        } else {
                            next.whitelist.remove(&who);
                            format!("Removed {who} from white-list")
                        }
                    }
                    ["list"] => {
                        let mut lines = vec!["White-listed players:".into()];
                        let names: Vec<_> = next.whitelist.into_iter().collect();
                        lines.extend(names.chunks(6).map(|chunk| chunk.join(", ")));
                        return Ok(lines);
                    }
                    ["reload"] => {
                        let disk = Rules::from_config(&toml::from_str(&self.settings()?)?);
                        self.rules.whitelist = disk.whitelist;
                        self.rules.enabled = disk.enabled;
                        return Ok(vec!["Reloaded white-list".into()]);
                    }
                    _ => {
                        return Ok(vec![
                            "Usage: /whitelist on|off|list|reload|add <player>|remove <player>"
                                .into(),
                        ]);
                    }
                }
            }
            _ => unreachable!(),
        };
        self.persist(next)?;
        if command == "ban"
            && let Some(connected) = self.online.get(&name)
        {
            connected.send_replace(Some("Banned by admin".into()));
        }
        Ok(vec![reply])
    }
}
