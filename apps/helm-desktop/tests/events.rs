//! Events reach the shell, and nothing depends on catching them.
//!
//! Both halves matter and they pull in opposite directions. The panel must
//! refresh when a directory changes (6.2), *and* a consumer that misses every
//! event must still be able to recover the same state by re-querying (6.3).
//! The second is what makes an event stream droppable — and droppable is what
//! ADR-0004's remote-core topology needs, since a socket can and will drop.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::time::{Duration, Instant};

use helm_api::{Event, PaneSide, Query, QueryResult, TabId, WindowResult};
use helm_desktop::ShellState;
use tempfile::TempDir;

fn shell() -> (ShellState, TempDir) {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("original.txt"), b"x").expect("write");
    let state = ShellState::open(dir.path()).expect("open");
    (state, dir)
}

fn active_tab(state: &ShellState) -> TabId {
    let result = state.with_workspace(|ws, reg, km| {
        helm_core::handle_query(Some(ws), reg, km, Query::Workspace).expect("workspace")
    });
    match result {
        QueryResult::Workspace(ws) => match ws.active_side {
            PaneSide::Left => ws.left.active_tab,
            PaneSide::Right => ws.right.active_tab,
        },
        other => panic!("expected a workspace, got {other:?}"),
    }
}

fn window(state: &ShellState, tab: TabId) -> WindowResult {
    let result = state.with_workspace(|ws, reg, km| {
        helm_core::handle_query(
            Some(ws),
            reg,
            km,
            Query::ListWindow {
                tab,
                offset: 0,
                len: 200,
            },
        )
        .expect("list window")
    });
    match result {
        QueryResult::Window(w) => w,
        other => panic!("expected a window, got {other:?}"),
    }
}

