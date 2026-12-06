use std::path::{Path, PathBuf};

use clap::{Args, Subcommand, ValueEnum};
use helm_api::{
    ManagedApplyCommand, ManagedApplyOutcome, ManagedConfigEdit, ManagedFolderCommand,
    ManagedLocationDraft, ManagedPlan, ManagedPlanQuery, ManagedPurgeCommand, ManagedPurgeMode,
    ManagedPurgeStatus, ManagedRecoveryEntry, ManagedRecoveryStatus, ManagedReportQuery,
    ManagedRestoreCommand, ManagedRootMode, ManagedSessionShell, ManagedVerdict,
};
use helm_core::managed::{self, ManagedStore, NeverTouchEdit};

use crate::CliError;

#[cfg(test)]
mod config_tests;

fn print_recovery(entries: &[ManagedRecoveryEntry]) {
    let path_text = |path: &Path| crate::escape_cli_controls(&path.to_string_lossy());
    for entry in entries {
        let label = match entry.status {
            ManagedRecoveryStatus::Pending => "Interrupted apply",
            ManagedRecoveryStatus::Returned => "Recovered at the original path",
            ManagedRecoveryStatus::Quarantined => "Recovered in quarantine",
            ManagedRecoveryStatus::NeedsAttention => "Interrupted apply needs attention",
        };
        let location = entry
            .location
            .as_deref()
            .map(path_text)
            .unwrap_or_else(|| crate::escape_cli_controls(&entry.root));
        println!("{label} {location}.");
        if let Some(reason) = &entry.reason {
            println!("  {}", crate::escape_cli_controls(reason));
        }
        if entry.status != ManagedRecoveryStatus::Returned {
            if let Some(receipt) = &entry.receipt {
                println!("  Receipt {}.", path_text(receipt));
            }
        }
        if entry.status == ManagedRecoveryStatus::NeedsAttention {
            for path in [&entry.original, &entry.destination, &entry.staging]
                .into_iter()
                .flatten()
            {
                println!("  Check {}.", path_text(path));
            }
        }
    }
}

fn mutation_result<T>(result: Result<T, managed::ManagedError>, json: bool) -> Result<T, CliError> {
    match result {
        Ok(report) => Ok(report),
        Err(managed::ManagedError::AfterRecovery { source, recovery }) => {
            let error = source.to_string();
            if json {
                print_json(Ok(
                    serde_json::json!({ "error": error, "recovery": recovery }),
                ))?;
            } else {
                print_recovery(&recovery);
            }
            Err(fail(crate::escape_cli_controls(&error)))
        }
        Err(error) => Err(fail(crate::escape_cli_controls(&error.to_string()))),
    }
}

#[cfg(feature = "dev-fixtures")]
fn abort_managed_apply(checkpoint: managed::ManagedApplyCheckpoint) {
    use managed::ManagedApplyCheckpoint as Checkpoint;
    let name = match checkpoint {
        Checkpoint::IntentSynced => "intent-synced",
        Checkpoint::BeforeRename => "before-rename",
        Checkpoint::AfterRename => "after-rename",
    };
    if std::env::var("HELM_ABORT_MANAGED_APPLY_AT").is_ok_and(|value| value == name) {
        std::process::abort();
    }
}

/// Show and create temporary, scratch and other folders in chosen locations.
#[derive(Args, Debug)]
pub struct ManagedArgs {
    /// Directory holding managed.toml and managed.local.toml.
    #[arg(long, global = true)]
    config_dir: Option<PathBuf>,
    /// Print JSON output.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: ManagedAction,
}

