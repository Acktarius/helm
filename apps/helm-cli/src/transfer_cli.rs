use std::path::PathBuf;

use clap::{Args, Subcommand};
use helm_api::{ApiError, Command, ConflictPolicy, JobId, JobSubmission, Query, QueryResult};
use helm_api::{TransferFilter, TransferOperation, TransferOptions};
use serde_json::json;

use crate::{
    queued_line, settings_store_from_flag, split_destination, wire_path, wire_paths, CliError,
    QueueOptions, QueueSession,
};

#[derive(Debug, Args)]
pub struct TransferArgs {
    /// Transfer filter text. For example, "*.txt | *.bak node_modules/".
    #[arg(long, conflicts_with_all = ["include", "exclude_files", "exclude_folders", "match_case"])]
    filter: Option<String>,
    /// Copy files matching these semicolon-separated basename patterns.
    #[arg(long, value_delimiter = ';')]
    include: Vec<String>,
    /// Skip files matching these semicolon-separated basename patterns.
    #[arg(long, value_delimiter = ';')]
    exclude_files: Vec<String>,
    /// Skip folders matching these semicolon-separated basename patterns.
    #[arg(long, value_delimiter = ';')]
    exclude_folders: Vec<String>,
    /// Match the exact case of names in the pattern lists.
    #[arg(long)]
    match_case: bool,
    /// Read each copied file back and compare it before publishing.
    #[arg(long, conflicts_with = "no_verify")]
    verify: bool,
    /// Skip verification even if it is enabled in settings.
    #[arg(long)]
    no_verify: bool,
    /// Cap this job in bytes/s (K, M and G use powers of 1024), or use off.
    #[arg(long, value_name = "RATE")]
    speed_limit: Option<String>,
    /// Settings file to read for saved transfer defaults.
    #[arg(long, value_name = "PATH", env = "HELM_SETTINGS_FILE")]
    settings_store: Option<PathBuf>,
    /// Print a JSON summary and typed refusals.
    #[arg(long)]
    json: bool,
}

impl TransferArgs {
    fn options(self, session: &mut QueueSession) -> Result<TransferOptions, CliError> {
        let filter = if let Some(text) = self.filter {
            let QueryResult::TransferFilter(filter) = session.ask(Query::ParseTransferFilter {
                text,
                match_case: false,
            })?
            else {
                unreachable!("ParseTransferFilter returns a TransferFilter")
            };
            Some(filter)
        } else if self.include.is_empty()
            && self.exclude_files.is_empty()
            && self.exclude_folders.is_empty()
            && !self.match_case
        {
            None
        } else {
            Some(TransferFilter {
                include: self.include,
                exclude_files: self.exclude_files,
                exclude_folders: self.exclude_folders,
                match_case: self.match_case,
            })
        };
        Ok(TransferOptions {
            filter,
            verify: self
                .verify
                .then_some(true)
                .or(self.no_verify.then_some(false)),
            speed_limit: self
                .speed_limit
                .as_deref()
                .map(parse_speed_limit)
                .transpose()?
                .flatten(),
        })
    }
}

/// A binary-suffix byte rate shared by the submission, job and settings CLI.
pub(super) fn parse_speed_limit(value: &str) -> Result<Option<u64>, CliError> {
    let value = value.trim();
    if value.eq_ignore_ascii_case("off") {
        return Ok(None);
    }
    let (number, unit) = match value.as_bytes().last() {
        Some(b'K' | b'k') => (&value[..value.len() - 1], 1024),
        Some(b'M' | b'm') => (&value[..value.len() - 1], 1024 * 1024),
        Some(b'G' | b'g') => (&value[..value.len() - 1], 1024 * 1024 * 1024),
        _ => (value, 1),
    };
    number
        .parse::<u64>()
        .ok()
        .and_then(|number| number.checked_mul(unit))
        .map(Some)
        .ok_or_else(|| {
            CliError::Msg(format!(
                "invalid speed limit '{value}'. Use bytes per second (optional K, M or G), or off"
            ))
        })
}

