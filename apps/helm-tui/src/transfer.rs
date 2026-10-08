//! Presentation of core-owned transfer facts, with no local clock or rate sampler.

use helm_api::{
    ElapsedTime, FileOutcomeRow, JobInfo, Observation, RouteSummary, WorkTotal, WorkUnit,
};

pub(crate) fn amount(value: WorkTotal) -> String {
    match value {
        WorkTotal::Known(value) => value.to_string(),
        WorkTotal::Unknown => "unknown".into(),
    }
}

fn progress(done: WorkTotal, total: WorkTotal, unit: &str) -> String {
    let percentage = match (done, total) {
        (WorkTotal::Known(done), WorkTotal::Known(total)) if total > 0 => format!(
            " ({}%)",
            (u128::from(done) * 100 / u128::from(total)).min(100)
        ),
        _ => String::new(),
    };
    format!("{} / {} {unit}{percentage}", amount(done), amount(total))
}

pub(crate) fn overview(job: &JobInfo, observation: &Observation) -> Vec<String> {
    let unit = match observation.unit {
        WorkUnit::Bytes => "bytes",
        WorkUnit::Items => "items",
    };
    let done = match observation.unit {
        WorkUnit::Bytes => job.progress.bytes_done,
        WorkUnit::Items => job.progress.items_done,
    };
    let mut lines = vec![
        format!("{} [{:?}], {:?}", job.verb, job.state, observation.phase),
        format!(
            "Overall: {}",
            progress(WorkTotal::Known(done), observation.total, unit)
        ),
        observation.current_item.as_ref().map_or_else(
            || "Current file: unavailable".into(),
            |item| {
                format!(
                    "Current file: {}\nPath: {}",
                    progress(item.transferred, item.total, "bytes"),
                    crate::presentation::escape(item.path.as_str())
                )
            },
        ),
    ];
    if !job.state.is_terminal() && observation.phase == helm_api::Phase::Transferring {
        if let Some(waiting) = observation.waiting {
            lines.insert(
                1,
                format!(
                    "Provider retry #{}: {:?}, generation {}\nNext retry: {}",
                    waiting.attempt_id,
                    waiting.stage,
                    waiting.generation,
                    waiting
                        .next_retry_in_ms
                        .map_or_else(|| "unknown".into(), |ms| format!("{ms} ms")),
                ),
            );
        }
    }
    match &observation.route {
        RouteSummary::Transfer {
            sources,
            destination,
        } => {
            lines.push(format!(
                "Sources: {}\nSource: {}\nDestination: {}",
                sources.count,
                crate::presentation::escape(sources.representative.as_str()),
                crate::presentation::escape(destination.as_str())
            ));
        }
        RouteSummary::Rename { from, to } => lines.push(format!(
            "Source: {}\nDestination: {}",
            crate::presentation::escape(from.as_str()),
            crate::presentation::escape(to.as_str())
        )),
        RouteSummary::MultiRename {
            pairs,
            representative_to,
        } => lines.push(format!(
            "Pairs: {}\nSource: {}\nDestination: {}",
            pairs.count,
            crate::presentation::escape(pairs.representative.as_str()),
            crate::presentation::escape(representative_to.as_str())
        )),
        RouteSummary::Remove { targets } => lines.push(format!(
            "Targets: {}\nTarget: {}",
            targets.count,
            crate::presentation::escape(targets.representative.as_str())
        )),
        RouteSummary::Create { path } => lines.push(format!(
            "Target: {}",
            crate::presentation::escape(path.as_str())
        )),
        RouteSummary::Undo { source_job } => lines.push(format!("Undo source job: {source_job}")),
    }
    let files = observation.file_outcomes;
    lines.push(if files.split_known {
        format!(
            "Files: {} succeeded, {} skipped, {} failed, {} pending",
            files.succeeded, files.skipped, files.failed, files.pending
        )
    } else {
        format!("Files: split unavailable, {} pending", files.pending)
    });
    lines.push(match observation.timing.elapsed {
        ElapsedTime::KnownMs(ms) => format!("Elapsed: {ms} ms"),
        ElapsedTime::Unavailable => "Elapsed: unavailable".into(),
    });
    lines.push(observation.timing.rate_bytes_per_sec.map_or_else(
        || "Rate: unknown".into(),
        |rate| format!("Rate: {rate} bytes/s"),
    ));
    lines.push(observation.timing.eta_ms.map_or_else(
        || "ETA: unknown".into(),
        |ms| format!("ETA: approximately {ms} ms"),
    ));
    if job.state.is_terminal() {
        lines.push(job.finish_time.map_or_else(
            || "Finished: unavailable".into(),
            |time| format!("Finished: {time} Unix ms"),
        ));
    }
    lines
}

pub(crate) fn file_row(index: u64, row: &FileOutcomeRow) -> String {
    match row {
        FileOutcomeRow::Pending { path, total } => format!(
            "{} Pending | total {} bytes | {}",
            index + 1,
            amount(*total),
            path.as_str()
        ),
        FileOutcomeRow::Settled {
            path,
            result,
            transferred,
            total,
        } => format!(
            "{} Settled {result:?} | {} / {} bytes | {}",
            index + 1,
            amount(*transferred),
            amount(*total),
            path.as_str()
        ),
        FileOutcomeRow::Expired => format!("{} Expired: detail unavailable", index + 1),
    }
}
