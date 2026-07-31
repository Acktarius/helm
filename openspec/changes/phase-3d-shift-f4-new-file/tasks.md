## 1. Engine create-file job

- [x] 1.1 Add `JobRequest::CreateFile` + API `JobSubmission` / journal / dispatch mapping; update schema snapshot
- [x] 1.2 Plan one item; execute empty publish via VFS write; Fail policy refuses existing path without replace
- [x] 1.3 Tests: clean zero-byte settle; collide leaves occupant; no platform `std::fs` on the execute path

## 2. Command, keymap, workspace, desktop

- [x] 2.1 Register `file.create` (NameArgs); update registry snapshot / catalog
- [x] 2.2 Bind `Shift+F4` in default keymap; update keymap snapshot and resolve tests
- [x] 2.3 Workspace handler submits `CreateFile` with `ConflictPolicy::Fail` (parity with mkdir path building)
- [x] 2.4 Desktop: `requiresNamePrompt` + title for `file.create`; tests for Shift+F4 / prompt path

## 3. CLI + docs

- [x] 3.1 Add `helm-cli new-file` (+ queue/wait flags consistent with mkdir)
- [x] 3.2 Integration test: new-file settles empty; existing path fails
- [x] 3.3 Docs: `docs/running-helm.md`, MVP-PLAN Phase 3 Shift+F4 status

## 4. Product loop / verify wiring

- [ ] 4.1 Align `e2e.json` + `spine.json` with create binding + CLI settle
- [ ] 4.2 Operator brief stamped; `forge e2e run` green for create-file steps
