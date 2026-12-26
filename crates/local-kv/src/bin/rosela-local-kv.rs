// SPDX-License-Identifier: AGPL-3.0-or-later
//! Runs the local key-value store on its own, for development and for
//! running the API tests against it:
//! `rosela-local-kv [ADDRESS]` (default 127.0.0.1:6390). Set
//! `ROSELA_KV_PASSWORD` to require a password.

use rosela_local_kv::LocalKv;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let bind = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "127.0.0.1:6390".into())
        .parse()
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
    let password = std::env::var("ROSELA_KV_PASSWORD")
        .ok()
        .filter(|p| !p.is_empty());
    let kv = LocalKv::start(bind, password).await?;
    println!("listening on {}", kv.addr());
    tokio::signal::ctrl_c().await?;
    Ok(())
}
