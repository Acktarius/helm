//! Foreground archive jobs through the core's explicit-path submission API.

use std::path::PathBuf;

use clap::Args;
use helm_api::{ArchiveTestFailureKind, ArchiveTestSummary, ConflictPolicy, JobSubmission};

use crate::{
    escape_cli_controls, queued_line, transfer_cli::error_output, wire_path, wire_paths,
    CliConflictPolicy, CliError, QueueSession,
};

#[derive(Debug, Args)]
pub struct ArchiveArgs {
    /// Archives to process.
    #[arg(required = true, value_name = "ARCHIVE")]
    paths: Vec<PathBuf>,
    /// Keep job history in this existing directory. Required to undo in a later invocation.
    #[arg(long, value_name = "DIR")]
    queue: Option<PathBuf>,
    /// Print the job result as JSON.
    #[arg(long)]
    json: bool,
}

#[derive(Debug, Args)]
pub struct UnpackArgs {
    #[command(flatten)]
    archives: ArchiveArgs,
    /// Extract into this existing directory.
    #[arg(long, value_name = "DIR")]
    dest: PathBuf,
    /// Extract each archive into its own subdirectory.
    #[arg(long)]
    each_subdir: bool,
    /// Extract files without their containing directories.
    #[arg(long, visible_alias = "no-preserve-paths")]
    flat: bool,
    /// Extract only members matching this wildcard.
    #[arg(long, value_name = "GLOB")]
    filter: Option<String>,
    /// What to do when a destination already exists.
    #[arg(long, value_enum, default_value_t = CliConflictPolicy::Fail)]
    on_conflict: CliConflictPolicy,
}

pub(super) fn unpack(args: UnpackArgs) -> Result<(), CliError> {
    let submission = JobSubmission::Unpack {
        sources: wire_paths(&args.archives.paths)?,
        destination: wire_path(&args.dest)?,
        each_to_separate_subdir: args.each_subdir,
        preserve_paths: !args.flat,
        filter: args.filter,
    };
    run_job(args.archives, submission, args.on_conflict.into())
}

pub(super) fn test_archives(args: ArchiveArgs) -> Result<(), CliError> {
    let submission = JobSubmission::TestArchive {
        sources: wire_paths(&args.paths)?,
    };
    run_job(args, submission, ConflictPolicy::Fail)
}

fn run_job(
    args: ArchiveArgs,
    submission: JobSubmission,
    conflict: ConflictPolicy,
) -> Result<(), CliError> {
    let testing = matches!(submission, JobSubmission::TestArchive { .. });
    let mut session = QueueSession::open(args.queue.as_deref())?;
    let events = session.ws.subscribe();
    let id = session
        .submit(submission, conflict)
        .map_err(|error| error_output(error, args.json))?;
    let outcome = session.settle_with_events(id, events, true);
    if testing {
        let report = session
            .detail(id)?
            .archive_test
            .ok_or_else(|| CliError::Msg(format!("{id} did not return an archive test report")))?;
        print_test_report(&report, args.json)?;
    } else if args.json {
        print!("{}", session.job_summary_json(id)?);
    } else if outcome.is_ok() {
        print!("{}", queued_line(id, true));
    }
    outcome
}

fn print_test_report(summary: &ArchiveTestSummary, json: bool) -> Result<(), CliError> {
    if json {
        let report = serde_json::to_string(summary)
            .map_err(|error| CliError::Msg(format!("encode archive test report: {error}")))?;
        println!("{report}");
        return Ok(());
    }
    let failures = summary.failures.len() as u64 + summary.overflow;
    println!(
        "Checked {} member(s), {} passed, {failures} failure(s)",
        summary.checked, summary.ok
    );
    for item in &summary.failures {
        let archive = escape_cli_controls(&item.archive);
        let reason = failure_text(&item.failure);
        if let Some(member) = &item.member {
            println!("  {archive} / {}: {reason}", escape_cli_controls(member));
        } else {
            println!("  {archive}: {reason}");
        }
    }
    if summary.overflow > 0 {
        println!("  … and {} more", summary.overflow);
    }
    Ok(())
}

fn failure_text(failure: &ArchiveTestFailureKind) -> String {
    match failure {
        ArchiveTestFailureKind::Corrupt(reason) => {
            format!("Corrupt: {}", escape_cli_controls(reason))
        }
        ArchiveTestFailureKind::Encrypted => "Encrypted".to_owned(),
        ArchiveTestFailureKind::Unsupported(reason) => {
            format!("Unsupported: {}", escape_cli_controls(reason))
        }
        ArchiveTestFailureKind::Unreadable(reason) => {
            format!("Unreadable: {}", escape_cli_controls(reason))
        }
    }
}
