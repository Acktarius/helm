//! Per-tab directory history (Task 5.5): back/forward stacks of `VPath`.
//!
//! `docs/ARCHITECTURE.md`'s workspace-session spec: "Navigating pushes the
//! previous path onto back and clears forward; going back moves the current
//! path to forward." [`History`] holds the two stacks; it never opens a
//! session or resolves a path itself — [`super::tab::Tab::apply_navigation`]
//! is the only caller, and only after a new session has already opened
//! successfully (see that method's doc comment for why the ordering
//! matters).

use helm_vfs::VPath;

/// Which stack (if any) a navigation's previous path should land on.
///
/// Every `Tab` navigation funnels through one of these, so "what history
/// does to a navigation" is decided in exactly one place
/// ([`History::record`]) rather than re-implemented at each call site.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HistoryMode {
    /// An ordinary navigation (enter/parent/root/swap/hotlist/open-in-other-
    /// pane/...): push the previous path onto `back`, clear `forward`.
    Push,
    /// A `nav.history_back` navigation: the previous path goes onto
    /// `forward` (so a subsequent `nav.history_forward` returns to it);
    /// `back`'s top entry — the one just navigated to — was already
    /// consumed by [`History::peek_back`]'s caller and is popped here.
    Back,
    /// A `nav.history_forward` navigation: the mirror image of `Back`.
    Forward,
    /// A refresh: re-opens the same path. Not a navigation as far as
    /// history is concerned — neither stack changes.
    Refresh,
}

/// Per-tab back/forward directory history.
///
/// Starts empty for a freshly opened or duplicated tab: there is no
/// "previous path" until the tab has navigated at least once.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct History {
    back: Vec<VPath>,
    forward: Vec<VPath>,
}

impl History {
    pub(super) fn new() -> Self {
        Self::default()
    }

    /// Seed both stacks from a restored session snapshot (oldest-first,
    /// matching [`Self::back`] / [`Self::forward`] storage).
    pub(super) fn from_stacks(back: Vec<VPath>, forward: Vec<VPath>) -> Self {
        Self { back, forward }
    }

    /// The back stack, oldest first — `back.last()` is what `nav.history_back`
    /// would navigate to next.
    pub fn back(&self) -> &[VPath] {
        &self.back
    }

    /// The forward stack, oldest first — `forward.last()` is what
    /// `nav.history_forward` would navigate to next.
    pub fn forward(&self) -> &[VPath] {
        &self.forward
    }

    /// The path a `nav.history_back` navigation would target, without
    /// mutating anything. `None` means the back stack is empty — the
    /// caller's cue to no-op rather than attempt a navigation.
    pub(super) fn peek_back(&self) -> Option<&VPath> {
        self.back.last()
    }

    /// The path a `nav.history_forward` navigation would target. See
    /// [`Self::peek_back`].
    pub(super) fn peek_forward(&self) -> Option<&VPath> {
        self.forward.last()
    }

    /// Apply `mode`'s bookkeeping for a navigation away from `previous_path`
    /// that has ALREADY succeeded (a new session is already open) — this
    /// method only ever runs after that, so it never needs to undo itself.
    ///
    /// `Back`/`Forward` pop the stack `peek_back`/`peek_forward` already
    /// read from, rather than popping eagerly before the navigation was
    /// known to succeed — a failed navigation must leave history exactly as
    /// it was, same as it leaves the tab's path and session untouched.
    pub(super) fn record(&mut self, previous_path: VPath, mode: HistoryMode) {
        match mode {
            HistoryMode::Push => {
                self.back.push(previous_path);
                self.forward.clear();
            }
            HistoryMode::Back => {
                self.back.pop();
                self.forward.push(previous_path);
            }
            HistoryMode::Forward => {
                self.forward.pop();
                self.back.push(previous_path);
            }
            HistoryMode::Refresh => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vp(s: &str) -> VPath {
        VPath::parse(s).expect("valid test path")
    }

    #[test]
    fn a_fresh_history_has_empty_stacks() {
        let history = History::new();
        assert!(history.back().is_empty());
        assert!(history.forward().is_empty());
        assert_eq!(history.peek_back(), None);
        assert_eq!(history.peek_forward(), None);
    }

    /// workspace-session spec: "Navigating pushes the previous path onto
    /// back and clears forward."
    #[test]
    fn push_appends_to_back_and_clears_forward() {
        let mut history = History::new();
        history.record(vp("/a"), HistoryMode::Push);
        assert_eq!(history.back(), &[vp("/a")]);

        // Seed a forward entry the way `Back` would, then push again: the
        // forward stack must be cleared by the new ordinary navigation.
        history.record(vp("/b"), HistoryMode::Back);
        assert_eq!(history.forward(), &[vp("/b")]);

        history.record(vp("/c"), HistoryMode::Push);
        assert!(
            history.forward().is_empty(),
            "a fresh navigation must clear the forward stack"
        );
        assert_eq!(
            history.back(),
            &[vp("/c")],
            "the earlier `Back` already popped `/a` off the back stack"
        );
    }

    /// workspace-session spec scenario: `/a` → `/b` → back reports `/a`,
    /// with `/b` on the forward stack.
    #[test]
    fn back_moves_the_current_path_to_forward_and_pops_back() {
        let mut history = History::new();
        history.record(vp("/a"), HistoryMode::Push); // now at /b, back=[/a]
        assert_eq!(history.peek_back(), Some(&vp("/a")));

        // Simulate the actual "go back" transition: previous path (/b) is
        // recorded, target (/a) is what the caller already read via peek.
        history.record(vp("/b"), HistoryMode::Back);
        assert!(
            history.back().is_empty(),
            "back's top entry must be consumed"
        );
        assert_eq!(history.forward(), &[vp("/b")]);
    }

    /// workspace-session spec scenario: going back then navigating
    /// elsewhere leaves the forward stack empty.
    #[test]
    fn navigating_after_going_back_clears_forward_again() {
        let mut history = History::new();
        history.record(vp("/a"), HistoryMode::Push); // at /b
        history.record(vp("/b"), HistoryMode::Back); // at /a, forward=[/b]
        assert_eq!(history.forward(), &[vp("/b")]);

        history.record(vp("/a"), HistoryMode::Push); // navigate elsewhere from /a
        assert!(
            history.forward().is_empty(),
            "a navigation after going back must clear the forward stack, not \
             leave the stale entry from before"
        );
    }

    #[test]
    fn forward_moves_the_current_path_to_back_and_pops_forward() {
        let mut history = History::new();
        history.record(vp("/a"), HistoryMode::Push); // at /b, back=[/a]
        history.record(vp("/b"), HistoryMode::Back); // at /a, forward=[/b]

        history.record(vp("/a"), HistoryMode::Forward); // at /b again
        assert!(
            history.forward().is_empty(),
            "forward's top entry must be consumed"
        );
        assert_eq!(history.back(), &[vp("/a")]);
    }

    #[test]
    fn refresh_leaves_both_stacks_untouched() {
        let mut history = History::new();
        history.record(vp("/a"), HistoryMode::Push);
        let before = history.clone();

        history.record(vp("/b"), HistoryMode::Refresh);
        assert_eq!(history, before, "a refresh must not touch either stack");
    }
}
