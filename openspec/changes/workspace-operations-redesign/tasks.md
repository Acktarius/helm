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

- [ ] 6.1 Run affected helm-ops/core/API/CLI/TUI tests, frontend tests/build, scoped Clippy and formatting; keep failure provenance explicit and do not run unrequested soak tests.
- [ ] 6.2 Extend the existing native desktop harness to drive history plus active jobs, Queue/Details, pause/resume/cancel, conflict/recovery and detail dismissal through pointer and keyboard; assert real operation/file outcomes on the current instrumented binary.
- [ ] 6.3 Capture single, two, expanded-many and details at 1280×800 and 1024×768 in Daylight/Night; cover Dark/System, long names, enlarged text, focus, indeterminate/error states and reduced motion with scoped evidence.
- [ ] 6.4 Compare operation regions with reviewed mockups and documented generated-image corrections; record actual e2e outcomes, geometry/contrast checks, platform limits and every unresolved visual difference under design/workspace-refresh/evidence/workspace-operations-redesign/ before accepting goldens.

## 7. Document and finish

- [ ] 7.1 Update user-guide/running-helm/core-guide where observation, queue/CLI commands and limits change; document retention, elapsed-time and session acknowledgement semantics, API compatibility and affected TUI behavior.
- [ ] 7.2 Update workspace-refresh PLAN/OPERATIONS/DESIGN/visual evidence and docs/AGENT-INDEX with final implementation status; retain original approved images and update links when dependencies archive.
- [ ] 7.3 Review the complete change, resolve findings, commit coherent units, and archive only after required tests and product loops pass; run archive-to-adr judgment and commit the archive/decision record.
