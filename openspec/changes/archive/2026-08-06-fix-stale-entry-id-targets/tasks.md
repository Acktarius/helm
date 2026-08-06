## 1. Prove the defect

- [x] 1.1 Write a failing test that dispatches `file.delete_permanent` against a workspace whose active tab has been re-enumerated by a `Rescan`, with a **discriminating** fixture: the entry id the cursor held must, after the rescan, name a *different* file. Assert on the file system — the wrongly-aliased file is deleted — so the test cannot be satisfied by an error-shape assertion alone. Verify it is RED for the aliasing reason, not for a fixture or timing reason
  - `a_permanent_delete_after_a_rescan_refuses_and_leaves_the_aliased_file_on_disk`
    (`crates/helm-core/tests/file_commands.rs`). RED: `beta.txt` was **deleted** while the cursor
    was on `gamma.log`. Discrimination is asserted in-test by `discriminating_alias`, which reads
    the provider's own enumeration order before and after the rescan (ids are handed out in that
    order by `ListingTable::enumerate`) and fails if the slot names the same entry both times.
- [x] 1.2 Add the same proof for a non-destructive path (`file.copy` sources, or `Query::CursorPath`), so the defect is shown to be in the shared resolver rather than in one handler
  - `a_copy_after_a_rescan_resolves_no_sources_and_submits_no_job` (selection, not cursor) and
    `the_cursor_path_query_reports_absence_after_a_rescan_and_agrees_with_copy_path`. RED: the copy
    landed `nested` + `alpha.txt` in the other pane; the query answered `/left/beta.txt`.
  - Resolver-level twin with a direct id assertion:
    `workspace::commands::tests::target_resolution_refuses_ids_from_a_superseded_enumeration`.

## 2. Refuse superseded ids

- [x] 2.1 Add a read-only accessor on `Tab` for the cached enumeration epoch, keeping the field and its advancement private to `sync_enumeration_epoch`
  - **Superseded by review finding 1 (atomicity).** A bare epoch getter can only be compared
    *outside* the table lock, which leaves the aliasing window open (see below), so `Tab` exposes
    the epoch-checked *resolution* instead: `Tab::rows_within_epoch` / `Tab::cursor_row_within_epoch`
    (`workspace/tab.rs`), both `pub(super)`, delegating to `ListingSession::rows_within_epoch`.
    The cached epoch itself stays private and is still advanced only by `sync_enumeration_epoch`
    and `apply_navigation` — the intent of 2.1, by a shape that can actually be made atomic.
