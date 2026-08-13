use helm_api::{JobInfo, JobState};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum QueueKind {
    Unavailable,
    Waiting,
    Failure,
    Active,
    Idle,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct QueueSummary {
    pub kind: QueueKind,
    pub text: String,
}

pub(crate) fn aggregate_queue(
    writes_available: bool,
    queue_error: Option<&str>,
    jobs: &[JobInfo],
) -> QueueSummary {
    if !writes_available {
        let reason = queue_error.unwrap_or("writes unavailable");
        return summary(QueueKind::Unavailable, format!("[UNAVAILABLE] {reason}"));
    }

    let waiting = jobs
        .iter()
        .filter(|job| job.state == JobState::AwaitingDecision)
        .count();
    if waiting > 0 {
        return summary(
            QueueKind::Waiting,
            format!("[WAITING] {waiting} job(s) need a decision"),
        );
    }

    let failures = jobs
        .iter()
        .filter(|job| {
            job.state == JobState::Failed
                || (job.state == JobState::CompletedWithErrors && job.failure_count > 0)
        })
        .count();
    if failures > 0 {
        return summary(
            QueueKind::Failure,
            format!("[FAILED] {failures} job(s) with failures"),
        );
    }

    let active: Vec<&JobInfo> = jobs
        .iter()
        .filter(|job| {
            !job.state.is_terminal()
                && (matches!(
                    job.state,
                    JobState::Queued | JobState::Running | JobState::Paused
                ) || job.awaiting_resume)
        })
        .collect();
    if active.is_empty() {
        return summary(QueueKind::Idle, "[IDLE] Queue is clear".to_string());
    }

    let has_complete_byte_totals = active.iter().all(|job| job.progress.bytes_total > 0);
    let bytes_total = active.iter().fold(0_u64, |total, job| {
        total.saturating_add(job.progress.bytes_total)
    });
    if has_complete_byte_totals {
        let bytes_done = active.iter().fold(0_u64, |done, job| {
            done.saturating_add(job.progress.bytes_done)
        });
        let percent =
            u128::from(bytes_done.min(bytes_total)).saturating_mul(100) / u128::from(bytes_total);
        return summary(
            QueueKind::Active,
            format!("[ACTIVE] {percent}% — {} job(s)", active.len()),
        );
    }

    let has_complete_item_totals = active.iter().all(|job| job.progress.items_total > 0);
    let items_total = active.iter().fold(0_u64, |total, job| {
        total.saturating_add(job.progress.items_total)
    });
    if has_complete_item_totals {
        let items_done = active.iter().fold(0_u64, |done, job| {
            done.saturating_add(job.progress.items_done)
        });
        return summary(
            QueueKind::Active,
            format!(
                "[ACTIVE] {}/{} items — {} job(s)",
                items_done.min(items_total),
                items_total,
                active.len()
            ),
        );
    }

    summary(
        QueueKind::Active,
        format!("[ACTIVE] working — {} job(s)", active.len()),
    )
}

fn summary(kind: QueueKind, text: String) -> QueueSummary {
    QueueSummary { kind, text }
}

#[cfg(test)]
mod tests {
    use helm_api::{JobId, JobInfo, JobProgress, JobState};

    use super::{aggregate_queue, QueueKind};

    fn job(id: u64, state: JobState, progress: JobProgress, failures: u64) -> JobInfo {
        JobInfo {
            id: JobId::new(id),
            verb: "copy".to_string(),
            state,
            progress,
            generation: 1,
            failure_count: failures,
            skipped: 0,
            parked_on: None,
            awaiting_resume: false,
        }
    }

    #[test]
    fn queue_aggregate_obeys_priority_and_reports_honest_progress() {
        let running = job(
            1,
            JobState::Running,
            JobProgress {
                bytes_done: 25,
                bytes_total: 100,
                ..JobProgress::default()
            },
            0,
        );
        let waiting = job(2, JobState::AwaitingDecision, JobProgress::default(), 0);
        let failed = job(3, JobState::Failed, JobProgress::default(), 2);

        let unavailable = aggregate_queue(
            false,
            Some("queue journal denied"),
            std::slice::from_ref(&running),
        );
        assert_eq!(unavailable.kind, QueueKind::Unavailable);
        assert!(unavailable.text.contains("UNAVAILABLE"));
        assert!(unavailable.text.contains("queue journal denied"));

        let decision = aggregate_queue(true, None, &[running.clone(), waiting]);
        assert_eq!(decision.kind, QueueKind::Waiting);
        assert!(decision.text.contains("WAITING"));
        assert!(decision.text.contains('1'));

        let failure = aggregate_queue(true, None, &[running.clone(), failed]);
        assert_eq!(failure.kind, QueueKind::Failure);
        assert!(failure.text.contains("FAILED"));

        let active = aggregate_queue(true, None, &[running]);
        assert_eq!(active.kind, QueueKind::Active);
        assert!(active.text.contains("ACTIVE"));
        assert!(active.text.contains("25%"));

        let indeterminate = aggregate_queue(
            true,
            None,
            &[job(4, JobState::Running, JobProgress::default(), 0)],
        );
        assert_eq!(indeterminate.kind, QueueKind::Active);
        assert!(indeterminate.text.contains("working"));
        assert!(!indeterminate.text.contains("0%"));

        let terminal = job(
            5,
            JobState::Completed,
            JobProgress {
                bytes_done: 100,
                bytes_total: 100,
                ..JobProgress::default()
            },
            0,
        );
        let idle = aggregate_queue(true, None, &[terminal]);
        assert_eq!(idle.kind, QueueKind::Idle);
        assert!(idle.text.contains("IDLE"));
        assert!(!idle.text.contains("100%"));
    }
}
