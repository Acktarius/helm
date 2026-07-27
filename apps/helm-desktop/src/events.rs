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
//! # Why it polls
//!
//! See FINDING-2. `Workspace::events()` cannot be moved to a thread, so this
//! wakes on a short interval and drains. That is a workaround for an API gap
//! and is marked as one; when the gap closes, this becomes a blocking
//! receive and the interval disappears.

use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};

use crate::state::ShellState;

/// The Tauri event name the frontend listens on.
///
/// Namespaced so it cannot collide with Tauri's own `tauri://…` events, and
/// singular because one payload carries a batch.
pub(crate) const EVENT_CHANNEL: &str = "helm://listing";

/// How often the pump looks for new events.
///
/// One frame at 60 fps. Fast enough that a directory change appears
/// immediately to a human, slow enough that an idle window is not doing
/// meaningful work. This number exists only because of FINDING-2; with a
/// blocking receive there would be no interval to choose.
const POLL_INTERVAL: Duration = Duration::from_millis(16);

/// Start forwarding core's events to the webview.
///
/// Runs until the process exits. Deliberately a plain thread rather than an
/// async task: the drain is a lock and a few `try_recv`s, with no I/O to
/// await, and `helm-core` owns its own threads (ADR-0005).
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

fn pump(app: &AppHandle) {
    loop {
        let events = app.state::<ShellState>().drain_events();
        for event in events {
            if app.emit(EVENT_CHANNEL, &event).is_err() {
                // The webview is gone; so is the reason to keep pumping.
                return;
            }
        }
        std::thread::sleep(POLL_INTERVAL);
    }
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

    /// A poll interval longer than a frame would make a directory change
    /// visibly lag; much shorter would burn wakeups for no gain.
    #[test]
    fn the_poll_interval_is_about_one_frame() {
        assert!(POLL_INTERVAL <= Duration::from_millis(20));
        assert!(POLL_INTERVAL >= Duration::from_millis(8));
    }
}