- [x] 2.2 In `Workspace::chosen_paths` and `Workspace::cursor_path`, treat cursor and selection as absent when the tab's cached epoch differs from `session.enumeration_epoch()`, so resolution falls through to the existing `CoreError::NothingChosen`; do not change either signature
  - Both resolve through the `Tab` methods above, which compare the epoch **under the same
    acquisition of the table lock as the read** (ADR-0011's actual wording), and resolve the whole
    id set in one lock hold. Signatures unchanged; no caller changed.
  - Review finding 1: comparing before resolving is not enough. `ListingSession::entry` takes the
    lock separately *per id*, and `rescan` installs the fresh table and bumps the epoch while
    holding that lock — so a reader that compared outside it could pass the guard and then resolve
    against the already-rebuilt table, and a rescan landing mid-loop could mix names from two
    enumerations into one result. `ListingSession::rows_within_epoch` closes both.
- [x] 2.3 Comment both sites with the ADR-0011 rule they enforce, so a future third resolver has the reason in front of it
- [x] 2.4 Decide and record whether the command path should *also* clear eagerly (design.md's open question); if not, say why the lazy clear is sufficient
  - Decided **no**; recorded in `design.md`'s Open Questions.

## 3. Cover the consumers

- [x] 3.1 Test that `Query::CursorPath` reports absence rather than an aliased path under the same condition, and that the query and `file.copy_path` agree
- [x] 3.2 Test the recovery path: after a cursor command lands the cursor, a file command resolves and submits normally — the refusal must be transient, not a pane that stays dead
  - `a_cursor_command_after_a_rescan_makes_the_pane_usable_again` and
    `workspace::commands::tests::resolution_recovers_once_a_cursor_command_reconciles_the_tab`.
- [x] 3.3 Confirm the remaining consumers reach the same guard rather than a second copy of it: `file.move`, `file.trash`, `file.pack`, `file.rename`, multi-rename preview/apply, `view.open`, `file.edit`, quick view
  - Confirmed by enumerating every caller of the two resolvers: `chosen_paths` — `file.copy`,
    `file.move`, `file.delete_permanent`, `file.trash`, `file.pack` (`workspace/commands.rs`),
    multi-rename preview and apply (`workspace/multi_rename.rs`); `cursor_path` — `file.copy_path`,
    `file.rename` (`workspace/commands.rs`), `view.open` (`workspace/view.rs`), `file.edit`
    (`workspace/edit.rs`), quick view (`workspace/quick_view.rs`), `Query::CursorPath`
    (`dispatch.rs::cursor_path_snapshot`).
  - **Incomplete as first written** — see 3.4, 3.7, 3.8: the sweep covered the two *file-target*
    resolvers the change named and missed three other readers that turn an id into a target
    (`navigation.rs`, `session_persist.rs`, `selection.rs`). The final claim, in
    `Tab::rows_within_epoch`'s doc, now enumerates the covered readers AND names the two
    deliberately-uncovered display/bookkeeping readers (`cursor::view_index`,
    `panel.toggle_hidden`'s cursor drop) rather than asserting an absolute that kept being false.
- [x] 3.4 (review finding 2) `nav.enter` / `nav.open_in_other_pane` reach the same guard
  - `navigation.rs`'s `cursor_target` and `cursor_archive_path` resolved the cursor id raw and
    walked into the aliased directory (or mounted an archive the user never picked). Both now use
    `Tab::cursor_row_within_epoch`. The guard lives on `Tab` precisely because
    `open_in_other_pane` reads the **inactive** pane's cursor, which an `active_side()`-scoped
    helper could not have covered. Tests:
    `nav_enter_refuses_a_cursor_id_from_a_superseded_enumeration` and
    `nav_open_in_other_pane_refuses_a_superseded_cursor_in_the_inactive_pane`.
- [x] 3.5 (review finding 3) No false refusal for a selection the user can see
  - `find.feed_to_listbox` inserted freshly-resolved ids via `column_mut(side).active_mut()`,
    leaving current ids under a stale cached epoch, so the guard then refused a visibly-ticked
    selection. Now `active_tab_mut()` — reconcile first, then resolve and insert. Test:
    `feed_to_listbox_after_a_rescan_produces_a_selection_file_commands_can_act_on`, whose
    discriminating assertion is `chosen_paths`: the selection *displays* correctly either way.
  - `find.jump` has the identical shape with a wider window — it spins up to five seconds after
    `navigate_tab`, and `session.rs` escalates a `NotFound` stat race into a `Rescan`.
  - **Correction (round 3):** the first draft of this line claimed no test was constructible and
    blamed a missing testkit latency fault. That was wrong — `FaultRule::delay` and
    `FaultRule::hang` both exist. They are nonetheless unusable here (`FakeVfs::check` holds the
    fault-schedule mutex across `HangGate::await_release`, so hanging `list` also blocks the watch
    worker's rescan — a deadlock, not a window; and `delay` only charges a `TestClock`). A test
    IS constructible without them, and now exists:
    `find_jump_leaves_the_cursor_usable_when_a_rescan_lands_during_its_wait` gates the
    destination's first `list` through a small in-test `VfsProvider` wrapper that parks exactly
    one call, so the rescan lands inside the jump's wait deterministically. It found a real
    remaining gap — see 3.6.
- [x] 3.6 (found by 3.5's test) The **basename** write paths record the enumeration their ids came from
  - Reconciling and then resolving is not enough: `active_tab_mut()` reads the epoch, and the
    basename→id scan then took the table lock again, so a `Rescan` committing in between filed a
    CURRENT id under a STALE cached epoch — and the read guard refused a cursor the user could
    see. Reproducible on every run once the enumeration is parked.
  - Closed **for the basename write paths** by `ListingSession::resolve_basenames`, which returns
    the ids **and the epoch they belong to** from one lock hold, plus `Tab::adopt_epoch_of` /
    `set_cursor_to_basename` / `select_basenames`. Both find paths and the restore rebind
    (`Tab::try_rebind_pending`) go through it; `entry_id_named` and `find_id_by_basename` are
    deleted, so no basename→id resolution outside this path remains.
  - **Scope, stated precisely:** seven other write sites still reconcile and then resolve under a
    separate lock — `workspace/selection.rs` (`select.toggle`, `select.pattern`,
    `select.pattern_deselect`, `select.invert`, `select.all`, `select.toggle_size`) and
    `workspace/cursor.rs`'s `land_cursor_at` (every cursor movement). Same shape, same mechanism.
    **Deliberately not converted here.** They produce a false refusal, never an alias; it
    self-heals on the next cursor or selection command; and their window is nanoseconds because
    they are one-shot commands, whereas `find.jump` spins on the table lock ~11k times and so hits
    it every run. Converting seven more sites inside a blocker fix is scope creep; filed as its
    own finding. `Tab::adopt_epoch_of`'s doc says the same, so the code does not read as claiming
    a rule it does not enforce.
  - The residual window on the converted paths is now only "a rescan lands after the write", which
    leaves cached < epoch: the read guard refuses — safe direction, one keystroke to recover.

- [x] 3.7 (review finding, round 3) The session snapshot persists no aliased basenames
  - `session_persist::capture_tab` resolved cursor and selection with `session().entry()`, so in
    the stale window it wrote the ALIASED names to the session store. That is worse than leaking
    past the guard: on the next launch `try_rebind_pending` binds those names to live ids in a
    current epoch, leaving nothing to refuse, so `chosen_paths` resolves them and a destructive
    command acts on files the user never chose — a transient window converted into a persisted
    one. Trigger is wide: `mark_session_dirty` fires from `navigate_tab` and `capture_session`
    captures BOTH columns, so navigating the *other* pane is enough.
  - Now routed through `Tab::cursor_row_within_epoch` / `rows_within_epoch`, recording `None` /
    `[]` when the epoch is stale. Test:
    `a_session_snapshot_after_a_rescan_persists_no_aliased_names`, red before the fix with
    `cursor_name = Some("b.txt")` for a user who chose `c.txt`.
  - This was the last non-test reader holding tab ids across time. With it fixed, the
    `selection-model` MODIFIED requirement ("the reset MUST hold for **every** reader"), 3.3's
    "no non-test code outside the two resolvers", and `Tab::rows_within_epoch`'s doc claim are all
    true rather than nearly true.

- [x] 3.8 (final review) `select.toggle_size`'s recursive walk resolves through the guard
  - `workspace/selection.rs`'s `toggle_selection_and_size` resolved the cursor id with
    `session().entry(id)` and turned it into a `VPath` that a background thread walks
    **recursively** — the one place in the change's neighbourhood where the failure direction was
    an ALIAS (sizing a directory the user never pointed at), not a refusal, and therefore the one
    exception to F65's blanket "false refusal only". Fixed rather than documented because it was a
    single call site: `tab.cursor_row_within_epoch()`, whose `None` lands on the existing
    "cursor is not a directory" path that already starts no job. The `sel::toggle` above it is
    unchanged and still files the id under the tab's cached epoch, so a stale one is refused by
    readers rather than resolved.
- [x] 3.9 (final review) The "drop rather than merge" clause has a test behind it
  - `feed_to_listbox_after_a_rescan_…` now seeds a selection BEFORE the rescan, on a fixture where
    that id aliases a non-hit file (`y.dat`) after the rescan's shift, and asserts both the
    resulting selection and `chosen_paths`.
  - **The mutation the review proposed does not die, and the reason matters:** removing
    `selection.clear()` from `Tab::adopt_epoch_of` leaves the suite green even with the seeded
    selection, because both find callers arrive via `Workspace::active_tab_mut`, whose
    `sync_enumeration_epoch` has already cleared and adopted — so the epochs match and
    `adopt_epoch_of` is a no-op on that path. Removing the clear from `sync_enumeration_epoch`
    instead turns the new test red with `["a.txt", "b.txt", "y.dat"]`: the spec clause IS now
    covered, by the line that actually enforces it. `adopt_epoch_of`'s clear is retained as the
    backstop for the reconcile→resolve race (the same window the gated `find.jump` test drives for
    the cursor), and its doc now says so rather than implying it is the primary enforcement.

## 4. Verification and closeout

- [x] 4.1 `cargo test --workspace`, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -D warnings`; confirm the `helm-api` snapshot is untouched (no wire change is intended)
  - `cargo test -p helm-core` 0 (682 lib tests); `cargo fmt --all --check` 0; `cargo clippy
    --workspace --all-targets -- -D warnings` 0; `cargo test --workspace` 101 from the two
    `helm-desktop --test events` failures filed as **F62** — they reproduce identically on a
    pristine `master` worktree (real-filesystem watcher timing, unrelated).
  - `helm-api` untouched: `git status --porcelain crates/helm-api/` empty, no `.snap.new`,
    `public_api_schema_snapshot` passes.
- [x] 4.2 Resolve finding **F60** with evidence, and check whether F60's sibling hazards named in `workspace/selection.rs`'s module docs (the `select.toggle_size` window) are unchanged and still correctly scoped out
  - Sibling hazard checked and unchanged: `selection.rs`'s module docs record that the size-job
    aliasing is closed **at the write site** (`DirectorySizeHandle::apply` compares epochs under the
    table lock), leaving only the `SizeJobHandle` cancellation as an efficiency concern. Neither is
    touched by this change, and both remain correctly scoped out.
- [x] 4.3 ADR: none expected — this conforms to ADR-0011 rather than amending it. Confirm and stamp "No ADR — non-architectural change" in the proposal if that holds
  - Holds: ADR-0011 already requires holders to "re-check [the epoch] under the same lock
    acquisition as the write **or read** that uses it". This change adds the missing read-side
    check; it does not change the decision.
