## 1. Core preview transforms

- [x] 1.1 Add `multi_rename` preview module in `helm-core` (rules, counter `[C]`, case, Collision/Invalid/Unchanged); unit tests for search/replace, counters, case, duplicate destinations
- [x] 1.2 Preview collision against existing non-participant paths (FakeVfs parent listing); unit tests

## 2. Engine MultiRename job

- [x] 2.1 Add `JobRequest::MultiRename { pairs }` + journal/API verb; plan expands to MoveEntry; unit/integration tests on FakeVfs
- [x] 2.2 Temp-name planning for participant occupancy (swap/chain); FakeVfs tests
- [x] 2.3 Runner executes MultiRename items via VFS rename; cancel/fail-closed matches existing MoveEntry semantics; tests

## 3. Commands + undo slot + keymap

- [x] 3.1 Register `file.multi_rename.preview` / `apply` / `undo` in catalog/args/handlers; apply validates preview, submits one job, arms single-slot undo; undo submits reverse; unit tests (FakeVfs + engine)
- [x] 3.2 Bind `Ctrl+M` → `file.multi_rename.preview` in default keymap; resolve/snapshot tests

## 4. helm-cli product loop

- [x] 4.1 Add `helm-cli multi-rename` (+ workspace exec); CLI/integration tests for apply domain side effects
- [x] 4.2 Add `scripts/e2e-multi-rename.sh` (apply → assert → undo → originals)
- [x] 4.3 Wire `spine.json` + `e2e.json`; product-loop acceptance green `forge e2e run`

## 5. Docs

- [x] 5.1 Document Ctrl+M / multi-rename commands / `helm-cli multi-rename` in `docs/running-helm.md`; MVP-PLAN Phase 6e notes
- [x] 5.2 Docs checked against implementation; e2e confirmation at verify