/// Block until `tab`'s listing has finished landing.
///
/// Enumeration is asynchronous: `Workspace::new` returns before any row
/// exists, so a window read taken immediately can legitimately be empty. This
/// is the same hazard `workspace_wiring.rs` documents, and this file had it
/// too — fixed there first because that is where it happened to fail. Any
/// test that reads a window before driving anything needs this.
///
/// Bounded retry-poll on `complete`, never a sleep (`AGENTS.md` — assert
/// work, not wall-clock). The deadline bounds a failure; a passing run leaves
/// as soon as the listing is done.
fn wait_for_listing(state: &ShellState, tab: TabId) -> WindowResult {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let w = window(state, tab);
        if w.complete && w.total > 0 {
            return w;
        }
        assert!(
            Instant::now() < deadline,
            "tab {tab:?} never finished enumerating within 30s"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Collect events from an owned subscription until `predicate` holds.
///
/// Takes the subscription itself rather than reaching back into the shell: a
/// consumer owns its stream now (FINDING-2), and a test that went on asking
/// the shell to drain for it would be testing an API that no longer exists.
///
/// Bounded polling on the *predicate*, not on the channel — `try_recv` returns
/// immediately, so the loop is about giving the filesystem time to produce an
/// event rather than about giving the channel time to deliver one. The
/// deadline bounds a failure; a passing run leaves as soon as the condition
/// holds.
fn drain_until(
    events: &helm_core::EventSubscription,
    deadline: Duration,
    mut predicate: impl FnMut(&[Event]) -> bool,
) -> Vec<Event> {
    let start = Instant::now();
    let mut seen = Vec::new();
    while start.elapsed() < deadline {
        seen.extend(
            events
                .drain()
                .into_iter()
                .filter_map(helm_core::to_api_event),
        );
        if predicate(&seen) {
            return seen;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    seen
}

/// Enumeration itself emits, so a freshly-opened workspace has events waiting
/// — the shell must not treat "an event arrived" as "something changed on
/// disk".
#[test]
fn opening_a_workspace_produces_listing_events() {
    let (state, _dir) = shell();
    let events = drain_until(&state.subscribe(), Duration::from_secs(5), |seen| {
        !seen.is_empty()
    });

    assert!(
        !events.is_empty(),
        "enumeration batches are listing updates too"
    );
    for event in &events {
        match event {
            Event::ListingUpdated { .. } | Event::ListingInvalidated { .. } => {}
            // The shell has no engine behind it until Phase 3B, so a job
            // event cannot reach here — matched rather than wildcarded so
            // that when one can, this test has to say what it expects.
            Event::JobUpdated { .. } => {
                panic!("a navigator shell has no jobs to report")
            }
        }
    }
}

/// Task 6.2: a directory changing underneath produces an event naming the tab
/// whose listing is now stale.
#[test]
fn a_directory_change_produces_an_event_for_that_tab() {
    let (state, dir) = shell();
    let tab = active_tab(&state);

    // Let the initial enumeration settle so the events counted below are the
    // change's, not the opening's.
    let events = state.subscribe();
    drain_until(&events, Duration::from_secs(5), |seen| !seen.is_empty());
    let _ = events.drain();

    std::fs::write(dir.path().join("appeared.txt"), b"new").expect("write");

    let events = drain_until(&events, Duration::from_secs(10), |seen| {
        seen.iter().any(|event| match event {
            Event::ListingUpdated { tab: t, .. } | Event::ListingInvalidated { tab: t, .. } => {
                *t == tab
            }
            Event::JobUpdated { .. } => false,
        })
    });

    assert!(
        events.iter().any(|event| match event {
            Event::ListingUpdated { tab: t, .. } | Event::ListingInvalidated { tab: t, .. } =>
                *t == tab,
            Event::JobUpdated { .. } => false,
        }),
        "a change under the watched directory must invalidate that tab; saw {events:?}"
    );
}

/// Task 6.3: a consumer that drops every event still recovers by re-querying.
///
/// This is the property that lets the pump be lossy — and it *is* lossy: it
/// polls, so a burst between two ticks is coalesced. If state were reachable
/// only through the event stream, that coalescing would lose it.
#[test]
fn a_missed_event_is_recoverable_by_re_querying() {
    let (state, dir) = shell();
    let tab = active_tab(&state);
    let before = wait_for_listing(&state, tab);
    assert!(
        before.rows.iter().any(|row| row.name == "original.txt"),
        "the fixture file must be listed to begin with"
    );

    std::fs::write(dir.path().join("appeared.txt"), b"new").expect("write");

    // Every event is drained and **discarded unread** — the consumer misses
    // all of them — while only the re-query is consulted. Bounded by a
    // deadline that gates failure, not success: the loop exits the moment the
    // re-query sees the change, so a passing run costs milliseconds rather
    // than waiting out the timeout.
    let subscription = state.subscribe();
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut after = window(&state, tab);
    while Instant::now() < deadline && !after.rows.iter().any(|row| row.name == "appeared.txt") {
        let _discarded = subscription.drain();
        std::thread::sleep(Duration::from_millis(10));
        after = window(&state, tab);
    }

    assert!(
        after.rows.iter().any(|row| row.name == "appeared.txt"),
        "re-querying must return current state with no help from the event stream; saw {:?}",
        after.rows.iter().map(|r| &r.name).collect::<Vec<_>>()
    );
    assert!(
        after.total > before.total,
        "the tab's total must reflect the new entry: {} then {}",
        before.total,
        after.total
    );
}

/// Events carry identity and counters, never rows.
///
/// Asserted structurally on the wire type: a payload that grew a row list
/// would make a missed event unrecoverable, and the pump forwards whatever
/// core hands it — so the guarantee has to hold at the type, not in the pump.
#[test]
fn an_event_carries_no_row_content() {
    let (state, _dir) = shell();
    let events = drain_until(&state.subscribe(), Duration::from_secs(5), |seen| {
        !seen.is_empty()
    });
    let event = events.first().expect("at least one event");

    let json = serde_json::to_value(event).expect("events serialise");
    let text = json.to_string();
    assert!(
        !text.contains("rows"),
        "an event must not carry row content: {text}"
    );
    // What it *does* carry: enough to name the stale tab and to tell a
    // consumer whether its window is out of date.
    assert!(
        text.contains("tab") && (text.contains("generation") || text.contains("Invalidated")),
        "an event must name the tab it concerns: {text}"
    );
}
