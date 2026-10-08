use helm_api::{Command, ConflictDecision, JobInfo, JobState, UndoInfo, UndoState};

pub(crate) fn primary_job_command(job: &JobInfo) -> Option<Command> {
    if job.awaiting_resume {
        return Some(Command::ResumeRecovered { job: job.id });
    }
    match job.state {
        JobState::Running => Some(Command::PauseJob { job: job.id }),
        JobState::Paused => Some(Command::ResumeJob { job: job.id }),
        _ => None,
    }
}

pub(crate) fn can_cancel_job(job: &JobInfo) -> bool {
    !job.state.is_terminal()
}

pub(crate) fn conflict_job_command(job: &JobInfo, key: char) -> Option<Command> {
    if job.state != JobState::AwaitingDecision || job.parked_on.is_none() {
        return None;
    }
    let decision = match key {
        'o' | '1' => ConflictDecision::Overwrite,
        's' | '2' => ConflictDecision::Skip,
        'r' | '3' => ConflictDecision::Rename,
        'f' | '4' => ConflictDecision::Fail,
        _ => return None,
    };
    Some(Command::ResolveConflict {
        job: job.id,
        decision,
        apply_to_all: false,
        expected_generation: Some(job.generation),
    })
}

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

/// Add the authoritative global undo query to the existing queue strip.
///
/// The TUI keeps no undo slot of its own. Each rendered strip projects the
/// current bounded [`UndoInfo`] returned by core.
pub(crate) fn with_undo_status(mut summary: QueueSummary, undo: &UndoInfo) -> QueueSummary {
    let text = match undo.state {
        UndoState::Ready => format!(
            "Undo {} (Ctrl+Z)",
            undo.operation_label.as_deref().unwrap_or("file operation")
        ),
        UndoState::Unavailable => {
            if summary.kind == QueueKind::Idle {
                summary.kind = QueueKind::Waiting;
            }
            match (
                undo.operation_label.as_deref(),
                undo.disabled_reason.as_deref(),
            ) {
                (Some(label), Some(reason)) => format!("Undo unavailable for {label}: {reason}"),
                (_, Some(reason)) => format!("Undo unavailable: {reason}"),
                _ => "Undo unavailable".to_string(),
            }
        }
        UndoState::Busy | UndoState::Empty => undo.disabled_reason.as_deref().map_or_else(
            || "Undo unavailable".to_string(),
            |reason| format!("Undo: {reason}"),
        ),
    };
    summary.text.push_str(" — ");
    summary.text.push_str(&text);
    summary
}

fn summary(kind: QueueKind, text: String) -> QueueSummary {
    QueueSummary { kind, text }
}

#[cfg(test)]
mod tests {
    use helm_api::{
        Command, ConflictDecision, JobConflict, JobId, JobInfo, JobProgress, JobState, UndoInfo,
        UndoState, VPathRepr,
    };

    use super::{
        aggregate_queue, can_cancel_job, conflict_job_command, primary_job_command,
        with_undo_status, QueueKind,
    };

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
            // Fixtures for jobs that never settled in this process, or
            // whose finish time is not what the test is about.
            finish_time: None,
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

    #[test]
    fn undo_query_projects_all_states_without_frontend_owned_slot_logic() {
        let base = || aggregate_queue(true, None, &[]);
        let info = |state, label: Option<&str>, reason: Option<&str>| UndoInfo {
            state,
            source_job_id: None,
            operation_label: label.map(str::to_owned),
            disabled_reason: reason.map(str::to_owned),
        };

        let ready = with_undo_status(base(), &info(UndoState::Ready, Some("copy"), None));
        assert!(ready.text.contains("Undo copy (Ctrl+Z)"));

        let empty = with_undo_status(
            base(),
            &info(UndoState::Empty, None, Some("Nothing to undo")),
        );
        assert!(empty.text.contains("Undo: Nothing to undo"));

        let busy = with_undo_status(
            base(),
            &info(
                UndoState::Busy,
                None,
                Some("Wait for active file operations"),
            ),
        );
        assert!(busy.text.contains("Wait for active file operations"));

        let unavailable = with_undo_status(
            base(),
            &info(
                UndoState::Unavailable,
                Some("delete"),
                Some("Permanent delete cannot be undone"),
            ),
        );
        assert_eq!(unavailable.kind, QueueKind::Waiting);
        assert!(unavailable
            .text
            .contains("Undo unavailable for delete: Permanent delete cannot be undone"));
    }

    #[test]
    fn failed_reverse_job_uses_the_existing_queue_failure_surface() {
        let mut reverse = job(30, JobState::Failed, JobProgress::default(), 1);
        reverse.verb = "undo".to_string();

        let summary = aggregate_queue(true, None, &[reverse]);

        assert_eq!(summary.kind, QueueKind::Failure);
        assert!(summary.text.contains("[FAILED]"));
        assert!(summary.text.contains("1 job(s) with failures"));
    }

    #[test]
    fn job_panel_controls_choose_exact_valid_command_variants() {
        let running = job(10, JobState::Running, JobProgress::default(), 0);
        assert_eq!(
            primary_job_command(&running),
            Some(Command::PauseJob { job: running.id })
        );
        assert!(can_cancel_job(&running));

        let paused = job(11, JobState::Paused, JobProgress::default(), 0);
        assert_eq!(
            primary_job_command(&paused),
            Some(Command::ResumeJob { job: paused.id })
        );

        let mut recovered = job(12, JobState::Paused, JobProgress::default(), 0);
        recovered.awaiting_resume = true;
        assert_eq!(
            primary_job_command(&recovered),
            Some(Command::ResumeRecovered { job: recovered.id })
        );
        assert_ne!(
            primary_job_command(&recovered),
            Some(Command::ResumeJob { job: recovered.id })
        );

        let done = job(13, JobState::Completed, JobProgress::default(), 0);
        assert_eq!(primary_job_command(&done), None);
        assert!(!can_cancel_job(&done));
    }

    #[test]
    fn job_panel_conflicts_map_all_decisions_and_esc_dispatches_nothing() {
        let mut waiting = job(20, JobState::AwaitingDecision, JobProgress::default(), 0);
        waiting.parked_on = Some(JobConflict {
            source: Some(VPathRepr::from("/source.txt")),
            target: VPathRepr::from("/target.txt"),
            existing_is_dir: false,
            existing_size: 5,
        });
        for (key, decision) in [
            ('o', ConflictDecision::Overwrite),
            ('s', ConflictDecision::Skip),
            ('r', ConflictDecision::Rename),
            ('f', ConflictDecision::Fail),
        ] {
            assert_eq!(
                conflict_job_command(&waiting, key),
                Some(Command::ResolveConflict {
                    job: waiting.id,
                    decision,
                    apply_to_all: false,
                    expected_generation: Some(waiting.generation),
                })
            );
        }
        assert_eq!(conflict_job_command(&waiting, '\u{1b}'), None);

        let running = job(21, JobState::Running, JobProgress::default(), 0);
        assert_eq!(conflict_job_command(&running, 's'), None);
    }
}
