//! Workspace event bus (Task 5.8): one pump thread per live tab session,
//! forwarding its [`ListingUpdated`] events into a single, pane/tab-tagged
//! stream.
//!
//! [`ListingSession::events`] is single-subscriber (`std::sync::mpsc`, not a
//! broadcast channel — see that method's doc comment). A workspace has many
//! tabs, each with its own session, and callers (a frontend redraw loop, a
//! CLI watch command) want ONE stream tagged with where each event came
//! from, not one receiver per tab to poll. [`EventBus`] is that fan-in:
//! [`Workspace`](super::Workspace) calls [`EventBus::spawn_pump`] once per
//! session it creates (initial tabs, `tab.new`, and every navigation that
//! replaces a tab's session), and each pump thread does nothing but forward
//! one session's events, tagged, until that session's channel disconnects.
//!
//! # A replaced session's pump exits on its own
//! A pump thread's `Receiver<ListingUpdated>` is tied to exactly one
//! session's `Shared` state (see `session.rs`'s module docs). When a tab's
//! session is replaced or dropped, that `Shared` eventually deallocates
//! once its worker threads notice cancellation — at which point the pump's
//! `rx.recv()` returns `Err` and the loop below returns, with no signal
//! needed from the workspace. Because each pump is spawned with its
//! `(side, tab)` tag fixed for its whole lifetime and reads from exactly
//! one session's channel, a still-draining old pump can only ever tag
//! events with the origin it was given at spawn time — it has no way to
//! observe, let alone claim, whatever NEW session now occupies that tab
//! slot. That is what keeps a replaced session's late events from being
//! misattributed to the new one.

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use crate::command::PaneSide;
use crate::session::ListingUpdated;

use super::tab::TabId;

/// One workspace-level event a tab's pane/tab-tagged stream can carry: a
/// republished [`ListingUpdated`] from that tab's own session.
///
/// Group-7 follow-up: `select.toggle_size`'s directory-size job used to
/// report its completion as a second variant here (`DirectorySize`), sent
/// out-of-band via [`EventBus::sender`] — data reachable only through the
/// event stream, with no query counterpart, which is exactly what ADR-0004
/// rules out (and, once `Command::Execute` made `select.toggle_size`
/// dispatchable from the wire, an invocable command whose entire result
/// was unobservable). It now lands its computed size directly into
/// queryable state (`Row.size`, via
/// [`crate::session::DirectorySizeHandle::apply`]) and reports completion
/// by emitting an ordinary [`ListingUpdated`] on the SAME session every
/// other listing change already flows through — so this bus needs no
/// second variant, and [`EventBus::sender`] (the out-of-band injection
/// point `DirectorySize` needed) is gone with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceEvent {
    /// A tab's session reported a landed batch, a sort/filter change,
    /// enumeration completion, or a directory-size computation landing.
    Listing(ListingUpdated),
}

/// A [`WorkspaceEvent`] tagged with the pane column and tab it came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaggedEvent {
    pub side: PaneSide,
    pub tab: TabId,
    pub event: WorkspaceEvent,
}

/// Owns the tagged event stream every live tab's session pumps into.
pub struct EventBus {
    sender: Sender<TaggedEvent>,
    receiver: Receiver<TaggedEvent>,
}

impl EventBus {
    pub(super) fn new() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self { sender, receiver }
    }

    /// The republished, tagged event stream. Shared by every pump thread's
    /// sender half — never taken/consumed the way
    /// [`ListingSession::events`] is, so calling this repeatedly is fine.
    pub fn events(&self) -> &Receiver<TaggedEvent> {
        &self.receiver
    }

    /// Spawn a pump thread forwarding `rx` (a session's
    /// [`ListingSession::events`] receiver) into this bus, tagged with
    /// `(side, tab)` for as long as `rx` stays connected. See the module
    /// docs for why a stale pump can never mislabel its events once its
    /// session has been replaced.
    pub(super) fn spawn_pump(&self, side: PaneSide, tab: TabId, rx: Receiver<ListingUpdated>) {
        let sender = self.sender.clone();
        thread::spawn(move || {
            while let Ok(event) = rx.recv() {
                let tagged = TaggedEvent {
                    side,
                    tab,
                    event: WorkspaceEvent::Listing(event),
                };
                if sender.send(tagged).is_err() {
                    // The bus itself (and so every receiver of it) is gone —
                    // nothing left to deliver to.
                    return;
                }
            }
            // `rx` disconnected: the originating session was replaced or
            // dropped. Exit quietly — this is the expected, designed-for
            // teardown path, not an error.
        });
    }
}

/// Test-only support shared across this crate's cross-thread bus/pump tests
/// — `pub(crate)`, not merely private to [`tests`] below, so
/// `workspace::selection`'s tests (which wait on the SAME kind of tagged
/// event, via a live `Workspace`'s bus) can reuse it instead of a second,
/// hand-rolled copy.
#[cfg(test)]
pub(crate) mod test_support {
    use std::sync::mpsc::Receiver;
    use std::time::{Duration, Instant};

    use super::TaggedEvent;

    /// The generous-but-bounded overall wait every caller of
    /// [`poll_for_tagged_event`] uses.
    pub(crate) const POLL_WITHIN: Duration = Duration::from_secs(5);

    /// The retry tick — matches
    /// `workspace::selection::tests::rescan_against_a_live_workspace_tab_clears_selection_and_cursor`'s
    /// original hand-written loop, which this helper generalizes.
    pub(crate) const POLL_TICK: Duration = Duration::from_millis(50);

