## 1. Prove the defect

- [x] 1.1 Write a failing test that shows a view-based write filing current ids under a stale epoch: force a `Rescan` to commit between the command reading the tab's enumeration and resolving its ids, then assert `chosen_paths` refuses a selection the command just made. Reuse the gated-`VfsProvider` technique from `workspace/find.rs`'s test module (park exactly one `list`; parking all of them deadlocks the rescan). Verify RED for the interleaving, not for a fixture or timing accident
- [x] 1.2 Add the cursor twin of the same proof via `land_cursor_at`, so the defect is shown at both shapes rather than only in the selection commands
  - **Which mutation is the red, precisely.** Reverting a site to the literal
    pre-fix two-step also removes the resolver that fires the test's interleave
    hook, so the test fails with `the interleave hook never ran` — a tautology
    about its own scaffolding. The faithful demonstration keeps the resolver and
    drops the `adopt_epoch_of` call: that reds with `NothingChosen` at both the
    selection shape (`select_all_survives_…`) and the cursor shape
    (`a_landed_cursor_survives_…`), which is the defect. Established by the
    reviewer, who ran all three mutations.

## 2. Resolve ids and epoch together

- [x] 2.1 Add `ListingSession` methods that return the resolved view ids **and** the epoch they belong to from one lock hold, following `resolve_basenames`: all ids, pattern-matched ids, and the id at an index. Keep each a single pass — `resolve_basenames` shipped a nested scan that measured 686 ms at 20k×20k before it was fixed
- [x] 2.2 Convert `select_by_pattern`, `deselect_by_pattern`, `invert_selection` and `select_all` to file ids and epoch together via `Tab::adopt_epoch_of`
- [x] 2.3 Convert `land_cursor_at`, which is the choke point every relative move, absolute jump and `select.toggle` advance already shares. Decide explicitly what happens when the index no longer resolves — its contract is "no-op rather than a panic or a stale cursor" — and record why adopting (or not adopting) the epoch there is correct
- [x] 2.4 Confirm `toggle_selection` needs no change: it stores an id the tab already holds and takes no table lock, so there is no second acquisition to make atomic. Do not convert it. Say how you established this
- [x] 2.5 Decide the fate of the now-caller-less split accessors (`view_ids`, `matching_view_ids`, `id_at`) — deleted, or kept as test helpers with docs that say so. Check the test callers first

## 3. Make the docs and the spec match the code

- [x] 3.1 Remove the carve-out from `Tab::adopt_epoch_of`'s doc, which currently names these exact sites as deliberately uncovered and explains why that was tolerable
- [x] 3.2 State the rule the code now enforces, and — following this area's history — enumerate what is covered rather than asserting an absolute. Three separate doc corrections have already been needed here for claims that outran the code
- [x] 3.3 Check no other doc, comment or evidence file still describes the old exemption (`workspace/selection.rs` module docs, `workspace/cursor.rs`, the archived F60 change's notes are historical and stay as they are)

## 4. Verification and closeout

- [x] 4.1 `cargo test --workspace`, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -D warnings`; confirm the `helm-api` snapshot is untouched
- [x] 4.2 Run the new tests repeatedly (10+) — a race test that passes once proves less than a race test that passes every time for the right reason
- [x] 4.3 Resolve finding **F65** with evidence
