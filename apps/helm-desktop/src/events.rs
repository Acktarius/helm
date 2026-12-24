//! Pumping core's events out to the rendering layer.
//!
//! Core emits `ListingUpdated` when a tab's listing changes — a landed
//! enumeration batch, a sort or filter, or a watched directory changing under
//! the user. The panel re-queries when it hears one.
//!
//! # Invalidation-shaped, and kept that way
//!
//! Nothing here adds row data to an event. `helm_api::Event` carries only
//! `(pane, tab, generation, total)` by design (ADR-0010): a consumer that
//! misses an event recovers by re-querying, and one that receives rows over
//! the event channel has state reachable *only* through that channel — which
//! is unrecoverable by definition and forecloses the remote-core topology.
//!
//! The pump therefore forwards `Event` exactly as core produced it. It is a
//! transport, not a decision point.
//!
//! # It blocks; it used to poll
//!
//! FINDING-2 is closed. `Workspace::subscribe()` hands out an owned
//! subscription that moves to this thread, so the pump blocks on `recv` and
//! wakes only when there is something to forward. The 16 ms interval it used
//! to wake on is gone, along with the drain-and-sleep loop it existed for.

use helm_api::{
    Event, FindResultsPage, FindStatus, JobId, JobInfo, JobState, PaneChromeSnapshot, Query,
    QueryResult, QueueSummary, TabId, UndoInfo, WindowResult,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::bridge;
use crate::state::ShellState;

/// The Tauri event name the frontend listens on.
///
/// Namespaced so it cannot collide with Tauri's own `tauri://…` events, and
/// singular because one payload carries a batch.
pub(crate) const EVENT_CHANNEL: &str = "helm://listing";

/// Desktop-local bounded prefetch channels: optional read-through hints
/// pushed alongside the invalidation events on [`EVENT_CHANNEL`] so the
/// in-process webview renders the first screen of rows or settled job status
/// without extra IPC round-trips. Every field equals an ordinary `Query::*`
/// response; missing or out-of-range hints fall back cleanly to queries.
pub(crate) const FIND_SNAPSHOT_CHANNEL: &str = "helm://find-snapshot";
pub(crate) const LISTING_SNAPSHOT_CHANNEL: &str = "helm://listing-snapshot";
pub(crate) const JOB_SNAPSHOT_CHANNEL: &str = "helm://job-snapshot";

/// Bounded first-screen row caps for pushed listing/find prefetches.
/// `PUSH_FIRST_SCREEN_LEN` (160, within R2's 200-row cap) covers a full
/// desktop viewport plus `2 * OVERSCAN_ROWS` (80) from `panel/window.ts`.
/// `PUSH_FIND_WINDOW_LEN` matches `FIND_WINDOW_LEN` (50) in `overlays/find.ts`.
const PUSH_FIRST_SCREEN_LEN: u32 = 160;
const PUSH_FIND_WINDOW_LEN: u32 = 50;

#[derive(Serialize)]
struct FindPushSnapshot {
    session: u64,
    generation: u64,
    status: FindStatus,
    results: FindResultsPage,
}

#[derive(Serialize)]
struct ListingPushSnapshot {
    tab: TabId,
    generation: u64,
    chrome: PaneChromeSnapshot,
    window: WindowResult,
}

#[derive(Serialize)]
struct JobPushSnapshot {
    job_id: JobId,
    generation: u64,
    job: Option<JobInfo>,
    summary: QueueSummary,
    undo: UndoInfo,
}

/// Start forwarding core's events to the webview.
///
/// Runs until the process exits. Deliberately a plain thread rather than an
/// async task: it blocks on a channel with no I/O to await, and `helm-core`
/// owns its own threads (ADR-0005).
pub(crate) fn spawn_pump(app: AppHandle) {
    std::thread::Builder::new()
        .name("helm-event-pump".to_owned())
        .spawn(move || pump(&app))
        .map(|_| ())
        .unwrap_or_else(|err| {
            // Not fatal: the window still works, it simply will not notice a
            // directory changing underneath. Said out loud rather than
            // swallowed, because a panel that silently stops updating looks
            // exactly like a directory that stopped changing.
            eprintln!("helm-desktop: could not start the event pump: {err}");
        });
}

fn push_prefetch_for_event(
    app: &AppHandle,
    state: &ShellState,
    event: &Event,
    last_job_states: &mut std::collections::HashMap<JobId, JobState>,
) {
    match event {
        Event::FindUpdated {
            session,
            generation,
        } => {
            let Ok(QueryResult::FindStatus(status)) = bridge::ask(
                state,
                Query::FindStatus {
                    session: Some(*session),
                },
            ) else {
                return;
            };
            if status.session != *session {
                return;
            }
            let Ok(QueryResult::FindResults(results)) = bridge::ask(
                state,
                Query::FindResults {
                    session: Some(*session),
                    view: None,
                    offset: 0,
                    len: Some(PUSH_FIND_WINDOW_LEN),
                },
            ) else {
                return;
            };
            let _ = app.emit(
                FIND_SNAPSHOT_CHANNEL,
                &FindPushSnapshot {
                    session: *session,
                    generation: *generation,
                    status,
                    results,
                },
            );
        }
        Event::ListingUpdated {
            tab, generation, ..
        } => {
            // Zero-row probe first so in-flight streaming listings never
            // trigger an intermediate `flush_pending_view()` sort.
            let Ok(QueryResult::Window(probe)) = bridge::ask(
                state,
                Query::ListWindow {
                    tab: *tab,
                    offset: 0,
                    len: 0,
                },
            ) else {
                return;
            };
            let window = if probe.complete {
                let Ok(QueryResult::Window(full)) = bridge::ask(
                    state,
                    Query::ListWindow {
                        tab: *tab,
                        offset: 0,
                        len: PUSH_FIRST_SCREEN_LEN,
                    },
                ) else {
                    return;
                };
                full
            } else if probe.initial_read_count.is_some() {
                probe
            } else {
                return;
            };
            let Ok(QueryResult::PaneChrome(chrome)) =
                bridge::ask(state, Query::PaneChrome { tab: *tab })
            else {
                return;
            };
            if chrome
                .source_id
                .is_some_and(|source| source != window.source_id)
            {
                return;
            }
            let _ = app.emit(
                LISTING_SNAPSHOT_CHANNEL,
                &ListingPushSnapshot {
                    tab: *tab,
                    generation: *generation,
                    chrome,
                    window,
                },
            );
        }
        Event::JobUpdated { job, generation } => {
            // Engine-only queries bypass the workspace mutex completely.
            let Ok(QueryResult::Job(info)) = bridge::ask(state, Query::Job { job: *job }) else {
                return;
            };
            let Ok(QueryResult::QueueSummary(summary)) = bridge::ask(state, Query::QueueSummary)
            else {
                return;
            };
            let Ok(QueryResult::Undo(undo)) = bridge::ask(state, Query::Undo) else {
                return;
            };
            let state_changed = info.as_ref().is_some_and(|j| {
                let prev = last_job_states.insert(*job, j.state);
                prev != Some(j.state)
            });
            let _ = app.emit(
                JOB_SNAPSHOT_CHANNEL,
                &JobPushSnapshot {
                    job_id: *job,
                    generation: *generation,
                    job: info,
                    summary,
                    undo,
                },
            );
            // Sync watched tabs on job state transitions (e.g. Preparing ->
            // Running enables coarse watch; terminal state disables it and
            // triggers one clean rescan), AFTER pushing the UI snapshot so
            // ActivityRow completion is never delayed by workspace lock work.
            if state_changed {
                if last_job_states.len() > 256 {
                    last_job_states.clear();
                }
                state.sync_watched_tabs();
            }
        }
        _ => {}
    }
}

fn pump(app: &AppHandle) {
    // Taken once. Holding the state lock only for this call is the whole
    // difference: everything after it happens with no lock held at all, so a
    // command or query can run while the pump is waiting.
    let state = app.state::<ShellState>();
    let events = state.subscribe();
    let mut last_job_states = std::collections::HashMap::new();
    while let Some(first) = events.recv() {
        // Whatever piled up behind the first event goes out with it, one
        // `JobUpdated` per job: a copy of 100k small files publishes two job
        // events per file, and forwarding each one had the webview re-query
        // the queue thousands of times a second — long enough to bury a click
        // on Pause behind the backlog.
        let raw: Vec<Event> = std::iter::once(first)
            .chain(events.drain())
            .filter_map(helm_core::to_api_event)
            .collect();
        // Engine already throttles steady Running ticks to 50 ms and emits
        // state transitions immediately; only pause a frame when a real burst
        // of multiple job events arrived together in one drain.
        let job_events = raw
            .iter()
            .filter(|event| matches!(event, Event::JobUpdated { .. }))
            .count();
        let had_job_burst = job_events > 1;
        let batch = coalesce_burst_events(raw);
        for event in &batch {
            push_prefetch_for_event(app, &state, event, &mut last_job_states);
            if app.emit(EVENT_CHANNEL, event).is_err() {
                // The webview is gone; so is the reason to keep pumping.
                return;
            }
        }
        if had_job_burst {
            // Burst-only: an idle pump is back in `recv` above, and single
            // throttled ticks or terminal transitions never sleep.
            std::thread::sleep(JOB_BATCH_WINDOW);
        }
    }
}

/// How long job events accumulate before the next batch goes out — one frame.
const JOB_BATCH_WINDOW: std::time::Duration = std::time::Duration::from_millis(16);

/// Keep only the newest `JobUpdated` per job, `ListingUpdated` per tab, and
/// `FindUpdated` per session, at the position of that newest one; every other
/// event passes through in order. Safe because all three are invalidations
/// (ADR-0010): the frontend re-queries the latest generation.
fn coalesce_burst_events(batch: Vec<Event>) -> Vec<Event> {
    let mut newest_job = std::collections::HashMap::new();
    let mut newest_listing = std::collections::HashMap::new();
    let mut newest_find = std::collections::HashMap::new();
    for (index, event) in batch.iter().enumerate() {
        match event {
            Event::JobUpdated { job, .. } => {
                newest_job.insert(*job, index);
            }
            Event::ListingUpdated { tab, .. } => {
                newest_listing.insert(*tab, index);
            }
            Event::FindUpdated { session, .. } => {
                newest_find.insert(*session, index);
            }
            _ => {}
        }
    }
    batch
        .into_iter()
        .enumerate()
        .filter(|(index, event)| match event {
            Event::JobUpdated { job, .. } => newest_job.get(job) == Some(index),
            Event::ListingUpdated { tab, .. } => newest_listing.get(tab) == Some(index),
            Event::FindUpdated { session, .. } => newest_find.get(session) == Some(index),
            _ => true,
        })
        .map(|(_, event)| event)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The channel name is part of the contract with the frontend, which
    /// hard-codes the same string. Pinned so a rename has to change both.
    #[test]
    fn the_event_channel_is_namespaced() {
        assert_eq!(EVENT_CHANNEL, "helm://listing");
        assert!(
            !EVENT_CHANNEL.starts_with("tauri://"),
            "must not collide with Tauri's own event namespace"
        );
    }

    /// The window may listen for events.
    ///
    /// This exists because its absence cost an afternoon and **no Rust test
    /// could see it**. Tauri 2 gates `event.listen` behind its capability
    /// system; with no capability file the pump emitted perfectly, the
    /// webview was never permitted to hear it, and every test on this side
    /// passed. The failure was visible only by changing a directory under a
    /// running window and looking at the screen.
    ///
    /// So the capability is asserted structurally here — the nearest thing to
    /// the defect that a fast test can reach. The real guard is the
    /// acceptance run (task group 8), which drives the whole chain.
    #[test]
    fn the_window_is_granted_permission_to_listen_for_events() {
        let manifest = concat!(env!("CARGO_MANIFEST_DIR"), "/capabilities/default.json");
        let text = std::fs::read_to_string(manifest).unwrap_or_else(|err| {
            panic!("{manifest} must exist — without it the webview cannot listen: {err}")
        });
        let json: serde_json::Value =
            serde_json::from_str(&text).expect("the capability file must be valid JSON");

        let permissions = json["permissions"]
            .as_array()
            .expect("the capability must list permissions");
        assert!(
            permissions
                .iter()
                .any(|p| p.as_str().is_some_and(|p| p.starts_with("core:event"))),
            "the window must be granted a core:event permission, or `listen` silently \
             receives nothing: {permissions:?}"
        );

        let windows = json["windows"].as_array().expect("windows must be listed");
        assert!(
            windows.iter().any(|w| w == "main"),
            "the capability must apply to the `main` window, which is the label \
             tauri.conf.json gives it: {windows:?}"
        );
    }

    /// There is no poll interval any more, and this is what makes sure one
    /// does not quietly come back.
    ///
    /// The pump used to wake every 16 ms and drain, because the event
    /// receiver could not be moved to a thread (FINDING-2). It now blocks on
    /// `recv` while idle; the only wait left is the burst window after it has
    /// just forwarded job events, which an idle pump never reaches.
    #[test]
    fn the_pump_waits_rather_than_polling() {
        const SOURCE: &str = include_str!("events.rs");
        let code: String = SOURCE
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join(
                "
",
            );
        // Everything after the test module is this assertion talking about
        // itself, so only the production half is examined.
        let production = code.split("mod tests").next().unwrap_or_default();
        for forbidden in ["POLL_INTERVAL", "drain_events", "recv_timeout"] {
            assert!(
                !production.contains(forbidden),
                "the pump must wait on its subscription, not poll: found                  `{forbidden}`"
            );
        }
        assert!(
            production.contains("while let Some(first) = events.recv()"),
            "and it must be blocking on the subscription it took"
        );
        assert_eq!(
            production.matches("sleep(").count(),
            1,
            "the only wait is the job burst window"
        );
        assert!(
            production.contains("if had_job_burst {"),
            "and it is reached only after forwarding a job burst"
        );
    }

    fn job(id: u64, generation: u64) -> Event {
        Event::JobUpdated {
            job: helm_api::JobId::new(id),
            generation,
        }
    }

    /// Regression: a 135k-file copy published two `JobUpdated` per file and
    /// the pump forwarded each one, so the webview re-queried the queue
    /// thousands of times a second and Pause/Cancel clicks queued behind it.
    #[test]
    fn a_burst_keeps_only_the_newest_update_per_job() {
        let locations = Event::LocationsChanged { generation: 1 };
        let out = coalesce_burst_events(vec![
            job(1, 1),
            job(2, 1),
            job(1, 2),
            locations.clone(),
            job(1, 3),
        ]);
        assert_eq!(out, vec![job(2, 1), locations, job(1, 3)]);
    }

    #[test]
    fn a_burst_keeps_only_the_newest_listing_update_per_tab() {
        let listing = |tab: u64, generation: u64| Event::ListingUpdated {
            pane: helm_api::PaneSide::Left,
            tab: helm_api::TabId::new(tab),
            generation,
            total: 10,
        };
        let out = coalesce_burst_events(vec![
            listing(1, 1),
            listing(2, 1),
            listing(1, 2),
            listing(1, 3),
        ]);
        assert_eq!(out, vec![listing(2, 1), listing(1, 3)]);
    }

    #[test]
    fn a_burst_keeps_only_the_newest_find_update_per_session() {
        let find = |session: u64, generation: u64| Event::FindUpdated {
            session,
            generation,
        };
        let out = coalesce_burst_events(vec![find(1, 1), find(2, 1), find(1, 2), find(1, 3)]);
        assert_eq!(out, vec![find(2, 1), find(1, 3)]);
    }

    #[test]
    fn events_without_job_updates_pass_through_unchanged() {
        let batch = vec![
            Event::LocationsChanged { generation: 1 },
            Event::LocationsChanged { generation: 2 },
        ];
        assert_eq!(coalesce_burst_events(batch.clone()), batch);
    }
}
