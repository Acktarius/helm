## Why

`fix-stale-entry-id-targets` closed the alias hazard: no command can act on an `EntryId` from a
superseded enumeration. It closed it for the *read* side everywhere, and for the *write* side only on
the paths that resolve entries by basename (session restore, `find.jump`, `find.feed_to_listbox`).

The view-based write sites were left as they were, and they still read the tab's enumeration epoch
through `Workspace::active_tab_mut` — an unlocked atomic load — and then take the table lock
*separately* to obtain the ids. A `Rescan` committing between those two steps files **current ids
under a stale epoch**, and every epoch-checked reader then refuses them.

The user-visible result: `Ctrl+A`, `Num +/-/*` or an arrow key appears to work — rows highlight, the
cursor moves — and the very next `F5` or `Shift+Del` answers *nothing chosen* for a selection they
can see on screen. It recovers on the next cursor command, which makes it maddening rather than
dangerous.

This is filed as **F65**, and it was deliberately excluded from the F60 change: that was a blocker
data-loss fix, and converting seven more call sites would have widened it past the point where its
safety property stayed reviewable. The exclusion is written into `Tab::adopt_epoch_of`'s doc and into
the `selection-model` spec. This change removes it.

**This is not a data-loss fix.** The alias direction is unreachable at these sites and was proven so
during the F60 final review: each calls `active_tab_mut()` first, which sets `cached := E(t0)` and
clears on mismatch, then takes the table lock at `t1 > t0`, so every id it stores belongs to
`E(t1) ≥ cached`. With a monotone epoch and readers accepting only on equality, the three collapse to
equal. What is left is the false refusal, and that is what this closes.

## What Changes

- **The view-based resolvers return the epoch their ids came from**, obtained in the same lock hold:
  new `ListingSession` methods alongside `resolve_basenames`, which already does exactly this for
  names.
- **The selection and cursor write sites file ids and epoch together** through the existing
  `Tab::adopt_epoch_of`, instead of reconciling first and resolving second: `select.pattern`,
  `select.pattern_deselect`, `select.invert`, `select.all`, and every cursor movement via
  `land_cursor_at`.
- **The old split accessors lose their production callers.** Whether they are deleted or kept for
  tests is an implementation decision (`resolve_basenames`'s twins were kept as test helpers with
  corrected docs); what matters is that no production path resolves view ids outside the single-lock
  call.
- **The carve-out is removed from the spec and from `adopt_epoch_of`'s doc**, which currently name
  these sites as deliberately-not-covered. After this change the write-side rule is uniform, and the
  docs must say so without the exception — the third time in this area that a doc claiming more than
  the code enforced had to be corrected, so the direction of the fix matters.

**Not changing:** the read side (already uniform), the refusal shape (`CoreError::NothingChosen`),
`EntryId`'s representation, and the lazy clear in `sync_enumeration_epoch`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `selection-model`: the write-side requirement introduced by `fix-stale-entry-id-targets` currently
  scopes itself to the basename paths and explicitly exempts the cursor and selection commands. That
  exemption is removed, so the requirement governs every write of a resolved id.

## Impact

- **`crates/helm-core/src/session.rs`** — view-id resolution that also reports the epoch, one lock
  hold, following `resolve_basenames`.
- **`crates/helm-core/src/workspace/selection.rs`** — four commands.
- **`crates/helm-core/src/workspace/cursor.rs`** — `land_cursor_at`, the choke point every relative
  move, absolute jump and `select.toggle` advance already shares.
- **Not changed**: `helm-api` (no wire change), `EntryId`, the read-side guard.
- **Findings**: closes **F65**.
- **Governing decision**: ADR-0011, same as the change this completes.
