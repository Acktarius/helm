## 1. Platform trash port

- [x] 1.1 Add `Trash` trait + error types in `helm-platform` (`move_to_trash`)
- [x] 1.2 Implement FakeTrash (record moves, restore) with unit tests for success / refuse / restore
- [x] 1.3 Implement OS backends (Linux / Windows / macOS) that fail closed when unsupported
- [x] 1.4 Export from `helm-platform` and document in crate docs / `.env.example` if any env knobs appear

## 2. Engine thin trash job

- [x] 2.1 Add `JobRequest::Trash` (and API `JobSubmission` / wire mapping) — snapshot update
- [x] 2.2 Plan one item per target; execute via injected/platform trash, never `VfsProvider::delete`
- [x] 2.3 Tests: clean settle on FakeTrash; refused path → item failure, path remains; no delete calls

## 3. Command, keymap, desktop

- [x] 3.1 Register `file.trash`; remove “no trash command” catalog guards; update registry snapshot
- [x] 3.2 Bind F8 and Delete in default keymap; flip unbound tests; update keymap snapshot
- [x] 3.3 Workspace handler submits trash job from selection (parity with permanent delete)
- [x] 3.4 Update file-panel / desktop tests that asserted F8/Delete unbound

## 4. CLI product loop

- [x] 4.1 Add `helm-cli trash` (+ wait/queue flags consistent with delete)
- [x] 4.2 Integration test: trash settles and path is gone via FakeTrash/engine wiring
- [x] 4.3 Docs: `docs/running-helm.md`, MVP-PLAN Phase 3 trash status

## 5. Specs / e2e / verify wiring

- [x] 5.1 Align e2e.json + spine.json with CLI trash + binding presence
- [x] 5.2 Operator brief stamped; forge e2e green for trash steps
