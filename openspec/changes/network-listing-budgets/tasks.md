## 1. Wire contract

- [x] 1.1 Add `Stalled` and `Cancelled` to `helm_api::EnumerationPhase`, with round-trip tests proving each phase serializes and deserializes unchanged and that `Stalled`/`Cancelled` carry no `listing_error` and `Stalled` is not `complete`
- [x] 1.2 Add the `Command::CancelListing` mutation variant to `helm-api` and prove it appears in the public schema snapshot
- [x] 1.3 Refresh the committed API schema snapshot and confirm the snapshot test passes on the new surface

## 2. Core threshold policy

- [ ] 2.1 Re-cut `ListingDeadlinePolicy`: remove `first_batch_by`, rename/repoint `slow_after` as the indicator threshold defaulting to 500 ms, add `stall_after`, and add `ListingBudgets { local, network }` with 1 s / 5 s stall defaults — clock-injected tests only. Add `Stalled`/`Cancelled` to the core `#[repr(u8)]` `EnumerationPhase` and **replace `from_u8`'s `_ => Failed` catch-all with explicit per-variant arms**, plus a test round-tripping every variant through `phase as u8` -> `from_u8`; the catch-all would otherwise silently read a stored `Stalled` back as `Failed`, which is exactly the confusion the spec forbids
- [ ] 2.2 Rewrite `apply_deadlines` so elapsed time never fails a session: mark `Slow` at the indicator threshold and `Stalled` at the stall threshold, and prove a session past every threshold stays stalled, incomplete, error-free, and still accepts a late first batch
- [ ] 2.3 Remove the hard-deadline abort from `batch_loop` and prove a long enumeration that keeps landing batches is no longer truncated or marked `Failed`
- [ ] 2.4 Prove a slow-but-empty directory reaches `Complete` with zero rows and no listing error, and pin find's existing 50 ms slow threshold at its own call site so find behaviour is unchanged

## 3. Session cancel

- [ ] 3.1 Add `ListingSession::cancel_enumeration`: set the cancel flag, move to `Cancelled`, retain landed rows, record no listing error — with tests for cancel after batches and cancel before any batch. Settle explicitly whether a cancelled session reports `complete`, assert it, and document it on the variant rather than leaving it to a fixture's guess
- [ ] 3.2 Make cancel a no-op on an already-terminal session (complete, failed, cancelled) and prove a cancel racing completion cannot rewrite the outcome
- [ ] 3.3 Replace the fail-closed `CommandNotWired` arm for `Command::CancelListing` with real dispatch to the active tab's session, proving a stalled tab reaches the cancelled phase and that the not-wired error is gone

## 4. Provider-aware budgets

- [ ] 4.1 Add `budget_for`: network when the resolved provider kind is remote or the longest-prefix cached `Location` has kind `Network`/`Remote`, local otherwise — unit-tested for OS-mounted share, remote provider, plain local path, and the no-cached-locations fallback, with no filesystem probing
- [ ] 4.2 Thread `&[Location]` through `open_session` and `open_resolved_session` and all 8 call sites in `mod.rs`, `navigation.rs`, `lifecycle.rs`, and `session_persist.rs`
- [ ] 4.3 Prove end to end in core that a session opened under a cached `Network` Location applies the network stall threshold while a plain local path applies the local one

## 5. TUI and CLI consumers

- [ ] 5.1 Assert the `Stalled`/`Cancelled` arms landed in `apps/helm-tui/src/search.rs` during group 1 as untested compile fixes, keeping find's presented states unchanged in behaviour. Also audit `apps/helm-tui/src/app.rs` (the search-refresh predicate `matches!(phase, Streaming | Slow)`): either prove find can never reach `Stalled` given task 2.4 pins find's own threshold, or add the arm so a stalled find session keeps refreshing
- [ ] 5.2 Assert the `apps/helm-cli` phase-reporting arms landed in group 1 as untested compile fixes, and prove the CLI prints the new phases

## 6. Desktop frontend

- [ ] 6.1 Regenerate `generated/api.ts`, then add `stalled` and `cancelled` kinds to `panelState` with status copy, proving stalled and cancelled never route through the failure branch **and never fall through to the empty/ready branch** — a rows-less stalled pane must not render as "This folder is empty", which would present an unfinished listing as a finished one (see finding F105)
- [ ] 6.2 Render the indeterminate working indicator for `slow` and `stalled` reusing `progress-strip__bar--indeterminate`, absent for listings that settle before the indicator threshold, and static under `prefers-reduced-motion`
- [ ] 6.3 Render the Cancel control only in `stalled` and dispatch `Command::CancelListing` for the pane's active tab
- [ ] 6.4 Render a Retry control in both `failed` and `cancelled` that issues the existing pane refresh, with the failed state showing its typed error alongside Retry

## 7. Stall seam for the product loop

- [ ] 7.1 Expose the existing helm-testkit list-latency fault to the desktop binary behind the `e2e-testing` cargo feature, scoped to a caller-supplied path, and prove it is absent from a build without that feature
- [ ] 7.2 Add a `HELM_UI_AUTORUN=listing-stall` mode following the existing acceptance-autorun pattern: point a pane at the latency-faulted path, observe indicator then Cancel, activate Cancel, observe the cancelled pane with Retry, then print `LISTING_STALL_UI_OK`

## 8. Product loop

- [ ] 8.1 Add the Playwright spec covering the same loop against the real webview: stalled pane shows the working indicator and Cancel, Cancel yields a cancelled pane with Retry, and Retry re-lists
- [ ] 8.2 Product-loop acceptance — run the loop end to end against the real app and record a green `forge e2e run` whose steps assert `LISTING_STALL_UI_OK`
