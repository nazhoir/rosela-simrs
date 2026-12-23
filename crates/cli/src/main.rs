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
    /// Import ICD-10 codes from a CSV file (columns: code,display).
    ImportIcd10 {
        #[arg(long)]
        file: PathBuf,
        /// Version label, for example "2019-who" or the publisher's edition.
        #[arg(long)]
        version: String,
    },
    /// Check the audit log hash chain from the first event to the last.
    AuditVerify,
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
        Command::Migrate => {
            let config = Config::load()?;
            let pool = rosela_db::connect(&config.database.url, 2).await?;
            rosela_db::migrate(&pool).await?;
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
