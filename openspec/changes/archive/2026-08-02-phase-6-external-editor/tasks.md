## 1. Platform launcher + resolve

- [x] 1.1 Add `EditorLauncher` trait + `OsEditorLauncher` + `FakeEditor` in `helm-platform`; unit tests for Fake record / refuse
- [x] 1.2 Resolve `VISUAL` then `EDITOR`; typed not-configured error; unit tests

## 2. Core command + path gate

- [x] 2.1 Register `file.edit` in catalog/args/handlers; wire Workspace to resolve path → `to_os_path` → launch; refuse dirs / Unsupported with action hint; unit tests (FakeVfs local + unsupported)
- [x] 2.2 Bind `F4` → `file.edit` in default keymap; update resolve tests / snapshots

## 3. helm-cli product loop

- [x] 3.1 Add `helm-cli edit` + workspace `exec file.edit`; CLI/integration tests with Fake or stub
- [x] 3.2 Add `scripts/e2e-external-editor.sh` (fake editor script records argv; assert path; unsupported/missing-editor cases as needed)
- [x] 3.3 Wire `spine.json` + `e2e.json`; product-loop acceptance green `forge e2e run`

## 4. Docs

- [x] 4.1 Document F4 / `file.edit` / `helm-cli edit` / EDITOR+VISUAL in `docs/running-helm.md`; MVP-PLAN Phase 6d notes
- [x] 4.2 Docs checked against implementation; e2e confirmation at verify
