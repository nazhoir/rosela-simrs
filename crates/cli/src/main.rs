// SPDX-License-Identifier: AGPL-3.0-or-later
//! `roselactl`: administration tool for Rosela-SIMRS installations.

use anyhow::Context;
use clap::{Parser, Subcommand};
use rosela_app::{App, Config};
use rosela_audit::ChainCheck;
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "roselactl",
    version,
    about = "Rosela-SIMRS administration tool"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print the OpenAPI document (or write it to a file).
    Openapi {
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// Generate a new data encryption key for ROSELA__SECURITY__DATA_KEY.
    GenKey,
    /// Apply pending database migrations.
    Migrate,
    /// Check the installation and upgrade the database to this release
    /// (take a backup first; infra/upgrade.sh does both).
    Upgrade {
        /// Only run the checks and list pending migrations.
        #[arg(long)]
        dry_run: bool,
    },
    /// Import ICD-10 codes from a CSV file (columns: code,display).
    ImportIcd10 {
        #[arg(long)]
        file: PathBuf,
        /// Version label, for example "2019-who" or the publisher's edition.
        #[arg(long)]
        version: String,
    },
    /// Import ICD-9-CM procedure codes from a CSV file (columns: code,display).
    ImportIcd9cm {
        #[arg(long)]
        file: PathBuf,
        /// Version label, for example "2010" or the publisher's edition.
        #[arg(long)]
        version: String,
    },
    /// Check the audit log hash chain from the first event to the last.
    AuditVerify,
    /// Show outbox messages per kind and status.
    Outbox {
        /// Put messages that were given up back in the queue.
        #[arg(long)]
        retry_dead: bool,
    },
    /// Import data from a SIMRS-Khanza database (planned for phase 2).
    ImportKhanza,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Openapi { output } => {
            let json = rosela_api::openapi::json();
            match output {
                Some(path) => std::fs::write(&path, json)
                    .with_context(|| format!("writing {}", path.display()))?,
                None => print!("{json}"),
            }
        }
        Command::GenKey => println!("{}", rosela_auth::crypto::DataCipher::generate_key()),
        Command::Upgrade { dry_run } => {
            let report = rosela_app::maintenance::upgrade(&Config::load()?, dry_run).await?;
            println!("Rosela-SIMRS {}.", report.version);
            println!("Audit log intact: {} events checked.", report.audit_events);
            if report.pending.is_empty() {
                println!("The database is up to date.");
            } else {
                println!("Pending migrations:");
                for (version, description) in &report.pending {
                    println!("  {version}  {description}");
                }
            }
            if report.applied {
                println!("Upgrade finished and recorded in the audit log.");
            } else if !report.pending.is_empty() {
                println!("Dry run: nothing was changed.");
            }
        }
        Command::Migrate => {
            rosela_app::maintenance::migrate(&Config::load()?).await?;
            println!("Migrations applied.");
        }
        Command::ImportIcd10 { file, version } => {
            let reader = std::fs::File::open(&file)
                .with_context(|| format!("opening {}", file.display()))?;
            let rows = rosela_terminology::icd10::parse_csv(reader)?;
            let pairs: Vec<(String, String)> =
                rows.into_iter().map(|r| (r.code, r.display)).collect();
            let app = App::from_config(Config::load()?).await?;
            let n = rosela_app::usecase::terminology::import_icd10(&app, &version, &pairs)
                .await
                .map_err(|e| anyhow::anyhow!("{e}"))?;
            println!(
                "Imported {n} ICD-10 codes as version {version} and made it the active version."
            );
        }
        Command::ImportIcd9cm { file, version } => {
            let reader = std::fs::File::open(&file)
                .with_context(|| format!("opening {}", file.display()))?;
            let rows = rosela_terminology::icd9cm::parse_csv(reader)?;
            let pairs: Vec<(String, String)> =
                rows.into_iter().map(|r| (r.code, r.display)).collect();
            let app = App::from_config(Config::load()?).await?;
            let n = rosela_app::usecase::terminology::import_icd9cm(&app, &version, &pairs)
                .await
                .map_err(|e| anyhow::anyhow!("{e}"))?;
            println!(
                "Imported {n} ICD-9-CM codes as version {version} and made it the active version."
            );
        }
        Command::AuditVerify => {
            let app = App::from_config(Config::load()?).await?;
            match rosela_app::usecase::audit_log::verify_chain(&app)
                .await
                .map_err(|e| anyhow::anyhow!("{e}"))?
            {
                ChainCheck::Intact { events } => {
                    println!("Audit log intact: {events} events checked.")
                }
                ChainCheck::Broken { at_seq } => {
                    eprintln!("Audit log BROKEN from event number {at_seq}.");
                    std::process::exit(2);
                }
            }
        }
        Command::Outbox { retry_dead } => {
            let app = App::from_config(Config::load()?).await?;
            let err = |e: rosela_app::AppError| anyhow::anyhow!("{e}");
            if retry_dead {
                let n = rosela_app::usecase::outbox::retry_dead(&app)
                    .await
                    .map_err(err)?;
                println!("{n} messages queued again.");
            }
            let counts = rosela_app::usecase::outbox::counts(&app)
                .await
                .map_err(err)?;
            if counts.is_empty() {
                println!("The outbox is empty.");
            }
            for c in counts {
                println!("{:<32} {:<8} {}", c.kind, c.status, c.count);
            }
        }
        Command::ImportKhanza => {
            let stages: Vec<String> = rosela_migrate_khanza::STAGES
                .iter()
                .map(|s| format!("{s:?}"))
                .collect();
            eprintln!(
                "Importing from SIMRS-Khanza is planned for phase 2 (stages: {}).",
                stages.join(", ")
            );
            std::process::exit(1);
        }
    }
    Ok(())
}
