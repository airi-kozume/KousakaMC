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
    let cfg = config::Config::load(args.next().map(PathBuf::from))?;
    ensure!(args.next().is_none(), "usage: kousaka-mc [server.toml]");
    let listener = TcpListener::bind(cfg.bind).await?;
    let addr = listener.local_addr()?;
    let state = Arc::new(server::Server::new(cfg, auth::Ely::new()?)?);
    eprintln!("KousakaMC protocol 29 listening on {addr} with Ely.by authentication");
    server::serve(listener, state, async {
        let _ = tokio::signal::ctrl_c().await;
    })
    .await
}

#[cfg(test)]
mod interop_tests;
