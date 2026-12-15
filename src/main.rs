mod access;
mod auth;
mod config;
mod inventory;
mod play;
mod protocol;
mod server;
mod world;

use anyhow::{Result, ensure};
use std::{path::PathBuf, sync::Arc};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let first = args.next();
    if first.as_deref() == Some(std::ffi::OsStr::new("--import-player")) {
        let (Some(path), Some(source), Some(name), None) =
            (args.next(), args.next(), args.next(), args.next())
        else {
            anyhow::bail!("usage: kousaka-mc --import-player server.toml original.dat ElyName")
        };
        let cfg = config::Config::load(Some(path.into()))?;
        let name = name
            .to_str()
            .ok_or_else(|| anyhow::anyhow!("invalid destination name"))?;
        ensure!(
            cfg.world.join("level.dat").is_file(),
            "existing world required"
        );
        let world = world::World::open_generated(
            &cfg.world,
            cfg.game_mode,
            cfg.world_generator,
            cfg.world_seed,
        )?;
        world.import_player(std::path::Path::new(&source), name)?;
        println!(
            "Imported player data for {name}. Ely.by verification is still required at login."
        );
        return Ok(());
    }
    if first.as_deref() == Some(std::ffi::OsStr::new("--repair-villages")) {
        let path = args.next().map(PathBuf::from);
        ensure!(
            path.is_some() && args.next().is_none(),
            "usage: kousaka-mc --repair-villages server.toml"
        );
        let cfg = config::Config::load(path)?;
        ensure!(
            cfg.world.join("level.dat").is_file(),
            "existing world required"
        );
        return world::World::open_generated(
            &cfg.world,
            None,
            cfg.world_generator,
            cfg.world_seed,
        )?
        .repair_villages();
    }
    let cfg = config::Config::load(first.map(PathBuf::from))?;
    ensure!(args.next().is_none(), "usage: kousaka-mc [server.toml]");
    let listener = TcpListener::bind(cfg.bind).await?;
    let addr = listener.local_addr()?;
    let state = Arc::new(server::Server::new(cfg, auth::Ely::new()?)?);
    eprintln!("KousakaMC protocol 29 listening on {addr} with Ely.by authentication");
    let console = Arc::downgrade(&state);
    std::thread::spawn(move || {
        use std::io::BufRead;
        for line in std::io::stdin()
            .lock()
            .lines()
            .map_while(std::result::Result::ok)
        {
            let Some(server) = console.upgrade() else {
                break;
            };
            server.console(line.trim());
        }
    });
    server::serve(listener, state, async {
        let _ = tokio::signal::ctrl_c().await;
    })
    .await
}

#[cfg(test)]
mod interop_tests;
