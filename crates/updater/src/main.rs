// SPDX-License-Identifier: AGPL-3.0-or-later
//! `rosela-updater`: the update agent of a server (see the library).

use anyhow::Context;
use clap::{Args, Parser, Subcommand, ValueEnum};
use rosela_release::agent::{Kind, Phase, Reply, Request, SOCKET};
use rosela_release::{Feed, Version};
use rosela_updater::Settings;
use rosela_updater::run::{Health, Runner};
use rosela_updater::serve::{Agent, serve};
use std::path::PathBuf;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[derive(Parser)]
#[command(
    name = "rosela-updater",
    version = rosela_release::VERSION,
    about = "Rosela-SIMRS update agent"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Answer the API on a Unix socket (the service of an installation).
    Serve {
        #[command(flatten)]
        common: Common,
        #[arg(long, default_value = SOCKET)]
        socket: PathBuf,
        /// Group of the API, which may connect: a name or an ID.
        #[arg(long, value_parser = group_id)]
        socket_group: u32,
    },
    /// Show what the running agent knows, as JSON.
    Status(Ask),
    /// Look for a newer release.
    Check(Ask),
    /// Update to a release, as the button in the app does.
    Start {
        #[command(flatten)]
        ask: Ask,
        #[arg(long)]
        version: Version,
        /// Minutes before the server stops.
        #[arg(long, default_value_t = 0)]
        delay_minutes: u32,
    },
    /// Call off an update that has not stopped the server yet.
    Cancel(Ask),
    /// Carry out the update that `serve` recorded. Started by `serve`.
    Run {
        #[command(flatten)]
        common: Common,
    },
}

#[derive(Args)]
struct Ask {
    #[arg(long, default_value = SOCKET)]
    socket: PathBuf,
}

impl Ask {
    async fn send(&self, request: Request) -> anyhow::Result<()> {
        let mut stream = tokio::net::UnixStream::connect(&self.socket)
            .await
            .context("the update agent is not running")?;
        let mut line = serde_json::to_vec(&request)?;
        line.push(b'\n');
        stream.write_all(&line).await?;
        let mut reply = String::new();
        stream.read_to_string(&mut reply).await?;
        let reply: Reply = serde_json::from_str(&reply)?;
        println!("{}", serde_json::to_string_pretty(&reply)?);
        anyhow::ensure!(matches!(reply, Reply::Status(_)), "the agent refused");
        Ok(())
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum KindArg {
    Compose,
    Native,
}

#[derive(Args)]
struct Common {
    #[arg(long)]
    kind: KindArg,
    #[arg(long, default_value = "/var/lib/rosela-updater")]
    state_dir: PathBuf,
    /// Where releases are unpacked and run from.
    #[arg(long)]
    work_dir: Option<PathBuf>,
}

impl Common {
    fn settings(self) -> Settings {
        // Set by the administrator for a mirror or a build of their own.
        // Only root can set them: they are in the agent's own environment.
        let var = |name: &str| std::env::var(name).ok().filter(|v| !v.trim().is_empty());
        let kind = match self.kind {
            KindArg::Compose => Kind::Compose,
            KindArg::Native => Kind::Native,
        };
        Settings {
            kind,
            work_dir: self.work_dir.unwrap_or_else(|| match kind {
                Kind::Compose => self.state_dir.join("work"),
                // /var can be mounted without the right to run programs.
                Kind::Native => "/opt/rosela/update".into(),
            }),
            state_dir: self.state_dir,
            feed: var("ROSELA_UPDATE_FEED").map_or_else(Feed::default, |u| Feed::new(&u)),
            public_key: var("ROSELA_UPDATE_PUBLIC_KEY")
                .or_else(|| rosela_release::PUBLIC_KEY.map(str::to_owned)),
            version: rosela_release::current(),
        }
    }
}

fn group_id(text: &str) -> Result<u32, String> {
    if let Ok(id) = text.parse() {
        return Ok(id);
    }
    std::fs::read_to_string("/etc/group")
        .map_err(|e| e.to_string())?
        .lines()
        .map(|l| l.split(':').collect::<Vec<_>>())
        .find(|f| f.first() == Some(&text))
        .and_then(|f| f.get(2)?.parse().ok())
        .ok_or_else(|| format!("there is no group {text}"))
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .init();
    match Cli::parse().command {
        Command::Serve {
            common,
            socket,
            socket_group,
        } => serve(Agent::new(common.settings())?, &socket, socket_group).await,
        Command::Status(ask) => ask.send(Request::Status {}).await,
        Command::Check(ask) => ask.send(Request::Check {}).await,
        Command::Start {
            ask,
            version,
            delay_minutes,
        } => {
            ask.send(Request::Start {
                version,
                delay_minutes,
            })
            .await
        }
        Command::Cancel(ask) => ask.send(Request::Cancel {}).await,
        Command::Run { common } => {
            let settings = common.settings();
            let health = Health::of(settings.kind);
            let ended = Runner::new(settings, health)?.run().await;
            tracing::info!(?ended, "update ended");
            anyhow::ensure!(
                matches!(ended, Phase::Done | Phase::Cancelled),
                "the update ended as {ended:?}"
            );
            Ok(())
        }
    }
}