    /// Poll `rx` for a `TaggedEvent` matching `predicate`, retrying every
    /// `tick` until `within` elapses — the bounded-retry-of-an-algorithmic-
    /// condition shape every cross-thread bus/pump wait in this crate's
    /// tests must use (`AGENTS.md`: a single UNRETRIED `recv_timeout` makes
    /// one ordinary scheduling hiccup — the pump thread not yet having run
    /// — indistinguishable from a genuine failure; that shape measured out
    /// at roughly 1 run in 3 under a heavily parallel combined `cargo test
    /// -p helm-api -p helm-core -p helm-cli` before this helper existed). A
    /// tick that times out, or that delivers a NON-matching event (real
    /// setup/enumeration noise legitimately interleaved with the one under
    /// test), is not a failure — it just means "keep polling"; only
    /// exhausting the whole `within` window without a match gives up
    /// (`None`), which every caller here turns into a specific, named
    /// panic message rather than a bare "channel timed out". `predicate`
    /// returning `true` unconditionally (`|_| true`) recovers the simpler
    /// "wait for whatever arrives next" shape.
    pub(crate) fn poll_for_tagged_event(
        rx: &Receiver<TaggedEvent>,
        within: Duration,
        tick: Duration,
        mut predicate: impl FnMut(&TaggedEvent) -> bool,
    ) -> Option<TaggedEvent> {
        let deadline = Instant::now() + within;
        while Instant::now() < deadline {
            if let Ok(tagged) = rx.recv_timeout(tick) {
                if predicate(&tagged) {
                    return Some(tagged);
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::{poll_for_tagged_event, POLL_TICK, POLL_WITHIN};
    use super::*;

    fn update(generation: u64) -> ListingUpdated {
        ListingUpdated {
            generation,
            total: 0,
        }
    }

    #[test]
    fn a_pumped_event_is_tagged_with_its_origin() {
        let bus = EventBus::new();
        let (tx, rx) = mpsc::channel();
        bus.spawn_pump(PaneSide::Right, TabId::new(7), rx);

        tx.send(update(1)).expect("send");
        let tagged = poll_for_tagged_event(bus.events(), POLL_WITHIN, POLL_TICK, |t| {
            t.side == PaneSide::Right && t.tab == TabId::new(7)
        })
        .unwrap_or_else(|| {
            panic!(
                "expected an event tagged (Right, TabId(7)) within {POLL_WITHIN:?}, none arrived"
            )
        });
        assert_eq!(tagged.event, WorkspaceEvent::Listing(update(1)));
    }

    /// The regression this guards: two independently-firing sources must
    /// keep their own tags — a bus that (e.g.) hardcoded one side for every
    /// pump would still pass a single-pump test but fail this one.
    #[test]
    fn two_pumps_deliver_independently_tagged_events() {
        let bus = EventBus::new();
        let (tx_left, rx_left) = mpsc::channel();
        let (tx_right, rx_right) = mpsc::channel();
        bus.spawn_pump(PaneSide::Left, TabId::new(1), rx_left);
        bus.spawn_pump(PaneSide::Right, TabId::new(2), rx_right);

        tx_right.send(update(10)).expect("send right");
        tx_left.send(update(20)).expect("send left");

        let mut seen = Vec::new();
        for _ in 0..2 {
            let tagged = poll_for_tagged_event(bus.events(), POLL_WITHIN, POLL_TICK, |_| true)
                .unwrap_or_else(|| {
                    panic!(
                        "expected both pumped events to arrive within {POLL_WITHIN:?}, only got {}",
                        seen.len()
                    )
                });
            seen.push(tagged);
        }
        seen.sort_by_key(|t| match t.event {
            WorkspaceEvent::Listing(update) => update.generation,
        });

        assert_eq!(seen[0].side, PaneSide::Right);
        assert_eq!(seen[0].tab, TabId::new(2));
        assert_eq!(seen[0].event, WorkspaceEvent::Listing(update(10)));
        assert_eq!(seen[1].side, PaneSide::Left);
        assert_eq!(seen[1].tab, TabId::new(1));
        assert_eq!(seen[1].event, WorkspaceEvent::Listing(update(20)));
    }

    /// Proves a NEGATIVE — that one pump's source disconnecting does not
    /// affect a sibling pump — so the retry loop backing this must still
    /// fail if the surviving pump's event never arrives, not silently pass
    /// because nothing arrived and nothing was checked. `poll_for_tagged_event`
    /// returning `None` (the whole `POLL_WITHIN` window elapsed with no
    /// match) is turned into an explicit `panic!` below, naming what was
    /// expected — this test can still fail, and says why.
    #[test]
    fn a_disconnected_source_stops_its_pump_without_affecting_others() {
        let bus = EventBus::new();
        let (tx_a, rx_a) = mpsc::channel();
        let (tx_b, rx_b) = mpsc::channel();
        bus.spawn_pump(PaneSide::Left, TabId::new(1), rx_a);
        bus.spawn_pump(PaneSide::Left, TabId::new(2), rx_b);

        drop(tx_a); // simulate tab 1's session being replaced/dropped
        tx_b.send(update(1))
            .expect("send from the still-live source");

        let tagged = poll_for_tagged_event(bus.events(), POLL_WITHIN, POLL_TICK, |t| {
            t.tab == TabId::new(2)
        })
        .unwrap_or_else(|| {
            panic!(
                "expected the surviving pump's event (TabId(2)) to arrive within {POLL_WITHIN:?}, \
                 none arrived — a disconnected sibling pump must not stop this one"
            )
        });
        assert_eq!(tagged.tab, TabId::new(2));
    }
}
