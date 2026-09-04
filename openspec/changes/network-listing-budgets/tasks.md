## 1. Wire contract

- [x] 1.1 Add `Stalled` and `Cancelled` to `helm_api::EnumerationPhase`, with round-trip tests proving each phase serializes and deserializes unchanged and that `Stalled`/`Cancelled` carry no `listing_error` and `Stalled` is not `complete`
- [x] 1.2 Add the `Command::CancelListing` mutation variant to `helm-api` and prove it appears in the public schema snapshot
- [x] 1.3 Refresh the committed API schema snapshot and confirm the snapshot test passes on the new surface

## 2. Core threshold policy

- [x] 2.1 Re-cut `ListingDeadlinePolicy`: remove `first_batch_by`, rename/repoint `slow_after` as the indicator threshold defaulting to 500 ms, add `stall_after`, and add `ListingBudgets { local, network }` with 1 s / 5 s stall defaults — clock-injected tests only. Add `Stalled`/`Cancelled` to the core `#[repr(u8)]` `EnumerationPhase` and **replace `from_u8`'s `_ => Failed` catch-all with explicit per-variant arms**, plus a test round-tripping every variant through `phase as u8` -> `from_u8`; the catch-all would otherwise silently read a stored `Stalled` back as `Failed`, which is exactly the confusion the spec forbids
- [x] 2.2 Rewrite `apply_deadlines` so elapsed time never fails a session: mark `Slow` at the indicator threshold and `Stalled` at the stall threshold, and prove a session past every threshold stays stalled, incomplete, error-free, and still accepts a late first batch
- [x] 2.3 Remove the hard-deadline abort from `batch_loop` and prove a long enumeration that keeps landing batches is no longer truncated or marked `Failed`
- [x] 2.4 Prove a slow-but-empty directory reaches `Complete` with zero rows and no listing error, and pin find's existing 50 ms slow threshold at its own call site so find behaviour is unchanged
- [x] 2.5 Retarget the four pre-existing tests invalidated by removing the first-batch and hard-abort deadlines (three in `session.rs`, one in `helm-testkit`'s `fault_tests.rs`) to assert the replacement contract — slow then stalled, incomplete, no listing error, landed rows retained — rather than deleting them; two of the four are mandated by the `fault-injection` capability spec
- [x] 2.6 Remove `ListingDeadlinePolicy::new` and convert its call sites to named-field struct literals — a three-argument positional constructor over same-typed `Duration`s gave the compiler no way to catch this change's own reinterpretation of its middle parameter (`first_batch_by` -> `stall_after`), and every existing caller kept compiling while silently meaning something else
- [x] 2.7 Measure both thresholds from **last progress** (the later of enumeration start and the most recent landed batch) rather than from start alone, so a provider that lands some rows and then wedges reaches `Stalled` and gets the same indicator and cancel as one that never yielded — today it reports `Streaming` forever with no affordance
- [x] 2.8 Close the review findings on this group: refresh the doc comments on `apply_deadlines`, `enumerate_worker`, `batch_loop`, `ListingSession::open` and `CoreError::ListingTimeout` that still describe the deleted first-batch/hard-abort contract; restore session-level coverage of the **positive** wire error path (`Failed` with `listing_error: Some(..)`), which no test asserts any more; and drive the `from_u8` round-trip from a single shared variant list so the array cannot silently fall behind the compile guard
- [x] 2.9 Close the phase-write race in `apply_deadlines`: the phase is tested outside the table lock and written inside it, so a provider error arriving in that window is overwritten — producing `Stalled` with `complete: true`, no listing error and zero rows, i.e. a real failure presented as a slow empty listing. Move the test inside the lock hold so a terminal phase can never be overwritten, and prove it with a test that exercises the interleaving rather than asserting the guard exists

## 3. Session cancel

- [x] 3.1 Add `ListingSession::cancel_enumeration`: set the cancel flag, move to `Cancelled`, retain landed rows, record no listing error — with tests for cancel after batches and cancel before any batch. Settle explicitly whether a cancelled session reports `complete`, assert it, and document it on the variant rather than leaving it to a fixture's guess
- [x] 3.2 Make cancel a no-op on an already-terminal session (complete, failed, cancelled) and prove a cancel racing completion cannot rewrite the outcome
- [x] 3.3 Replace the fail-closed `CommandNotWired` arm for `Command::CancelListing` with real dispatch to the active tab's session, proving a stalled tab reaches the cancelled phase and that the not-wired error is gone
- [x] 3.4 Close two latent overwrite races the cancel phase exposes: `fail_enumeration` reads the phase outside the table lock and guards only on `Failed`, so a wedged mount's eventual `list()` error rewrites a cancelled session to `Failed` **with a provider error the user never caused**; and `finish` guards only on `Failed`, so a cancel landing in its ~4-5 ms pre-lock window is silently reverted to `Complete`. Guard both on `Failed | Cancelled`, read under the lock, and add one deterministic regression test per direction
- [x] 3.5 Correct `fail_enumeration`'s deadlock justification, which is false as written: `query_window` already holds `table` across `first_error()`, so the crate does nest both locks. State the real invariant — `table` before `errors`, always, with no `errors`->`table` path anywhere — since "nothing holds both at once" invites exactly the call that would deadlock. Add a deterministic guard-level test that `apply_deadlines` cannot overwrite a terminal phase, which is currently pinned only by a sleep-dependent threaded test that can silently stop exercising it

## 4. Provider-aware budgets

- [x] 4.1 Add `budget_for`: network when the resolved provider kind is remote or the longest-prefix cached `Location` has kind `Network`/`Remote`, local otherwise — unit-tested for OS-mounted share, remote provider, plain local path, and the no-cached-locations fallback, with no filesystem probing
- [x] 4.2 Thread `&[Location]` through `open_session` and `open_resolved_session` and all 7 call sites in `mod.rs`, `navigation.rs`, `lifecycle.rs`, and `session_persist.rs` (the plan originally said 8; the real count was verified during implementation)
- [x] 4.3 Prove end to end in core that a session opened under a cached `Network` Location applies the network stall threshold while a plain local path applies the local one
- [x] 4.4 Review cleanups: shorten two 5 s negative-assertion waits to 500 ms (the injected clock never advances during them, so length proves nothing extra), rename a test whose fixture contradicted its name and add the genuinely plain case spec scenario 3 describes, and replace hardcoded `&[]` at the two pre-construction call sites with the `read_cached` accessor so the code stays correct if a caller ever pre-warms

## 5. TUI and CLI consumers

- [x] 5.1 Assert the `Stalled`/`Cancelled` arms landed in `apps/helm-tui/src/search.rs` during group 1 as untested compile fixes, keeping find's presented states unchanged in behaviour. Also audit `apps/helm-tui/src/app.rs` (the search-refresh predicate `matches!(phase, Streaming | Slow)`): either prove find can never reach `Stalled` given task 2.4 pins find's own threshold, or add the arm so a stalled find session keeps refreshing
- [x] 5.2 Assert the `apps/helm-cli` phase-reporting arms landed in group 1 as untested compile fixes, and prove the CLI prints the new phases

## 6. Desktop frontend

- [x] 6.1 Regenerate `generated/api.ts`, then add `stalled` and `cancelled` kinds to `panelState` with status copy, proving stalled and cancelled never route through the failure branch **and never fall through to the empty/ready branch** — a rows-less **stalled or cancelled** pane must not render as "This folder is empty", which would present an unfinished or user-stopped listing as a finished one (see finding F105)
- [x] 6.2 Render the indeterminate working indicator for `slow` and `stalled` reusing `progress-strip__bar--indeterminate`, absent for listings that settle before the indicator threshold, and static under `prefers-reduced-motion`
- [x] 6.3 Render the Cancel control only in `stalled` and dispatch `Command::CancelListing` for the pane's active tab
- [x] 6.4 Render a Retry control in both `failed` and `cancelled` that issues the existing pane refresh, with the failed state showing its typed error alongside Retry
- [x] 6.5 Fix the render-layer defects the panel's unit tests cannot see: `.panel__progress` inherits `flex: 1` from the shared track rule, which in the panel's column flex context grows the 4 px indicator to roughly half the pane and resizes the scroller `fetchWindow` measures; `listingBusy` omits `stalled`, so a stalled pane shows a progressbar while reporting `aria-busy="false"`; and the status line has no stalled treatment, so the state that asks the user to act is quieter than the one that does not. Add a `base.css` source test so the flex regression cannot return
- [x] 6.6 Drop `width: 100%` from `.panel__progress` — combined with its inline margins it over-constrained the cross axis, spilling the indicator past the pane edge into the neighbouring pane (the `.find-overlay__progress` precedent is safe only because it uses `margin-block`, with no inline margins). Extend the style guard to pin the cross axis, which is the half that let the regression through

## 7. Stall seam for the product loop

- [x] 7.1 Expose the existing helm-testkit list-latency fault to the desktop binary behind the `e2e-testing` cargo feature, scoped to a caller-supplied path, and prove it is absent from a build without that feature
- [x] 7.2 Add a `HELM_UI_AUTORUN=listing-stall` mode following the existing acceptance-autorun pattern: point a pane at the latency-faulted path, observe indicator then Cancel, activate Cancel, observe the cancelled pane with Retry, then print `LISTING_STALL_UI_OK`

## 8. Product loop

- [x] 8.1 Add the Playwright spec covering the same loop against the real webview: stalled pane shows the working indicator and Cancel, Cancel yields a cancelled pane with Retry, and Retry re-lists
- [x] 8.2 Product-loop acceptance — run the loop end to end against the real app and record a green `forge e2e run` whose steps assert `LISTING_STALL_UI_OK`

## 9. Quiet in-panel loading and cancel fallback

- [x] 9.1 Replace the pane-chrome progress strip with a small, quiet indicator centred in the file-list viewport. Show it from the initial Loading/Streaming phases through Slow/Stalled, keep it visible until the listing completes, fails, or is cancelled, and freeze its motion under `prefers-reduced-motion`; rows that have already landed remain visible beneath the unobtrusive overlay
- [x] 9.2 Move the stalled Cancel action into the centred loading state and present Cancelled as a centred "Loading stopped" state with Retry plus Back. Back uses the existing addressed `nav.history_back` path to return to the previous directory when history exists; with empty history it safely stays on the cancelled pane, and already-landed rows remain retained
- [x] 9.3 Update the real-WebKit listing-stall loop to assert the indicator is bounded and centred inside the affected pane, remains visible until Cancel, disappears in Cancelled, and leaves Retry/Back available; then rerun and record the complete product-loop acceptance
