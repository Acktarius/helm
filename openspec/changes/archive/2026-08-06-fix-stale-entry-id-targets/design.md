## Context

`EntryId` is a bare slot index into the listing table (`crates/helm-core/src/listing.rs`). It has no
generation tag, and `Session::rescan` rebuilds the table without preserving ids. ADR-0011 settles
what that means: ids are stable **within one enumeration**, and holders reconcile by epoch.

The reconciliation exists and is correct — `Tab::sync_enumeration_epoch`
(`workspace/tab.rs:283`) compares the tab's cached epoch against its session's and, on a mismatch,
drops the cursor and clears the selection. Its own doc comment states the hazard verbatim: without
it, a stale id "would silently alias whatever entry now occupies that same numeric slot in the
rebuilt table, rather than reporting 'gone' the way a genuinely stale id should."

The problem is **where it is reached from**. `sync_enumeration_epoch` is `pub(super)` and has exactly
one caller: `Workspace::active_tab_mut` (`workspace/cursor.rs:79`). That is the accessor cursor,
selection and navigation command bodies use. `Registry::dispatch` performs no pre-reconciliation of
its own, so a handler that never touches the mutable accessor never reconciles.

Target resolution is exactly such a handler path:

```rust
pub(crate) fn chosen_paths(&self) -> Result<Vec<VPath>> {
    let tab = self.column(self.active_side()).active();   // immutable — no reconciliation
    let session = tab.session();
    ...
}
```

`cursor_path` has the same shape. So between a `Rescan` landing and the next cursor/selection
command, `chosen_paths` and `cursor_path` read ids from the superseded enumeration and resolve them
against the rebuilt table.

**Reachability is routine, not adversarial.** `session.rs` escalates any watch batch containing a
`Rescan` (watcher overflow, watch loss, a backend error from `helm-vfs/src/local.rs`), and escalates
a `NotFound` race on any `Created`/`Modified` stat into a full rescan — which an editor writing then
removing a temp file, or a build churning a directory, produces in ordinary use. The user needs only
to press `F5`/`F8`/`Shift+Del` in that window.

Affected consumers: `file.copy`, `file.move`, `file.trash`, `file.delete_permanent`, `file.pack`,
`file.rename`, `file.copy_path`, `multi_rename`'s preview and commit, `view.open`, `file.edit`,
quick view — and `Query::CursorPath`, which reads through `cursor_path_snapshot`
(`dispatch.rs:1042`) with only a `&Workspace`.

## Goals / Non-Goals

**Goals:**

- A command may never resolve targets from ids belonging to a superseded enumeration. It refuses
  instead, with an error it already has.
- The command path and the read-only query path are fixed by the *same* mechanism, so they cannot
  drift apart later.
- The fix is provable by a test that would pass on aliased ids only by coincidence — see "the
  fixture must discriminate" below.

**Non-Goals:**

- Giving `EntryId` a generation tag. That is the other way to make stale ids fail loudly, it is a
  much larger change to the listing table and every holder, and ADR-0011 already chose
  reconcile-by-epoch. Not reopened here.
- Making the reconciliation eager/synchronous at the moment the `Rescan` lands. The existing lazy
  design is deliberate and documented; this change makes lazy safe rather than replacing it.
- Preserving cursor or selection across a rescan (by basename, say). That is a feature, not a
  safety fix, and it belongs to whoever wants it — the safety requirement is only that Helm must not
  act on the wrong file.
- The `select.toggle_size` job staleness window, which `workspace/selection.rs`'s module docs
  already scope out separately.

## Decisions

### 1. The staleness check is a read-only comparison, not a mutation

The tab already caches the epoch it last reconciled against. Comparing that field with
`session.enumeration_epoch()` answers "are these ids from the current enumeration?" without changing
anything. When they disagree, cursor and selection are treated as **absent** for the purpose of this
resolution, which falls through to the existing `CoreError::NothingChosen`.

**Amended during implementation (review finding 1): the comparison must happen under the table
lock, and the whole id set must resolve in one lock hold.** Comparing the epoch and *then*
resolving leaves a real window, not a theoretical one: `ListingSession::entry` takes the lock
separately once per id, and `rescan` installs the fresh table and bumps the epoch **while holding
that lock**. A reader that compares outside it can pass the guard and resolve against the
already-rebuilt table, and a rescan landing mid-loop can mix names from two enumerations into one
result set. So the check lives in `ListingSession::rows_within_epoch` — lock, compare, resolve all
ids, release — which is the read-side twin of `DirectorySizeHandle::apply`, and is what ADR-0011
means by re-checking "under the same lock acquisition as the write **or read** that uses it".
`Tab::rows_within_epoch` / `Tab::cursor_row_within_epoch` wrap it with the tab's cached epoch and
are the only way any reader should turn a tab's cursor or selection into something it acts on.

**Why not change `chosen_paths`/`cursor_path` to `&mut self` and call `active_tab_mut`?**

*This section originally rested on a claim that implementation proved false, and is corrected here
rather than left standing: it said `Query::CursorPath` could not be served by a `&mut self` resolver
because it only holds a `&Workspace`. That is true of the `cursor_path_snapshot` helper but **not**
of the query arm above it — `handle_query`/`handle_query_core` take `Option<&mut Workspace>`. The
`&mut self` route was therefore available. See Open Questions for the full correction.*

The decision stands on what is left, which is the part that always mattered:

