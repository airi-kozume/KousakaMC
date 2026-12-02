mod auth;
mod config;
mod protocol;
mod server;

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
    let state = Arc::new(server::Server::new(cfg, auth::Ely::new()?));
    eprintln!("KousakaMC protocol 29 listening on {addr} with Ely.by authentication");
    tokio::select! {
        res = server::serve(listener,state) => res,
        res = tokio::signal::ctrl_c() => Ok(res?),
    }
}