#[derive(Subcommand, Debug)]
enum ManagedAction {
    /// Show folders, their size, and how long to keep them.
    Report {
        #[arg(long)]
        root: Option<String>,
    },
    /// Preview which folders could be set aside and why.
    Plan {
        /// Check one managed location.
        #[arg(long)]
        root: Option<String>,
        /// Save the plan to a file outside managed folders.
        #[arg(long, value_name = "FILE")]
        out: Option<PathBuf>,
    },
    /// Apply a saved cleanup plan.
    Apply { plan: PathBuf },
    /// Reconcile interrupted apply jobs without applying another plan or purging.
    Recover {
        /// Check one managed location.
        #[arg(long)]
        root: Option<String>,
    },
    /// Return a quarantined folder to its original path.
    Restore { receipt: PathBuf },
    /// Preview or clear quarantined folders after their keep period.
    Purge {
        /// Check one managed location.
        #[arg(long)]
        root: Option<String>,
        /// Permanently delete eligible folders.
        #[arg(long, conflicts_with = "trash")]
        yes: bool,
        /// Move eligible folders to the system trash.
        #[arg(long)]
        trash: bool,
    },
    /// Create a folder and write its folder note.
    New {
        kind: String,
        #[arg(long)]
        why: String,
        #[arg(long)]
        root: Option<String>,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        dry_run: bool,
    },
    /// Keep a folder forever.
    Pin {
        path: String,
        #[arg(long)]
        dry_run: bool,
    },
    /// Remove a folder's user pin.
    Unpin {
        path: String,
        #[arg(long)]
        dry_run: bool,
    },
    /// Write or update a folder note for an existing folder.
    Adopt {
        path: String,
        #[arg(long)]
        kind: String,
        #[arg(long)]
        why: Option<String>,
        /// Replace an invalid or unreadable folder note.
        #[arg(long)]
        replace: bool,
        #[arg(long)]
        dry_run: bool,
    },
    /// Show, check or change managed folder settings.
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },
    /// Explain each setting and its allowed values.
    Describe,
    /// Create a temporary session folder and print environment assignments.
    Env {
        #[arg(long, value_enum)]
        shell: SessionShell,
        /// Worktree to use for tool paths.
        #[arg(long)]
        repo: Option<String>,
        /// Name to record in the session's folder note.
        #[arg(long)]
        producer: Option<String>,
        /// Process to record instead of this command's parent.
        #[arg(long)]
        pid: Option<u32>,
        #[arg(long)]
        dry_run: bool,
    },
    /// Record the end of a session by id or folder path.
    Close { session: String },
    /// Show which tools are available or change which tools get managed paths.
    Profiles {
        #[command(subcommand)]
        action: ProfileAction,
    },
    /// Show, install, or remove the daily user-level scheduled check.
    Schedule {
        #[command(subcommand)]
        action: ScheduleAction,
    },
    /// Run the daily managed-folders check and write last-report.json.
    RunScheduled,
}

