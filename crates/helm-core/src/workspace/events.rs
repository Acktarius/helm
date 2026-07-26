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
use crate::listing::EntryId;
use crate::session::ListingUpdated;

use super::tab::TabId;

/// One workspace-level event a tab's pane/tab-tagged stream can carry:
/// either a republished [`ListingUpdated`] from that tab's own session, or
/// the completion of a `select.toggle_size` (`Space`) directory-size job
/// (Task 6.6). Both flow through the SAME tagged bus, so a consumer never
/// needs a second channel to learn "this tab's size finished computing."
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceEvent {
    /// A tab's session reported a landed batch, a sort/filter change, or
    /// enumeration completion.
    Listing(ListingUpdated),
    /// A recursive directory-size computation finished: `id` names the
    /// directory entry (in the enumeration that was active when the job
    /// started), `size` its total recursive byte count. Never sent for a
    /// job that was cancelled because its tab navigated away — see
    /// [`crate::selection::compute_dir_size`].
    DirectorySize { id: EntryId, size: u64 },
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

    /// Clone of the bus's sender half, for a producer that isn't a whole
    /// tab's pumped session stream — currently only a `select.toggle_size`
    /// job's single completion send (Task 6.6). Ordinary tab events go
    /// through [`Self::spawn_pump`] instead.
    pub(super) fn sender(&self) -> Sender<TaggedEvent> {
        self.sender.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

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
        bus.spawn_pump(PaneSide::Right, TabId(7), rx);

        tx.send(update(1)).expect("send");
        let tagged = bus
            .events()
            .recv_timeout(Duration::from_secs(5))
            .expect("event must arrive");
        assert_eq!(tagged.side, PaneSide::Right);
        assert_eq!(tagged.tab, TabId(7));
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
        bus.spawn_pump(PaneSide::Left, TabId(1), rx_left);
        bus.spawn_pump(PaneSide::Right, TabId(2), rx_right);

        tx_right.send(update(10)).expect("send right");
        tx_left.send(update(20)).expect("send left");

        let mut seen = Vec::new();
        for _ in 0..2 {
            seen.push(
                bus.events()
                    .recv_timeout(Duration::from_secs(5))
                    .expect("both events must arrive"),
            );
        }
        seen.sort_by_key(|t| match t.event {
            WorkspaceEvent::Listing(update) => update.generation,
            WorkspaceEvent::DirectorySize { .. } => u64::MAX,
        });

        assert_eq!(seen[0].side, PaneSide::Right);
        assert_eq!(seen[0].tab, TabId(2));
        assert_eq!(seen[0].event, WorkspaceEvent::Listing(update(10)));
        assert_eq!(seen[1].side, PaneSide::Left);
        assert_eq!(seen[1].tab, TabId(1));
        assert_eq!(seen[1].event, WorkspaceEvent::Listing(update(20)));
    }

    #[test]
    fn a_disconnected_source_stops_its_pump_without_affecting_others() {
        let bus = EventBus::new();
        let (tx_a, rx_a) = mpsc::channel();
        let (tx_b, rx_b) = mpsc::channel();
        bus.spawn_pump(PaneSide::Left, TabId(1), rx_a);
        bus.spawn_pump(PaneSide::Left, TabId(2), rx_b);

        drop(tx_a); // simulate tab 1's session being replaced/dropped
        tx_b.send(update(1))
            .expect("send from the still-live source");

        let tagged = bus
            .events()
            .recv_timeout(Duration::from_secs(5))
            .expect("the live source's event must still arrive");
        assert_eq!(tagged.tab, TabId(2));
    }

    /// [`EventBus::sender`] is the same underlying channel `spawn_pump`
    /// feeds — a one-off send through the clone must arrive on the same
    /// `events()` stream, tagged the same way.
    #[test]
    fn sender_feeds_the_same_stream_spawn_pump_does() {
        use crate::listing::EntryId;

        let bus = EventBus::new();
        let sender = bus.sender();
        // `EntryId` has no public constructor; obtain a real one via a
        // one-entry table rather than reaching for an internal test-only
        // hook (see `crate::listing`'s own tests for the same pattern).
        let table = crate::listing::ListingTable::from_rows(vec![helm_api::Row {
            name: "only".to_owned(),
            size: 0,
            is_dir: false,
            is_symlink: false,
            is_hidden: false,
            mtime: None,
        }]);
        let id: EntryId = table.id_at(0).expect("one row");

        sender
            .send(TaggedEvent {
                side: PaneSide::Left,
                tab: TabId(3),
                event: WorkspaceEvent::DirectorySize { id, size: 42 },
            })
            .expect("send");

        let tagged = bus
            .events()
            .recv_timeout(Duration::from_secs(5))
            .expect("event must arrive");
        assert_eq!(tagged.side, PaneSide::Left);
        assert_eq!(tagged.tab, TabId(3));
        assert_eq!(tagged.event, WorkspaceEvent::DirectorySize { id, size: 42 });
    }
}
