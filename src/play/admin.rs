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
        if let Some(name) = sender {
            if command.eq_ignore_ascii_case("me") {
                if !args.is_empty() {
                    self.announce(message(3, &format!("* {name} {args}")));
                }
                return Vec::new();
            }
            if command.eq_ignore_ascii_case("tell") {
                let Some((target, text)) = args.split_once(' ') else {
                    return Vec::new();
                };
                for game in self.dimensions() {
                    let players = game.avatars.lock().unwrap();
                    if let Some((&id, _)) = players
                        .iter()
                        .find(|(_, a)| a.name.eq_ignore_ascii_case(target))
                    {
                        let _ = game.events.send(super::Event {
                            exclude: None,
                            only: Some(id),
                            column: None,
                            data: message(3, &format!("§7{name} whispers {text}")).into(),
                        });
                        return Vec::new();
                    }
                }
                return vec!["§cThere's no player by that name online.".into()];
            }
        }
        let privileged = {
            let mut access = self.access.lock().unwrap();
            if let Some(reply) = access.command(sender, command, args) {
                return reply;
            }
            access.operator(sender)
        };
        let can_give = privileged
            || sender.is_some_and(|s| {
                self.give_players
                    .iter()
                    .any(|name| s.eq_ignore_ascii_case(name))
            });
        let reply = match command {
            "list" => {
                let mut names = Vec::new();
                for dimension in self.dimensions() {
                    names.extend(
                        dimension
                            .avatars
                            .lock()
                            .unwrap()
                            .values()
                            .map(|a| a.name.clone()),
                    );
                }
                names.sort_unstable();
                let mut lines = vec![format!("{} player(s) online", names.len())];
                lines.extend(names.chunks(6).map(|group| group.join(", ")));
                return lines;
            }
            "help" if privileged => {
                return vec![
                    "Commands: /list, /me, /tell, /give, /say, /time, /toggledownfall, /kick, /stop".into(),
                    "/op, /deop, /ban, /pardon, /ban-ip, /pardon-ip, /whitelist".into(),
                ];
            }
            "help" if can_give => "Commands: /list, /me, /tell, /help, /give".into(),
            "give" if can_give => self.give(args),
            "give" => "Permission denied".into(),
            "help" => "Commands: /list, /me, /tell, /help".into(),
            "time" | "kick" | "say" | "stop" | "toggledownfall" if !privileged => {
                "Permission denied".into()
            }
            "toggledownfall" if args.is_empty() => {
                if let Some(overworld) = self
                    .dimensions()
                    .into_iter()
                    .find(|g| g.dimension == crate::world::Dimension::Overworld)
                {
                    let mut world = overworld.world.lock().unwrap();
                    overworld.sync_weather(&mut world, overworld.ticks.load(Ordering::Relaxed));
                    world.weather.toggle();
                }
                "Toggling downfall".into()
            }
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
                        for game in self.dimensions() {
                            if game.dimension != self.dimension {
                                game.age.store(time, Ordering::Relaxed);
                            }
                            game.publish(None, packet.clone());
                        }
                        format!("World time is {time}")
                    }
                    _ => "Usage: /time set <ticks> or /time add <ticks>".into(),
                }
            }
            "kick" => {
                let (target, reason) = args
                    .split_once(' ')
                    .unwrap_or((args, "Kicked by an operator"));
                for game in self.dimensions() {
                    if let Some(avatar) = game
                        .avatars
                        .lock()
                        .unwrap()
                        .values()
                        .find(|a| a.name.eq_ignore_ascii_case(target))
                    {
                        avatar
                            .kick
                            .send_replace(Some(reason.chars().take(100).collect()));
                        return vec![format!("Kicked {}", avatar.name)];
                    }
                }
                "Player is offline".into()
            }
            "say" if !args.is_empty() => {
                let name = sender.unwrap_or("Server");
                self.announce(message(
                    3,
                    &format!("[{name}] {}", args.chars().take(100).collect::<String>()),
                ));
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
    fn give(&self, args: &str) -> String {
        let usage = "Usage: /give <player> <item ID> [count 1-64] [damage]";
        let mut words = args.split_whitespace();
        let (Some(target), Some(id)) = (words.next(), words.next()) else {
            return usage.into();
        };
        let (Ok(id), Ok(count), Ok(damage)) = (
            id.parse::<i16>(),
            words.next().unwrap_or("1").parse::<i8>(),
            words.next().unwrap_or("0").parse::<i16>(),
        ) else {
            return usage.into();
        };
        if !crate::inventory::known_item(id)
            || !(1..=64).contains(&count)
            || damage < 0
            || words.next().is_some()
        {
            return usage.into();
        }
        for game in self.dimensions() {
            let mut world = game.world.lock().unwrap();
            let player = game
                .avatars
                .lock()
                .unwrap()
                .values()
                .find(|a| a.name.eq_ignore_ascii_case(target))
                .map(|a| (a.name.clone(), a.pose));
            if let Some((name, pose)) = player {
                return match world.give_item(&pose, crate::inventory::Item::new(id, count, damage))
                {
                    Ok(()) => format!("Gave {name} {count} of {id}:{damage}"),
                    Err(e) => {
                        eprintln!("Giving item to {name}: {e}");
                        "Could not save the item".into()
                    }
                };
            }
        }
        "Player is offline".into()
    }
}