#[derive(Subcommand, Debug)]
enum ScheduleAction {
    /// Show the OS scheduler definition without installing anything.
    Print,
    /// Install Helm's daily user-level scheduled check.
    Install,
    /// Remove only Helm's scheduled check.
    Remove,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum SessionShell {
    Pwsh,
    Bash,
    Zsh,
    Fish,
    Cmd,
    Json,
}

impl From<SessionShell> for ManagedSessionShell {
    fn from(shell: SessionShell) -> Self {
        match shell {
            SessionShell::Pwsh => Self::Pwsh,
            SessionShell::Bash => Self::Bash,
            SessionShell::Zsh => Self::Zsh,
            SessionShell::Fish => Self::Fish,
            SessionShell::Cmd => Self::Cmd,
            SessionShell::Json => Self::Json,
        }
    }
}

#[derive(Subcommand, Debug)]
enum ProfileAction {
    /// Show available tools, including detections and advisory folders for a worktree.
    List {
        #[arg(long)]
        repo: Option<String>,
    },
    /// Apply a tool's paths in new sessions.
    Enable {
        id: String,
        #[arg(long)]
        dry_run: bool,
    },
    /// Stop applying a tool's paths in new sessions.
    Disable {
        id: String,
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Mode {
    Observe,
    Allocate,
}

impl From<Mode> for ManagedRootMode {
    fn from(mode: Mode) -> Self {
        match mode {
            Mode::Observe => Self::Observe,
            Mode::Allocate => Self::Allocate,
        }
    }
}

#[derive(Subcommand, Debug)]
enum ConfigAction {
    /// Show saved and effective settings.
    Show,
    /// Check that the settings files can be used.
    Validate,
    /// Add a managed location. Omit the path to leave it inactive on this machine.
    AddRoot {
        id: String,
        #[arg(long)]
        path: Option<String>,
        #[arg(long, value_enum)]
        mode: Mode,
        #[arg(long)]
        dry_run: bool,
    },
    /// Add a folder and optionally give one type a keep time just at this location.
    AddLocation {
        id: String,
        #[arg(long)]
        path: String,
        #[arg(long, value_enum, default_value = "observe")]
        mode: Mode,
        #[arg(long)]
        kind: Option<String>,
        #[arg(long)]
        retain_days: Option<u32>,
        #[arg(long)]
        dry_run: bool,
    },
    /// Remove a managed location from the report.
    RemoveRoot {
        id: String,
        #[arg(long)]
        dry_run: bool,
    },
    /// Change a setting. Use describe to see the setting IDs.
    Set {
        setting: String,
        value: String,
        #[arg(long)]
        dry_run: bool,
        /// Confirm enabling an automatic unattended cleanup option.
        #[arg(long)]
        yes: bool,
    },
    /// Restore a setting's built-in default.
    Reset {
        setting: String,
        #[arg(long)]
        dry_run: bool,
    },
    /// Add a folder type or set a lifetime for a built-in type.
    AddKind {
        id: String,
        #[arg(long)]
        retain_days: Option<u32>,
        #[arg(long)]
        dry_run: bool,
    },
    /// Remove a custom type or reset a built-in type to its default.
    RemoveKind {
        id: String,
        #[arg(long)]
        dry_run: bool,
    },
    /// Always keep folders with a matching name.
    AddNeverTouch {
        pattern: String,
        /// Apply the protection only on this machine.
        #[arg(long)]
        local: bool,
        #[arg(long)]
        dry_run: bool,
    },
    /// Remove an always-keep pattern from the selected settings file.
    RemoveNeverTouch {
        pattern: String,
        /// Remove the pattern from this machine's settings.
        #[arg(long)]
        local: bool,
        #[arg(long)]
        dry_run: bool,
    },
}

pub fn run(args: ManagedArgs) -> Result<(), CliError> {
    let explicit_config_dir = args.config_dir.clone();
    if let ManagedAction::Schedule { action } = args.command {
        return schedule(action, explicit_config_dir, args.json);
    }
    let store = match args.config_dir {
        Some(dir) => ManagedStore::at(dir),
        None => ManagedStore::open_default().map_err(fail)?,
    };
    let (command, dry_run) = match args.command {
        ManagedAction::Report { root } => {
            let report = store.report(ManagedReportQuery { root }).map_err(fail)?;
            if args.json {
                return print_json(serde_json::to_value(report));
            }
            print_recovery(&report.recovery);
            if report.roots.is_empty() {
                println!("No managed locations. Add one with helm-cli managed config add-root.");
            }
            for root in report.roots {
                println!(
                    "{}  {}",
                    crate::escape_cli_controls(&root.id),
                    root.path.as_deref().map_or_else(
                        || "Inactive on this machine".into(),
                        crate::escape_cli_controls
                    )
                );
                for reason in root.reasons {
                    println!("  {}", crate::escape_cli_controls(&reason));
                }
                for folder in root.folders {
                    let size = match folder.size {
                        helm_api::ManagedSize::Known { bytes } => format!("{bytes} bytes"),
                        helm_api::ManagedSize::Pending => "size pending".into(),
                    };
                    let pins = if folder.pins.is_empty() {
                        ""
                    } else {
                        "  Pinned"
                    };
                    println!(
                        "  {}  {size}  {}{pins}",
                        crate::escape_cli_controls(&folder.path),
                        folder.kind.as_deref().unwrap_or("Unclassified")
                    );
                    if let Some(age) = folder.age_seconds {
                        println!("    Age {age} seconds");
                    }
                    if let Some(producer) = folder.producer {
                        println!("    Created by {}", crate::escape_cli_controls(&producer));
                    }
                    if let Some(session) = folder.session {
                        let session = crate::escape_cli_controls(&session);
                        match folder.ended {
                            Some(ended) => println!("    Session {session} ended at {ended}"),
                            None => println!("    Session {session} is open"),
                        }
                    }
                    if let Some(retention) = folder.retain_until {
                        println!("    Keep until {retention}");
                    }
                    if let Some(reason) = folder.reason {
                        println!("    {}", crate::escape_cli_controls(&reason));
                    }
                    for reason in folder.reasons {
                        println!("    {}", crate::escape_cli_controls(&reason));
                    }
                }
            }
            return Ok(());
        }
        ManagedAction::Apply { plan } => {
            let command = ManagedApplyCommand { plan };
            let open_queue = |queue: &Path| {
                let session = crate::QueueSession::open(Some(queue))
                    .map_err(|error| managed::ManagedError::Quarantine(error.to_string()))?;
                session.ws.engine().cloned().ok_or_else(|| {
                    managed::ManagedError::Quarantine(
                        "The managed queue could not be opened.".into(),
                    )
                })
            };
            #[cfg(feature = "dev-fixtures")]
            let report = store.apply_with_checkpoints(&command, open_queue, abort_managed_apply);
            #[cfg(not(feature = "dev-fixtures"))]
            let report = store.apply(&command, open_queue);
            let report = mutation_result(report, args.json)?;
            let stop_reason = report.stop_reason.clone();
            if args.json {
                print_json(serde_json::to_value(report))?;
            } else {
                print_recovery(&report.recovery);
                for folder in report.folders {
                    match folder.outcome {
                        ManagedApplyOutcome::Quarantined {
                            destination,
                            receipt,
                            ..
                        } => {
                            println!(
                                "Set aside {} at {destination}. Receipt: {receipt}",
                                crate::escape_cli_controls(&folder.path),
                                destination = crate::escape_cli_controls(&destination),
                                receipt = crate::escape_cli_controls(&receipt),
                            );
                        }
                        ManagedApplyOutcome::Skipped { reasons } => {
                            println!(
                                "Skipped {}. {}",
                                crate::escape_cli_controls(&folder.path),
                                crate::escape_cli_controls(&reasons.join(" "))
                            );
                        }
                        ManagedApplyOutcome::Failed { failure } => {
                            println!("Stopped at {}.", crate::escape_cli_controls(&folder.path));
                            if let Some(job) = failure.job {
                                println!("Queue job {job}");
                            }
                            for (label, path) in [
                                ("Destination", failure.destination),
                                ("Staging folder", failure.staging),
                                ("Pending receipt", failure.pending_receipt),
                                ("Receipt", failure.receipt),
                            ] {
                                if let Some(path) = path {
                                    println!("{label} {}", crate::escape_cli_controls(&path));
                                }
                            }
                        }
                    }
                }
                println!(
                    "{} B set aside, {} B freed.",
                    report.quarantined_bytes, report.freed_bytes
                );
                if let Some(queue) = report.queue {
                    if stop_reason.is_none() {
                        println!("Pass this queue folder to helm-cli undo --queue.");
                    } else {
                        println!("Managed queue");
                    }
                    println!("{}", crate::escape_cli_controls(&queue));
                }
                if report.not_attempted > 0 {
                    println!("{} folders still to process.", report.not_attempted);
                }
            }
            if let Some(reason) = stop_reason {
                return Err(fail(crate::escape_cli_controls(&reason)));
            }
            return Ok(());
        }
        ManagedAction::Recover { root } => {
            let report = store
                .recover(root.as_deref())
                .map_err(|error| fail(crate::escape_cli_controls(&error.to_string())))?;
            let needs_attention = report
                .entries
                .iter()
                .any(|entry| entry.status == ManagedRecoveryStatus::NeedsAttention);
            if args.json {
                print_json(serde_json::to_value(report))?;
            } else if report.entries.is_empty() {
                println!("No interrupted apply jobs to recover.");
            } else {
                print_recovery(&report.entries);
            }
            if needs_attention {
                return Err(fail(
                    "Some interrupted apply jobs need attention. Check the recovery report.",
                ));
            }
            return Ok(());
        }
        ManagedAction::Restore { receipt } => {
            let report =
                mutation_result(store.restore(&ManagedRestoreCommand { receipt }), args.json)?;
            if args.json {
                return print_json(serde_json::to_value(report));
            }
            print_recovery(&report.recovery);
            println!(
                "Restored {}.",
                crate::escape_cli_controls(&report.restored.to_string_lossy())
            );
            if let Some(warning) = report.warning {
                println!("{}", crate::escape_cli_controls(&warning));
            }
            if let Some(receipt) = report.receipt_remaining {
                println!(
                    "Receipt remains at {}.",
                    crate::escape_cli_controls(&receipt.to_string_lossy())
                );
            }
            return Ok(());
        }
        ManagedAction::Purge { root, yes, trash } => {
            let mode = if yes {
                ManagedPurgeMode::Delete
            } else if trash {
                ManagedPurgeMode::Trash
            } else {
                ManagedPurgeMode::Preview
            };
            let report = store
                .purge(
                    &ManagedPurgeCommand { root, mode },
                    &helm_platform::trash::OsTrash::new(),
                )
                .map_err(|error| fail(crate::escape_cli_controls(&error.to_string())))?;
            let failed = report
                .folders
                .iter()
                .any(|row| row.status == ManagedPurgeStatus::Failed);
            if args.json {
                print_json(serde_json::to_value(report))?;
            } else {
                print_recovery(&report.recovery);
                for issue in report.issues {
                    println!("{}", crate::escape_cli_controls(&issue));
                }
                for row in report.folders {
                    let status = match row.status {
                        ManagedPurgeStatus::Eligible => "Eligible",
                        ManagedPurgeStatus::Skipped => "Skipped",
                        ManagedPurgeStatus::Deleted => "Deleted",
                        ManagedPurgeStatus::Trashed => "Moved to trash",
                        ManagedPurgeStatus::Failed => "Purge failed for",
                    };
                    let path = row.folder.as_deref().unwrap_or(&row.receipt);
                    println!(
                        "{status} {}.",
                        crate::escape_cli_controls(&path.to_string_lossy())
                    );
                    if let Some(reason) = row.reason {
                        println!("  {}", crate::escape_cli_controls(&reason));
                    }
                    if let Some(path) = row.recovery {
                        println!(
                            "  Check {}.",
                            crate::escape_cli_controls(&path.to_string_lossy())
                        );
                    }
                    if row.status == ManagedPurgeStatus::Failed {
                        println!(
                            "  Receipt {}.",
                            crate::escape_cli_controls(&row.receipt.to_string_lossy())
                        );
                    }
                }
                println!(
                    "{} B eligible, {} logical regular-file bytes removed, {} B sent to trash.",
                    report.eligible_bytes, report.freed_bytes, report.trashed_bytes
                );
                if mode == ManagedPurgeMode::Preview && report.eligible_bytes > 0 {
                    println!(
                        "Use --yes to permanently delete or --trash to move to the system trash."
                    );
                }
                if report.trashed_bytes > 0 {
                    println!("Empty the system trash to reclaim space.");
                }
            }
            if failed {
                return Err(fail(
                    "Some folders could not be purged. Check the report for their locations.",
                ));
            }
            return Ok(());
        }
        ManagedAction::Plan { root, out } => {
            let plan = store
                .query_plan(ManagedPlanQuery { root }, out.as_deref())
                .map_err(fail)?;
            if args.json {
                println!("{}", serde_json::to_string_pretty(&plan).map_err(fail)?);
            } else {
                print_plan(plan, out.as_deref());
            }
            return Ok(());
        }
        ManagedAction::Describe => return print_json(serde_json::to_value(managed::settings())),
        ManagedAction::Config { action } => return config(&store, action, args.json),
        ManagedAction::Profiles { action } => return profiles(&store, action, args.json),
        ManagedAction::Schedule { .. } => unreachable!("handled before opening ManagedStore"),
        ManagedAction::RunScheduled => {
            let open_queue = |queue: &Path| {
                let session = crate::QueueSession::open(Some(queue))
                    .map_err(|error| managed::ManagedError::Quarantine(error.to_string()))?;
                session.ws.engine().cloned().ok_or_else(|| {
                    managed::ManagedError::Quarantine(
                        "The managed queue could not be opened.".into(),
                    )
                })
            };
            let report = store
                .run_scheduled(open_queue, &helm_platform::trash::OsTrash::new())
                .map_err(fail)?;
            if args.json {
                return print_json(serde_json::to_value(report));
            }
            let ready_size = crate::format_binary_bytes(report.ready_to_quarantine_bytes, false);
            println!(
                "{} folders ready to quarantine ({ready_size}). {} quarantined, {} purged.",
                report.ready_to_quarantine_count, report.quarantined_count, report.purged_count
            );
            for skipped in &report.open_sessions_skipped {
                println!(
                    "Open session kept: {} ({})",
                    crate::escape_cli_controls(&skipped.path),
                    crate::escape_cli_controls(&skipped.reason)
                );
            }
            for warning in &report.low_free_space {
                let free = crate::format_binary_bytes(warning.free_bytes, false);
                let threshold = crate::format_binary_bytes(warning.threshold_bytes, false);
                println!(
                    "Low disk space in {}: {free} free (warning below {threshold}).",
                    crate::escape_cli_controls(&warning.root)
                );
            }
            for issue in &report.issues {
                println!("Issue: {}", crate::escape_cli_controls(issue));
            }
            return Ok(());
        }
        ManagedAction::Env {
            shell,
            repo,
            producer,
            pid,
            dry_run,
        } => (
            ManagedFolderCommand::Env {
                shell: if args.json {
                    ManagedSessionShell::Json
                } else {
                    shell.into()
                },
                repo,
                producer,
                pid,
            },
            dry_run,
        ),
        ManagedAction::Close { session } => (ManagedFolderCommand::Close { session }, false),
        ManagedAction::New {
            kind,
            why,
            root,
            name,
            dry_run,
        } => (
            ManagedFolderCommand::New {
                kind,
                why,
                root,
                name,
            },
            dry_run,
        ),
        ManagedAction::Pin { path, dry_run } => (ManagedFolderCommand::Pin { path }, dry_run),
        ManagedAction::Unpin { path, dry_run } => (ManagedFolderCommand::Unpin { path }, dry_run),
        ManagedAction::Adopt {
            path,
            kind,
            why,
            replace,
            dry_run,
        } => (
            ManagedFolderCommand::Adopt {
                path,
                kind,
                why,
                replace,
            },
            dry_run,
        ),
    };
    let action = store.command(command, dry_run).map_err(fail)?;
    if let managed::ActionResult::Session {
        output,
        script: Some(script),
    } = &action
    {
        for skipped in &output.skipped {
            eprintln!(
                "Skipped {}. {}",
                crate::escape_cli_controls(&skipped.profile),
                crate::escape_cli_controls(&skipped.reason)
            );
        }
        print!("{script}");
        return Ok(());
    }
    if !args.json && !dry_run {
        if let managed::ActionResult::Folder(folder) = &action {
            println!("{}", folder.path);
            return Ok(());
        }
    }
    println!("{}", serde_json::to_string_pretty(&action).map_err(fail)?);
    Ok(())
}

fn print_plan(mut plan: ManagedPlan, output: Option<&Path>) {
    let mut set_aside = 0;
    let mut keep = 0;
    let mut report_only = 0;
    let mut bytes = 0u64;
    for folder in &plan.folders {
        match folder.verdict {
            ManagedVerdict::Quarantine => {
                set_aside += 1;
                bytes = bytes.saturating_add(folder.bytes.unwrap_or_default());
            }
            ManagedVerdict::Keep => keep += 1,
            ManagedVerdict::ReportOnly => report_only += 1,
        }
    }
    let size = crate::format_binary_bytes(bytes, false);
    println!(
        "{set_aside} to set aside, {keep} to keep, {report_only} report only. \
         {size} expected to free."
    );
    plan.folders
        .sort_by_key(|folder| folder.verdict != ManagedVerdict::Quarantine);
    for folder in plan.folders {
        let verdict = match folder.verdict {
            ManagedVerdict::Quarantine => "Set aside",
            ManagedVerdict::Keep => "Keep",
            ManagedVerdict::ReportOnly => "Report only",
        };
        println!(
            "  {}  {verdict}  {}",
            crate::escape_cli_controls(&folder.path),
            crate::escape_cli_controls(&folder.reasons.join(" "))
        );
    }
    println!("No managed folders were changed.");
    if let Some(output) = output {
        println!(
            "Saved the plan to {}. It expires at {}.",
            crate::escape_cli_controls(&output.to_string_lossy()),
            plan.expires
        );
    }
}

fn profiles(store: &ManagedStore, action: ProfileAction, json: bool) -> Result<(), CliError> {
    let (id, active, dry_run) = match action {
        ProfileAction::List { repo } => {
            let profiles = store.profiles(repo.as_deref()).map_err(fail)?;
            if json {
                return print_json(serde_json::to_value(profiles));
            }
            for profile in profiles {
                let state = if profile.active {
                    "enabled"
                } else {
                    "disabled"
                };
                let detected = if profile.detected { ", detected" } else { "" };
                let source = match profile.source {
                    helm_api::ManagedProfileSource::Bundled => "bundled",
                    helm_api::ManagedProfileSource::User => "user",
                };
                println!(
                    "{} ({source}, {state}{detected})  {}",
                    profile.id,
                    crate::escape_cli_controls(&profile.description)
                );
                for label in profile.advisory_folders {
                    let exists = if label.exists { "exists" } else { "absent" };
                    println!(
                        "  Advisory  {}  {} ({exists})",
                        crate::escape_cli_controls(&label.path),
                        label.kind
                    );
                }
            }
            return Ok(());
        }
        ProfileAction::Enable { id, dry_run } => (id, true, dry_run),
        ProfileAction::Disable { id, dry_run } => (id, false, dry_run),
    };
    let change = store
        .edit_config(ManagedConfigEdit::SetProfile { id, active }, dry_run)
        .map_err(fail)?;
    print_json(serde_json::to_value(change))
}

fn config(store: &ManagedStore, action: ConfigAction, json: bool) -> Result<(), CliError> {
    let (edit, dry_run) = match action {
        ConfigAction::Show => {
            let view = store.config().map_err(fail)?;
            let schedule = store.schedule_state();
            return print_json(Ok(serde_json::json!({
                "documents": view.documents,
                "effective": view.effective,
                "schedule": schedule,
            })));
        }
        ConfigAction::Validate => {
            store.config().map_err(fail)?;
            if json {
                println!("{{\"valid\":true}}");
            } else {
                println!("Managed folder settings are valid.");
            }
            return Ok(());
        }
        ConfigAction::AddRoot {
            id,
            path,
            mode,
            dry_run,
        } => (
            ManagedConfigEdit::AddRoot {
                id,
                path,
                mode: mode.into(),
            },
            dry_run,
        ),
        ConfigAction::AddLocation {
            id,
            path,
            mode,
            kind,
            retain_days,
            dry_run,
        } => (
            ManagedConfigEdit::AddLocation {
                draft: ManagedLocationDraft {
                    id,
                    path,
                    mode: mode.into(),
                    kind,
                    retain_days,
                },
            },
            dry_run,
        ),
        ConfigAction::RemoveRoot { id, dry_run } => (ManagedConfigEdit::RemoveRoot { id }, dry_run),
        ConfigAction::Set {
            setting,
            value,
            dry_run,
            yes,
        } => {
            if setting == "schedule.daily" {
                return Err(fail(
                    "Manage the daily check with `helm-cli managed schedule install` or `helm-cli managed schedule remove` (use `print` to preview without installing).",
                ));
            }
            if !dry_run && !yes {
                if let Some(warning) = automatic_option_confirmation(store, &setting, &value) {
                    // Validate first so missing roots or unset quarantine_days report their real fix.
                    store
                        .edit_config(
                            ManagedConfigEdit::Set {
                                setting: setting.clone(),
                                value: value.clone(),
                            },
                            true,
                        )
                        .map_err(fail)?;
                    return Err(fail(warning));
                }
            }
            (ManagedConfigEdit::Set { setting, value }, dry_run)
        }
        ConfigAction::Reset { setting, dry_run } => (ManagedConfigEdit::Reset { setting }, dry_run),
        ConfigAction::AddKind {
            id,
            retain_days,
            dry_run,
        } => (ManagedConfigEdit::AddKind { id, retain_days }, dry_run),
        ConfigAction::RemoveKind { id, dry_run } => (ManagedConfigEdit::RemoveKind { id }, dry_run),
        ConfigAction::AddNeverTouch {
            pattern,
            local,
            dry_run,
        } => {
            let change = store
                .edit_never_touch(NeverTouchEdit::Add { pattern, local }, dry_run)
                .map_err(fail)?;
            return print_json(serde_json::to_value(change));
        }
        ConfigAction::RemoveNeverTouch {
            pattern,
            local,
            dry_run,
        } => {
            let change = store
                .edit_never_touch(NeverTouchEdit::Remove { pattern, local }, dry_run)
                .map_err(fail)?;
            return print_json(serde_json::to_value(change));
        }
    };
    print_json(serde_json::to_value(
        store.edit_config(edit, dry_run).map_err(fail)?,
    ))
}

fn automatic_option_confirmation(
    store: &ManagedStore,
    setting: &str,
    value: &str,
) -> Option<String> {
    let enabling = matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "true" | "on" | "yes"
    );
    if !enabling {
        return None;
    }
    let parts: Vec<_> = setting.split('.').collect();
    let [_, root_id, field] = parts.as_slice() else {
        return None;
    };
    if parts[0] != "root" {
        return None;
    }
    let desc_id = match *field {
        "auto_quarantine" => "root.<id>.auto_quarantine",
        "auto_purge" => "root.<id>.auto_purge",
        _ => return None,
    };
    let consequence = managed::settings()
        .into_iter()
        .find(|item| item.id == desc_id)
        .and_then(|item| item.risk_note)
        .unwrap_or("This enables automatic unattended cleanup during the daily check.");
    let days_note = if *field == "auto_purge" {
        store
            .config()
            .ok()
            .and_then(|view| {
                view.effective
                    .roots
                    .into_iter()
                    .find(|root| root.id == *root_id)
                    .and_then(|root| root.quarantine_days)
            })
            .map(|days| format!(" (quarantine keep period: {days} days)"))
            .unwrap_or_default()
    } else {
        String::new()
    };
    Some(format!(
        "Confirmation required for {root_id}{days_note}: {consequence} Re-run with --yes to confirm, or --dry-run to preview."
    ))
}

fn schedule(
    action: ScheduleAction,
    config_dir: Option<PathBuf>,
    json: bool,
) -> Result<(), CliError> {
    use helm_platform::scheduler::{OsTaskScheduler, ScheduleSpec, TaskScheduler};

    let scheduler = OsTaskScheduler::current().map_err(fail)?;
    let resolve_spec = || -> Result<ScheduleSpec, CliError> {
        let executable = helm_platform::scheduler::resolve_cli_executable().map_err(fail)?;
        let config_dir = match config_dir {
            Some(dir) if dir.is_absolute() => Some(dir),
            Some(dir) => Some(std::env::current_dir().map_err(fail)?.join(dir)),
            None => None,
        };
        Ok(ScheduleSpec::daily(executable, config_dir))
    };

    match action {
        ScheduleAction::Print => {
            let definition = scheduler.render(&resolve_spec()?).map_err(fail)?;
            if json {
                return print_json(serde_json::to_value(definition));
            }
            println!("Scheduler: {}", definition.backend.label());
            println!(
                "Task: {}",
                crate::escape_cli_controls(&definition.task_name)
            );
            println!(
                "Overlap protection: {}",
                crate::escape_cli_controls(&definition.overlap_policy)
            );
            for path in &definition.target_paths {
                println!(
                    "Target: {}",
                    crate::escape_cli_controls(&path.to_string_lossy())
                );
            }
            println!();
            print!("{}", definition.definition);
            if !definition.definition.ends_with('\n') {
                println!();
            }
            println!("Nothing was installed.");
            Ok(())
        }
        ScheduleAction::Install => {
            let outcome = scheduler.install(&resolve_spec()?).map_err(fail)?;
            if json {
                return print_json(serde_json::to_value(outcome));
            }
            println!(
                "Installed {} using {}.",
                crate::escape_cli_controls(&outcome.task_name),
                outcome.backend.label()
            );
            Ok(())
        }
        ScheduleAction::Remove => {
            let outcome = scheduler.remove().map_err(fail)?;
            if json {
                return print_json(serde_json::to_value(outcome));
            }
            if outcome.removed {
                println!(
                    "Removed {} from {}.",
                    crate::escape_cli_controls(&outcome.task_name),
                    outcome.backend.label()
                );
            } else {
                println!(
                    "{} was not installed in {}.",
                    crate::escape_cli_controls(&outcome.task_name),
                    outcome.backend.label()
                );
            }
            Ok(())
        }
    }
}

fn print_json(value: Result<serde_json::Value, serde_json::Error>) -> Result<(), CliError> {
    let value = value.map_err(fail)?;
    println!("{}", serde_json::to_string_pretty(&value).map_err(fail)?);
    Ok(())
}

fn fail(error: impl std::fmt::Display) -> CliError {
    CliError::Msg(crate::escape_cli_controls(&error.to_string()))
}
