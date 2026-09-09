## 1. Confirm the base and protect existing behavior

- [x] 1.1 Confirm workspace-shell-redesign is completed and synced; read its final queue-ui spec and evidence, and reconcile this delta's modification of “Reference activity strip preserves truthful job controls” before applying it.
- [x] 1.2 Add failing regressions for 100 terminal jobs before running/queued work, single/two/many targeting, fixed action slots and row regrouping during pointer/keyboard activation.
- [x] 1.3 Inventory existing pause/resume/recovered-resume/cancel/conflict/error/Undo routes and provider accounting paths; record supported and unavailable observation fields without expanding product scope.

## 2. Build bounded queue and transfer observation in core

- [x] 2.1 Add independently paged active/history ordering, fixed-size state-count/featured-job summary and membership/order generation; test that byte updates do not reorder jobs and history limits cannot hide active work.
- [x] 2.2 Capture bounded route/phase/unit metadata and explicit known/unknown totals from accepted requests; test navigation independence, multi-source summaries, empty files and finalization distinct from completion.
- [x] 2.3 Add current-item counters and separate file outcomes at generic-copy accounting points; prove distinct overall/file progress and skipped/failed/directory accounting with FakeVfs.
- [x] 2.4 Connect native copy segments and copy-then-delete move paths to the same observation contract; test fast-path accounting and truthful no-throughput fallback for rename/trash/delete.
- [x] 2.5 Add 128-row file windows and capped outcome retention (1,024 per job / 8,192 per engine), reusing pending-plan state; test expiry, current-item survival, global eviction and large-job work/memory bounds.
- [x] 2.6 Add monotonic elapsed/rate/ETA sampling and freshness rules using the stepped clock; test pause/conflict/resume, provider transition, stalls, unknown totals and recovery without timer-driven progress emissions.
- [x] 2.7 Add session-scoped versioned terminal-issue acknowledgement; test that newer errors remain visible and acknowledgement neither clears failures nor changes execution/recovery.
- [x] 2.8 Verify old journal reads and interrupted operations expose only recoverable facts; keep unsupported observation explicitly unavailable and preserve existing cancellation/temporary-file cleanup semantics.

## 3. Expose shared contracts and prove them headlessly

- [x] 3.1 Define additive queue/detail/file-window queries and acknowledgement types in helm-api/core dispatch; enforce bounds and typed unavailable/expired/not-found errors, preserving existing query/control shapes.
- [x] 3.2 Update serialization/schema snapshots, generated TypeScript bindings and exhaustive desktop/CLI/TUI consumers; test zero-length counts, oversize refusal, order-generation changes and stale acknowledgement.
- [x] 3.3 Extend the CLI workspace-session grammar and applicable one-shot queue inspection with the new query/acknowledgement paths; document volatile detail unavailable across processes without adding a daemon.
- [x] 3.4 Add actual CLI entry-point integration tests for a controlled long copy, independent overall/file counters, bounded outcomes and pause/resume/cancel; assert destination bytes, job outcomes and artifact cleanup.

## 4. Replace the band and expanded queue

- [x] 4.1 Implement idle/single/two/many band modes from authoritative summary data, explicit Overall labels, truthful tracks/counts and separate Queue/Details targets; preserve availability-honest global Undo.
- [x] 4.2 Implement Active/History tabs with sticky counts, initial active-first position, bounded pagination, stable anchors and issue links; keep terminal errors discoverable without inflating active counts.
- [x] 4.3 Implement per-row tracks and fixed Details / Pause-Resume-Review / Cancel slots, command pending/refusal feedback and ID-safe activation through regrouping; make the regressions in 1.2 pass.
- [x] 4.4 Add bounded drawer sizing with pointer/keyboard resize, narrow-window row wrapping and safe focus order; retain useful file-pane space and existing command gateway coverage.

## 5. Implement transfer inspection

- [x] 5.1 Add a job-addressed details dialog with route/copy-path controls, overall/current-file tracks, truthful phase/outcome counts and sampled timing; test absent/expired fields and non-copy operations.
- [x] 5.2 Add bounded Files/Issues tabs, retained-range/paging feedback and versioned review acknowledgement, with current-file summary independent of scroll; reuse the existing conflict/error routes.
- [x] 5.3 Wire open/close/completion/conflict transitions through existing overlay coordination; prove Escape/Close leaves work running, focus returns safely and only one modal focus trap is active.
- [x] 5.4 Coalesce authoritative refreshes for visible queue/detail windows, release detail work on close, expire visible stale timing and discard late responses; test missed-event/reconnect recovery without listing invalidation.
- [x] 5.5 Apply existing semantic themes and accessible labels/values, meaningful state announcements, reduced motion and 200% text adaptation; test long paths and individually addressed controls at 1024×768.

