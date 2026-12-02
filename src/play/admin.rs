//! Local administration after identity verification. None denotes the process console.
use super::{Game, message};
use anyhow::Result;
use std::sync::atomic::Ordering;

impl Game {
    pub fn save_time(&self) -> Result<()> {
        self.world
            .lock()
            .unwrap()
            .save_time(self.age.load(Ordering::Relaxed))
    }
    pub fn command(&self, sender: Option<&str>, line: &str) -> Vec<String> {
        if line.is_empty() || line.len() > 512 || line.chars().any(char::is_control) {
            return vec!["Invalid command".into()];
        }
        let (command, args) = line.split_once(' ').unwrap_or((line, ""));
        let args = args.trim();
        let privileged = sender.is_none_or(|s| {
            self.operators
                .iter()
                .any(|name| s.eq_ignore_ascii_case(name))
        });
        let reply = match command {
            "list" => {
                let mut names: Vec<_> = self
                    .avatars
                    .lock()
                    .unwrap()
                    .values()
                    .map(|v| v.name.clone())
                    .collect();
                names.sort_unstable();
                let mut lines = vec![format!("{} player(s) online", names.len())];
                lines.extend(names.chunks(6).map(|group| group.join(", ")));
                return lines;
            }
            "help" if privileged => "Commands: /list, /say, /time, /kick, /stop".into(),
            "help" => "Commands: /list, /help".into(),
            "time" | "kick" | "say" | "stop" if !privileged => "Permission denied".into(),
            "time" => {
                let parts: Vec<_> = args.split_whitespace().collect();
                match parts.as_slice() {
                    [verb, amount]
                        if let Ok(value) = amount.parse::<i32>()
                            && value >= 0
                            && matches!(*verb, "add" | "set") =>
                    {
                        let value = i64::from(value);
                        let time = if *verb == "set" {
                            self.age.store(value, Ordering::Relaxed);
                            value
                        } else {
                            self.age
                                .fetch_add(value, Ordering::Relaxed)
                                .wrapping_add(value)
                        };
                        let mut packet = vec![4];
                        packet.extend(time.to_be_bytes());
                        self.publish(None, packet);
                        format!("World time is {time}")
                    }
                    _ => "Usage: /time set <ticks> or /time add <ticks>".into(),
                }
            }
            "kick" => {
                let (target, reason) = args
                    .split_once(' ')
                    .unwrap_or((args, "Kicked by an operator"));
                if let Some(avatar) = self
                    .avatars
                    .lock()
                    .unwrap()
                    .values()
                    .find(|a| a.name.eq_ignore_ascii_case(target))
                {
                    avatar
                        .kick
                        .send_replace(Some(reason.chars().take(100).collect()));
                    format!("Kicked {}", avatar.name)
                } else {
                    "Player is offline".into()
                }
            }
            "say" if !args.is_empty() => {
                let name = sender.unwrap_or("Server");
                self.publish(
                    None,
                    message(
                        3,
                        &format!("[{name}] {}", args.chars().take(100).collect::<String>()),
                    ),
                );
                "Announcement sent".into()
            }
            "stop" if args.is_empty() => {
                self.stop.send_replace(true);
                "Stopping server".into()
            }
            _ => "Unknown command or invalid arguments. Try /help".into(),
        };
        vec![reply]
    }
}
