use super::{fail, print_json, CliError, ManagedStore};
use clap::{Args, Subcommand};
use helm_api::{StorageAction, StorageRequest};
use std::ffi::OsString;
use std::path::PathBuf;

#[derive(Debug, Args)]
pub(super) struct ProtectionArgs {
    #[command(subcommand)]
    command: Box<Operation>,
}

#[derive(Debug, Subcommand)]
enum Operation {
    /// Show actual coverage, drive goals and outstanding reservations.
    Status,
    /// Add folders on a drive and set its free-space goal. Existing files stay in place.
    Configure(Box<Configure>),
    /// Inspect developer output without moving it.
    Scan(Page),
    /// Preview permanent deletion. Confirm with --plan TOKEN --yes.
    Clean {
        #[command(flatten)]
        page: Page,
        #[command(flatten)]
        confirm: Confirm,
    },
    /// Evaluate saved pressure policy.
    Check {
        #[arg(long)]
        dry_run: bool,
    },
    /// Verify and restore the protection schedule without changing tool hooks.
    Repair(Confirm),
    /// Revoke further automatic cleanup.
    Disable(Confirm),
    /// Stop the current cleanup at a batch boundary.
    Cancel(Confirm),
    /// Release a lost reservation only after verifying all child processes have exited.
    Release {
        #[arg(long)]
        job: String,
        #[command(flatten)]
        confirm: Confirm,
    },
    /// Reserve growth and run a command with its original environment.
    Run {
        #[arg(long, required = true)]
        volume: Vec<PathBuf>,
        #[arg(long, required = true)]
        growth: Vec<String>,
        /// Hold until space is available for up to this many seconds. Ctrl+C cancels.
        #[arg(long, default_value_t = 0)]
        wait: u64,
        #[arg(last = true, required = true)]
        argv: Vec<OsString>,
    },
}

#[derive(Debug, Args)]
struct Page {
    #[arg(long, default_value_t = 0)]
    offset: usize,
    #[arg(long, default_value_t = 100)]
    limit: usize,
}
#[derive(Debug, Args)]
struct Confirm {
    /// Token returned by the reviewed dry run.
    #[arg(long)]
    plan: Option<String>,
    #[arg(long)]
    dry_run: bool,
    #[arg(long)]
    yes: bool,
}
#[derive(Debug, Args)]
struct Configure {
    #[arg(long, required = true)]
    watch: Vec<PathBuf>,
    /// Free-space goal for each selected drive, for example 15G.
    #[arg(long)]
    keep_free: String,
    /// Do not schedule background checks.
    #[arg(long)]
    manual: bool,
    /// Allow permanent deletion of verified idle disposable data without undo.
    #[arg(long, conflicts_with = "manual")]
    automatic: bool,
    #[command(flatten)]
    confirm: Confirm,
}

pub(super) fn run(store: ManagedStore, args: ProtectionArgs, json: bool) -> Result<i32, CliError> {
    use Operation::*;
    let mut r = StorageRequest::default();
    let mut confirm = None;
    let mut paging = None;
    r.action = match *args.command {
        Status => StorageAction::Status,
        Configure(c) => {
            r.watch = c.watch;
            r.keep_free = c.keep_free;
            r.manual = c.manual;
            r.automatic = c.automatic;
            confirm = Some(c.confirm);
            StorageAction::Configure
        }
        Scan(page) => {
            paging = Some(page);
            StorageAction::Scan
        }
        Clean { page, confirm: c } => {
            paging = Some(page);
            confirm = Some(c);
            StorageAction::Clean
        }
        Check { dry_run } => {
            r.dry_run = dry_run;
            StorageAction::Check
        }
        Repair(c) => {
            confirm = Some(c);
            StorageAction::Repair
        }
        Disable(c) => {
            confirm = Some(c);
            StorageAction::Disable
        }
        Cancel(c) => {
            confirm = Some(c);
            StorageAction::Cancel
        }
        Release { job, confirm } => {
            let apply = confirm.yes && !confirm.dry_run;
            let volumes = store.release_reservation(&job, apply).map_err(fail)?;
            if json {
                print_json(serde_json::to_value(
                    serde_json::json!({"job":job,"released":apply,"bytesByVolume":volumes}),
                ))?;
            } else {
                println!(
                    "{}",
                    if apply {
                        "Reservation released."
                    } else {
                        "Verify every child has exited before confirming with --yes."
                    }
                );
                for (volume, bytes) in volumes {
                    println!(
                        "{}  {}",
                        crate::escape_cli_controls(&volume),
                        crate::format_binary_bytes(bytes, false)
                    );
                }
            }
            return Ok(0);
        }
        Run {
            volume,
            growth,
            wait,
            argv,
        } => {
            return store
                .protected_run(&volume, &growth, &argv, wait)
                .map_err(fail)
        }
    };
    if let Some(c) = confirm {
        r.plan = c.plan;
        r.dry_run = c.dry_run;
        r.yes = c.yes;
    }
    if let Some(p) = paging {
        r.offset = p.offset;
        r.limit = p.limit;
    }
    let report = store.protect(&r).map_err(fail)?;
    if json {
        print_json(serde_json::to_value(report))?;
        return Ok(0);
    }
    let fmt = |n| crate::format_binary_bytes(n, false);
    println!("Developer Storage — {}", report.health);
    if r.dry_run && r.action != StorageAction::Clean {
        if let Some(token) = &report.plan {
            println!("Confirm these settings with --plan {token} --yes.")
        }
    }
    for d in &report.drives {
        println!(
            "{} · {} free · keep {} · {} reserved · {} shortfall",
            crate::escape_cli_controls(
                &d.folders
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            d.free.map(fmt).unwrap_or_else(|| "unknown".into()),
            fmt(d.reserve),
            fmt(d.reserved),
            fmt(d.shortfall)
        );
    }
    for note in &report.notes {
        println!("{}", crate::escape_cli_controls(note));
    }
    if matches!(
        r.action,
        StorageAction::Scan | StorageAction::Clean | StorageAction::Check
    ) {
        println!(
            "{} items · {} measured · {} pending{} · {} eligible · {} removed · {} observed gain",
            report.total,
            fmt(report.measured),
            report.pending_count,
            if report.incomplete { " (partial)" } else { "" },
            fmt(report.estimated),
            report.removed,
            fmt(report.recovered)
        );
        for i in report.items {
            println!(
                "{}  {}  {}  {}",
                crate::escape_cli_controls(&i.path.display().to_string()),
                i.kind,
                i.bytes.map(fmt).unwrap_or_else(|| "pending".into()),
                crate::escape_cli_controls(&i.reason)
            );
        }
        if let Some(plan) = report.plan {
            println!("Permanent deletion has no undo. Confirm the reviewed plan with --plan {plan} --yes.")
        }
    }
    Ok(0)
}
