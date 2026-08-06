## Context

`fix-stale-entry-id-targets` established the shape this change applies:

- **Read side.** `ListingSession::rows_within_epoch(expected, ids)` takes the table lock once,
  compares the caller's epoch against the session's, resolves the whole id set, and releases. A
  superseded id resolves to nothing, so the command refuses with `CoreError::NothingChosen`.
- **Write side.** `ListingSession::resolve_basenames(names) -> (Vec<Option<EntryId>>, u64)` returns
  the ids **and the epoch they belong to** from one lock hold; `Tab::adopt_epoch_of(epoch)` files
  them together, clearing on a mismatch.

That write-side rule was applied only to the basename paths. The view-based sites still do:

```rust
let tab = self.active_tab_mut();          // reads the epoch, unlocked; clears on mismatch
let ids = tab.session().view_ids();       // takes the table lock, separately
sel::select(tab.selection_mut(), ids);    // files ids under the epoch read BEFORE the lock
```

A `Rescan` committing between those two lines leaves current ids under a stale cached epoch. The
readers then refuse them — a false refusal for a selection or cursor the user can see.

The affected sites, measured:

| Site | Resolution |
|---|---|
| `selection.rs` `select_by_pattern` | `session().matching_view_ids(pattern)` |
| `selection.rs` `deselect_by_pattern` | `session().matching_view_ids(pattern)` |
| `selection.rs` `invert_selection` | `session().view_ids()` |
| `selection.rs` `select_all` | `session().view_ids()` |
| `cursor.rs` `land_cursor_at` | `session().id_at(target)` |

`land_cursor_at` matters most: it is the choke point every relative move, absolute jump and
`select.toggle` advance already funnels through, so one fix covers all of them.

**`toggle_selection` is already correct and must not be "fixed".** It reads `tab.cursor()` — an id
the tab already holds, filed under the tab's own epoch by a previous `land_cursor_at` — and takes no
table lock at all. There is no second acquisition to make atomic. Verify this rather than assuming
it; the finding text lists it, and the finding text is approximate on this point.

**`toggle_selection_and_size` was already fixed** in the F60 change's final round and routes through
`cursor_row_within_epoch`. It is not in scope here.

## Goals / Non-Goals

**Goals:**

- No production path resolves a view id outside a lock hold that also yields the epoch that id
  belongs to.
- The write-side rule becomes uniform, and the docs and spec that currently carve these sites out
  stop doing so.
- The change is provable by a test that fails against the current split-resolution shape.

**Non-Goals:**

- Changing the refusal shape, `EntryId`, or the read-side guard.
- Making the reconciliation eager. The lazy clear stays; this makes lazy safe at these sites the same
  way F60 did at the others.
- `toggle_selection` and `toggle_selection_and_size` (see above).
- The `select.toggle_size` background job's own staleness, which `workspace/selection.rs`'s module
  docs scope out separately and which compares epochs under the table lock at its write site already.

## Decisions

### 1. Add view-id resolvers that report their epoch, rather than making callers read it

The new methods mirror `resolve_basenames`: acquire the table lock once, load the epoch **inside**
that hold, resolve, release, return both. `rescan` installs the fresh table and bumps the epoch under
the same guard, so a reader holding the lock observes either (old table, old epoch) or (new table,
new epoch) — never a mix. That property is what makes the pairing sound, and it is already relied on
by `rows_within_epoch` and `resolve_basenames`.

**Why not have the caller read the epoch under a lock it takes itself?** `ListingSession` owns the
lock and does not expose it; leaking it to `workspace` would let a future caller hold it across
arbitrary work. The existing precedent keeps the lock inside the session and hands back a consistent
pair, and there is no reason to diverge from it.

### 2. Shape the API to what the call sites actually need, not one general method

Three call shapes exist — all ids, pattern-matched ids, one id at an index. A single general "resolve
under lock" taking a closure would let a caller run arbitrary work inside the lock hold, which is the
mistake `resolve_basenames`'s doc explicitly guards against (it records that a nested scan measured
686 ms of continuous hold on a 20k-entry restore). Prefer narrow methods whose lock hold is bounded
by construction. If two of the three collapse naturally, collapse them; do not invent a fourth
abstraction to avoid a little repetition.

### 3. `land_cursor_at` files the epoch even when the index no longer resolves

Its documented contract is "no-op rather than a panic or a stale cursor" when the view has changed
under it. Adopting the epoch is still correct in that case — the tab has observed that enumeration —
but decide explicitly whether a `None` result should adopt or leave the tab as it was, and write down
why. Getting this wrong in the adopt-always direction risks marking a tab current while its cursor
still belongs to an older enumeration, which would be an alias, not a refusal.

### 4. The docs and spec lose the carve-out in the same change as the code

`Tab::adopt_epoch_of`'s doc currently names these exact sites as deliberately uncovered, and the
`selection-model` spec's write-side requirement exempts them in its final paragraph. Both must change
with the code. This area has already had three separate corrections of docs claiming more than the
code enforced; leaving a doc claiming *less* is the same defect mirrored, and it would tell the next
contributor that a rule they must follow does not apply to them.

## Risks / Trade-offs

- **[Lock-hold regression]** → `resolve_basenames` shipped an O(names × view) nested scan that
  measured 686 ms at 20k×20k and had to be fixed to one pass. `view_ids`/`matching_view_ids` are
  already single passes; keep them that way, and do not let the epoch read add a second traversal.
- **[A test that cannot fail]** → The window is nanoseconds for a one-shot command, so a test that
  merely runs the command proves nothing. The proof has to force the interleaving — the F60 change's
  gated `VfsProvider` wrapper (parking exactly one `list` while an emitter thread lands the rescan) is
  the working precedent, and it lives in `workspace/find.rs`'s test module. Reuse that technique.
- **[Fixing `toggle_selection` by mistake]** → It has no second lock acquisition. "Converting" it
  would add an epoch adoption where none is needed, and could mark a tab current on a path that never
  consulted the table.
- **[Scope drift]** → Five call sites and a small session API. If it starts touching the read side,
  `EntryId`, or the size-job path, stop.

## Migration Plan

None. No persisted format, no wire shape, no public API outside the crate. Rollback is reverting the
commit.

## Open Questions

- Should the old split accessors (`view_ids`, `matching_view_ids`, `id_at`) be deleted once they have
  no production caller, or kept for tests with corrected docs? The F60 change kept
  `themeOptionIndex`/`keymapPresetIndex`'s equivalents as test helpers and said so in their docs —
  after first deleting one and having the tests catch it. Check the test callers before deciding.