pub(super) fn run(
    paths: &[PathBuf],
    conflict: ConflictPolicy,
    queue: QueueOptions<'_>,
    mut args: TransferArgs,
    operation: TransferOperation,
) -> Result<(), CliError> {
    let json = args.json;
    let settings = settings_store_from_flag(args.settings_store.take())?;
    let (sources, destination) = split_destination(paths)?;
    let mut session = QueueSession::open_inner(queue.location, None, Some(&settings))?;
    let options = args
        .options(&mut session)
        .map_err(|error| error_output(error, json))?;
    let sources = wire_paths(sources)?;
    let destination = wire_path(destination)?;
    let submission = match operation {
        TransferOperation::Copy => JobSubmission::Copy {
            sources,
            destination,
            options,
        },
        TransferOperation::Move => JobSubmission::Move {
            sources,
            destination,
            options,
        },
    };
    let wait = queue.waits();
    let events = wait.then(|| session.ws.subscribe());
    let id = session
        .submit(submission, conflict)
        .map_err(|error| error_output(error, json))?;
    let outcome = match events {
        Some(events) => session.settle_with_events(id, events, true),
        None => Ok(()),
    };
    if json {
        print!("{}", session.job_summary_json(id)?);
    } else if outcome.is_ok() {
        print!("{}", queued_line(id, wait));
    }
    outcome
}

#[derive(Debug, Subcommand)]
pub enum JobsAction {
    /// Set the limit on an unfinished transfer in the queue.
    SpeedLimit {
        job: u64,
        /// Bytes/s with optional K, M or G suffix, or off.
        rate: String,
        #[arg(long, value_name = "DIR")]
        queue: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    /// List a bounded page of the job's failures.
    Errors {
        job: u64,
        #[arg(long, value_name = "DIR")]
        queue: PathBuf,
        #[arg(long, default_value_t = 0)]
        offset: u64,
        #[arg(long, default_value_t = 20)]
        len: u32,
        #[arg(long)]
        json: bool,
    },
}

pub(super) fn jobs(action: JobsAction) -> Result<(), CliError> {
    match action {
        JobsAction::SpeedLimit {
            job,
            rate,
            queue,
            json,
        } => {
            let job = JobId::new(job);
            let limit = parse_speed_limit(&rate).map_err(|error| error_output(error, json))?;
            let settings = settings_store_from_flag(None)?;
            let mut session = QueueSession::open_inner(queue.as_deref(), None, Some(&settings))?;
            session
                .send(Command::SetJobSpeedLimit { job, limit })
                .map_err(|error| error_output(error, json))?;
            let limits = session
                .detail(job)
                .map_err(|error| error_output(error, json))?;
            if json {
                println!(
                    "{}",
                    json!({
                        "job_id": job.get(),
                        "job_speed_limit": limits.job_speed_limit,
                        "global_speed_limit": limits.global_speed_limit,
                        "effective_speed_limit": limits.effective_speed_limit,
                    })
                );
            } else {
                let rate = limits
                    .job_speed_limit
                    .map_or_else(|| "off".to_owned(), |rate| format!("{rate} B/s"));
                println!("{job} speed limit: {rate}");
            }
        }
        JobsAction::Errors {
            job,
            queue,
            offset,
            len,
            json,
        } => {
            let window = QueueSession::open(Some(&queue))?
                .errors(JobId::new(job), offset, len)
                .map_err(|error| error_output(error, json))?;
            if json {
                println!(
                    "{}",
                    serde_json::to_string(&window)
                        .map_err(|error| CliError::Msg(error.to_string()))?
                );
            } else {
                for error in window.errors {
                    let kind = error
                        .kind
                        .map_or_else(String::new, |kind| format!(" ({kind:?})"));
                    println!("{}{}: {}", error.path.as_str(), kind, error.reason);
                }
            }
        }
    }
    Ok(())
}

fn error_output(error: CliError, json: bool) -> CliError {
    match error {
        CliError::Api(error) if json => CliError::api_output(
            ApiError {
                kind: error.kind,
                target: error.target,
                reason: error.reason,
                action: error.action,
            },
            true,
        ),
        error => error,
    }
}
