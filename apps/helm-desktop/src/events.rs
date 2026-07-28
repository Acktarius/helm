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

use tauri::{AppHandle, Emitter, Manager};

use crate::state::ShellState;

/// The Tauri event name the frontend listens on.
///
/// Namespaced so it cannot collide with Tauri's own `tauri://…` events, and
/// singular because one payload carries a batch.
pub(crate) const EVENT_CHANNEL: &str = "helm://listing";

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

fn pump(app: &AppHandle) {
    // Taken once. Holding the state lock only for this call is the whole
    // difference: everything after it happens with no lock held at all, so a
    // command or query can run while the pump is waiting.
    let events = app.state::<ShellState>().subscribe();
    while let Some(tagged) = events.recv() {
        let Some(event) = helm_core::to_api_event(tagged) else {
            continue;
        };
        if app.emit(EVENT_CHANNEL, &event).is_err() {
            // The webview is gone; so is the reason to keep pumping.
            return;
        }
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

    /// There is no poll interval any more, and this is what makes sure one
    /// does not quietly come back.
    ///
    /// The pump used to wake every 16 ms and drain, because the event
    /// receiver could not be moved to a thread (FINDING-2). It now blocks.
    /// A `sleep` reappearing here would mean the workaround had been
    /// reintroduced without the finding coming back with it.
    #[test]
    fn the_pump_waits_rather_than_polling() {
        const SOURCE: &str = include_str!("events.rs");
        let code: String = SOURCE
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        // Everything after the test module is this assertion talking about
        // itself, so only the production half is examined.
        let production = code.split("mod tests").next().unwrap_or_default();
        for forbidden in ["sleep", "POLL_INTERVAL", "try_recv", "drain_events"] {
            assert!(
                !production.contains(forbidden),
                "the pump must wait on its subscription, not poll: found \
                 `{forbidden}`"
            );
        }
        assert!(
            production.contains("events.recv()"),
            "and it must be blocking on the subscription it took"
        );
    }
}
