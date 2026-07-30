## 1. Wire: ResumeRecovered

- [x] 1.1 Add `Command::ResumeRecovered` (and registry id) wrapping `Engine::resume_recovered`; bump API schema snapshot
- [x] 1.2 Route the command through `helm-core` handle_command with the same errors the engine already returns
- [x] 1.3 Point `helm-cli queue recover --resume` at the new command (no direct engine call)
- [x] 1.4 Registry / keymap snapshots and command-registry coverage for the new id

## 2. Queue directory resolution

- [x] 2.1 Add (or use) a portable Helm platform data-dir helper; default queue path = `<data>/queue`
- [x] 2.2 Honour `HELM_QUEUE_DIR` as a full override; document in `.env.example`
- [x] 2.3 Desktop tests: default path used; override wins; unreadable path opens shell with actionable error and no write claim

## 3. Attach engine and lift the refuse

- [ ] 3.1 `ShellState::open` resolves the queue dir, opens/attaches the engine, recovers the journal without auto-resume
- [ ] 3.2 Remove `bridge::refuse_writes`; file and job commands forward to core
- [ ] 3.3 Re-anchor `no_write_path.rs` (and any sibling guards) to prove file.* submits a job when the engine is attached
- [ ] 3.4 Drop statusbar / shell “navigator only” copy; update desktop-shell acceptance expectations

## 4. Frontend: job event invalidation and progress strip

- [ ] 4.1 `events.ts`: on `JobUpdated`, invalidate job queries (do not treat as listing invalidation)
- [ ] 4.2 Job query hooks / stores for `Jobs` / `Job` / `JobErrors`
- [ ] 4.3 Progress strip: client-side aggregate from active jobs; indeterminate when totals unknown; click expands panel
- [ ] 4.4 Unit tests for aggregate math and invalidation routing

## 5. Job panel

- [ ] 5.1 Expandable panel listing id, kind, state, progress, destination
- [ ] 5.2 Pause / Resume / Cancel controls gated by state; recovered abandoned jobs dispatch `ResumeRecovered`
- [ ] 5.3 `CompletedWithErrors` distinct from success; expose `JobErrors`
- [ ] 5.4 Startup: abandoned jobs visible; no auto-resume until user acts
- [ ] 5.5 Frontend tests for control dispatch mapping

## 6. Hybrid conflict card

- [ ] 6.1 Auto-open focused conflict card when a job enters `AwaitingDecision`
- [ ] 6.2 Decisions Skip / Overwrite / Rename / Fail + apply-to-all → `ResolveConflict`
- [ ] 6.3 Dismiss without deciding leaves job parked; panel can reopen; badge remaining parks
- [ ] 6.4 Frontend tests for open / dismiss / resolve / apply-to-all

## 7. Name prompts and file.* dispatch

- [ ] 7.1 Name prompt modal for mkdir and rename; Esc / cancel dispatches nothing
- [ ] 7.2 Wire F5/F6/Shift+Delete/F7/Shift+F6 through keymap → dispatch with `ConflictPolicy::Ask` (or registry equivalent)
- [ ] 7.3 Copy/move/delete skip the name prompt
- [ ] 7.4 Frontend tests for prompt confirm/cancel and Ask policy on submit

## 8. Product loop and docs

- [ ] 8.1 Author `spine.json` rows for queue-ui / desktop attach / ResumeRecovered (or fill after `forge spine init`)
- [ ] 8.2 Author `e2e.json`: desktop F5 copy settles; conflict parks + resolve; restart shows abandoned without auto-resume
- [ ] 8.3 Desktop acceptance / Playwright (or existing acceptance host) proves the e2e steps; `forge e2e run` green
- [ ] 8.4 Update `docs/running-helm.md` and `docs/MVP-PLAN.md` Phase 3B status; note `HELM_QUEUE_DIR`

## 9. Verify wiring (last implement group)

- [ ] 9.1 Grep: no remaining `refuse_writes` / navigator-only claims in production desktop paths
- [ ] 9.2 Narrow `cargo test` / frontend tests for touched crates; clippy clean on touched packages
- [ ] 9.3 Product-loop acceptance task complete (green `forge e2e run` for this change)