- **A read must not mutate user-visible state.** Routing `Query::CursorPath` through a mutating
  resolver would let a repaint poll silently empty the user's selection as a side effect of being
  *looked at*. That is a worse property than the churn it saves.
- **A comparison is a smaller safety property than a mutation threaded through every caller.**
  `&mut` through `view.rs`, `edit.rs`, `quick_view.rs`, `multi_rename.rs` and the registry handlers
  is reviewable, but it spreads the change over a dozen sites and obscures the one line that
  actually makes anyone safe.

The mutation is not what makes anyone safe; the *refusal* is. Clearing is cleanup, and the existing
lazy path already does it on the next cursor or selection command.

### 2. The refusal reuses `CoreError::NothingChosen`

A superseded id is, for every purpose a caller has, an entry that is no longer there. `NothingChosen`
already means "nothing to act on" and every frontend already handles it — the desktop, the TUI and
`helm-cli` all render it today. A new variant would be a wire change (`helm-api` snapshot, generated
TypeScript, every shell's error mapping) for a distinction no caller can act on differently: in both
cases the correct response is "move the cursor and try again".

The cost is honest and worth stating: the user gets "nothing chosen" for a cursor they can *see* on
screen. That is the safe direction of the trade, and the pane re-queries and repaints from the
rebuilt listing anyway, so the visible cursor is about to move regardless.

### 3. `Query::CursorPath` collapses the refusal to `None`

`cursor_path_snapshot` already maps `NothingChosen` to `None`, with a doc comment explaining that
"no entry" is a legitimate answer for a read even though it is a refusal for a command. A stale
cursor therefore reads as absent, which is precisely correct, and required no special handling.

### 4. The tab's cached epoch gets a read-only accessor

The field is private with no reader outside `sync_enumeration_epoch`. Resolution needs to compare it,
so it needs a `pub(super)` getter. Keeping the *setter* side private preserves the invariant that
only `sync_enumeration_epoch` advances it.

### 5. The fixture must discriminate

A test where the entry at the aliased slot happens to still be the same file proves nothing — it
would pass against the bug. The fixture must be built so that after the rescan, the id previously
held by the cursor/selection resolves to a **different** file. The test then asserts the command is
refused and, for the destructive cases, that the wrongly-aliased file is **still on disk** — asserting
on the returned error alone would not catch a variant that refuses *and* submits.

## Risks / Trade-offs

- **[A user sees a cursor and is told nothing is chosen]** → Only in the window between a rescan and
  the next cursor movement, and any arrow key clears it. The alternative is acting on the wrong file.
  Refusing is the only defensible direction for a destructive command.
- **[The check is cheap but easy to forget at a third resolver added later]** → Both resolvers live
  in the same `impl` block in `commands.rs` and will carry a comment tying them to ADR-0011. A future
  resolver that reads cursor or selection without the check reintroduces the defect, and nothing
  structural prevents that. Worth a guard test that fails if a new `pub(crate)` resolver reads
  `tab.cursor()` or `tab.selection()` outside the checked helpers — noted, not required.
- **[The lazy clear still leaves stale state readable through other accessors]** → In scope here is
  target resolution. Window queries decorate rows from the tab's selection too; those are display
  concerns that repaint from the rebuilt listing, not actions taken on files. Called out so the
  boundary is deliberate rather than assumed.
- **[Tests that construct a rescan may be timing-dependent]** → The listing session is asynchronous.
  Tests must poll on the epoch actually advancing rather than sleeping, per `AGENTS.md` ("assert
  work, not wall-clock").

## Migration Plan

None required. No persisted format, no wire shape and no public API changes; the only behavioural
change is a refusal replacing an incorrect action. Rollback is reverting the commit.

## Open Questions

- ~~Should the command path *also* clear eagerly, so the pane's selection visibly empties at the moment
  a stale command is refused rather than on the next cursor move?~~ **Resolved during implementation:
  no.** The refusal is what makes anyone safe, and it is proved by test at both the resolver and the
  dispatch level; clearing adds no safety on top of it. Eager clearing would cost `&mut self` on both
  resolvers, which is the churn decision 1 rejected — and worse, it would put the mutation on
  `Query::CursorPath`, making a *read* silently empty a user's selection as a side effect of a
  repaint poll. The existing lazy clear already fires on the next cursor or selection command
  (`active_tab_mut`), which is also where the paired `select.toggle_size` cancellation lives, so
  eager clearing at a read site would have to duplicate that coupling too. Recovery is one keystroke
  and is covered by test ("A moved cursor makes the pane usable again").

- **Correction to decision 1's stated reason, found during implementation.** "`Query::CursorPath`
  resolves through `cursor_path` with a `&Workspace`" is true of the helper
  (`dispatch::cursor_path_snapshot(workspace: &Workspace)`) but *not* of the query arm above it:
  `handle_query`/`handle_query_core` take `Option<&mut Workspace>`, so the `Query::CursorPath` arm
  does hold `&mut Workspace` and could have called a `&mut self` resolver. The other three
  cursor-path consumers (`Workspace::open_view`, `edit_file`, `sync_quick_view`) already take
  `&mut self` as well, so the churn argument is weaker than written. The decision itself is
  unaffected and stands on the remaining ground: a read must not mutate user-visible state, and a
  comparison is a smaller, more reviewable safety property than a mutation threaded through every
  caller.
