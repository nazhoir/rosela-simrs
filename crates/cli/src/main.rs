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
    /// Import a facility's data from its SIMRS-Khanza database. The source
    /// is read from ROSELA_KHANZA_URL (mysql://user:password@host/db; use
    /// an account with SELECT rights only). Without --apply this is a dry
    /// run that keeps nothing.
    ImportKhanza {
        /// The facility to import into: its ID or its code.
        #[arg(long)]
        facility: String,
        /// Keep what is imported. Without it nothing is written.
        #[arg(long)]
        apply: bool,
        /// Run only these stages (master, patients, encounters,
        /// medical_records); each needs the ones before it. All by default.
        #[arg(long = "stage", value_name = "STAGE")]
        stages: Vec<String>,
        /// Write the refused rows to this CSV file.
        #[arg(long)]
        rejects: Option<PathBuf>,
    },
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
        Command::ImportKhanza {
            facility,
            apply,
            stages,
            rejects,
        } => {
            let url = std::env::var("ROSELA_KHANZA_URL")
                .context("set ROSELA_KHANZA_URL to the SIMRS-Khanza database (mysql://...)")?;
            let app = App::from_config(Config::load()?).await?;
            let facility_id: uuid::Uuid = match facility.parse() {
                Ok(id) => id,
                Err(_) => sqlx::query_scalar("SELECT id FROM core.facility WHERE code = $1")
                    .bind(&facility)
                    .fetch_optional(&app.db)
                    .await?
                    .with_context(|| format!("no facility with the code {facility}"))?,
            };
            let stages = if stages.is_empty() {
                rosela_migrate_khanza::STAGES.to_vec()
            } else {
                stages
                    .iter()
                    .map(|s| {
                        rosela_migrate_khanza::Stage::parse(s)
                            .with_context(|| format!("unknown stage {s}"))
                    })
                    .collect::<anyhow::Result<Vec<_>>>()?
            };
            let source = rosela_migrate_khanza::source::connect(&url)
                .await
                .map_err(anyhow::Error::msg)?;
            let opts = rosela_migrate_khanza::Options {
                facility_id,
                apply,
                stages,
            };
            let report = rosela_migrate_khanza::run(&source, &app.db, &opts).await?;
            println!(
                "{}",
                if report.dry_run {
                    "Dry run: nothing was kept. Run again with --apply to import."
                } else {
                    "Imported."
                }
            );
            println!(
                "{:<22} {:>9} {:>9} {:>9}",
                "", "written", "earlier", "refused"
            );
            for c in &report.counts {
                println!(
                    "{:<22} {:>9} {:>9} {:>9}",
                    c.entity, c.written, c.already, c.rejected
                );
            }
            for n in &report.notes {
                println!("{n}");
            }
            if let Some(path) = rejects {
                std::fs::write(&path, report.rejects_csv()?)
                    .with_context(|| format!("cannot write {}", path.display()))?;
                println!(
                    "{} refused rows written to {}.",
                    report.rejected.len(),
                    path.display()
                );
            } else if !report.rejected.is_empty() {
                println!(
                    "{} rows were refused; add --rejects refused.csv to list them.",
                    report.rejected.len()
                );
            }
        }
    }
    Ok(())
}