## 6. Verify the complete product and visual result

- [x] 6.1 Run affected helm-ops/core/API/CLI/TUI tests, frontend tests/build, scoped Clippy and formatting; keep failure provenance explicit and do not run unrequested soak tests.
- [x] 6.2 Extend the existing native desktop harness to drive history plus active jobs, Queue/Details, pause/resume/cancel, conflict/recovery and detail dismissal through pointer and keyboard; assert real operation/file outcomes on the current instrumented binary.
- [x] 6.3 Capture single, two, expanded-many and details at 1280×800 and 1024×768 in Daylight/Night; cover Dark/System, long names, enlarged text, focus, indeterminate/error states and reduced motion with scoped evidence.
- [x] 6.4 Compare operation regions with reviewed mockups and documented generated-image corrections; record actual e2e outcomes, geometry/contrast checks, platform limits and every unresolved visual difference under design/workspace-refresh/evidence/workspace-operations-redesign/ before accepting goldens.

## 7. Document and finish

- [x] 7.1 Update user-guide/running-helm/core-guide where observation, queue/CLI commands and limits change; document retention, elapsed-time and session acknowledgement semantics, API compatibility and affected TUI behavior.
- [x] 7.2 Update workspace-refresh PLAN/OPERATIONS/DESIGN/visual evidence and docs/AGENT-INDEX with final implementation status; retain original approved images and update links when dependencies archive.
- [x] 7.3 Review the complete change, resolve findings, commit coherent units, and archive only after required tests and product loops pass; run archive-to-adr judgment and commit the archive/decision record.

## 8. Rebuild the band and drawer to the approved mockups

- [x] 8.1 Derive one prose operation title from the authoritative route summary and use it for the band's single/two/many rows, both drawer lists and the details dialog; keep the featured row's detail fetch bounded and fall back honestly when no route is resident.
- [x] 8.2 Rebuild the closed band to `operations-single.png` / `operations-two.png`: operation icon, title over state, state as a badge, percentage outside the fill, fixed bordered Details / Pause-Resume-Review / Cancel slots, labelled Undo, Queue disclosure and the shared two-row header; keep the Overall track label accessible.
- [x] 8.3 Rebuild the expanded drawer to `operations-queue.png`: Operations header with Active/History count chips, attention link and collapse, rows with icon, title over state, centred track percentage and the same three bordered slots, amber attention row, and a footer carrying state counts beside Undo.

- [x] 8.4 Correct the band against a live run of the rebuilt surface: Queue and Undo inline with the action buttons on one baseline, the operation icon as the mockups' tinted tile, single-mode title/state typography without a badge, compact rows carrying title and state badge on one line, and genuinely fixed-width action slots with aligned track/bytes/meta columns across rows.
- [x] 8.5 Rebuild the expanded queue drawer to `operations-queue.png` 1:1 from a live run: replace the band with the drawer header while it is open so counts and Undo appear once, drop the row id and destination column that crowd the row, and give every row the same column grid so titles, tracks, metadata and the three action slots never overlap.
- [x] 8.6 Stop the progress track resizing as its neighbouring metadata changes, in the band and the drawer, so a track does not visibly jump width when speed, ETA or byte text appears, changes length or drops away.

## 9. Restore the transfer details dialog to its five approved regions

- [x] 9.1 Fix the dialog body collapse so route, overall, current file and Files/Issues all lay out, and assert the laid-out region heights on the real webview at both supported viewports.
- [x] 9.2 Complete the overall and current-file regions to `operations-details.png`: overall track with bytes and file-outcome counts above a stat row that includes total work, and a current-file region with filename, its own percentage and file bytes.
- [x] 9.3 Give settled and pending file-outcome rows real transferred/total bytes through helm-ops, helm-api, the generated bindings and every exhaustive consumer, and render per-row status icons plus those bytes in the Files table; never infer a row's bytes from the current item.
- [x] 9.4 Stop the details dialog's in-progress row icon restarting its animation on every authoritative refresh, and align the footer control icons inside their buttons.

## 10. Re-verify the visual result against the mockups

- [x] 10.1 Re-run the operations e2e specs and `forge e2e run`, re-capture Daylight/Night evidence at 1280×800 and 1024×768, and rewrite the comparison so every remaining mockup difference is either resolved or recorded as an accepted correction.
