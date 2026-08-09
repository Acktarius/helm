## 1. User guide

- [x] 1.1 Author `docs/user-guide.md` covering install/open, navigation, file ops/queue, archives, find/view/QV/rename, connections/NAS, settings/keymap pointer, MVP caveats
- [x] 1.2 Add `openspec/changes/phase-7-docs/scripts/assert-user-guide.sh` → `USER_GUIDE_OK`

## 2. TC migration

- [x] 2.1 Author `docs/tc-migration.md` chord cheat sheet + §7.2 deviation callouts (Ctrl+F, Ctrl+P at minimum)
- [x] 2.2 Add `openspec/changes/phase-7-docs/scripts/assert-tc-migration.sh` → `TC_MIGRATION_OK`

## 3. Discoverability and plan status

- [x] 3.1 Link both docs from `docs/AGENT-INDEX.md`; add end-user pointer in `docs/running-helm.md`
- [x] 3.2 Update `docs/MVP-PLAN.md` Docs bullet to shipped
- [x] 3.3 Add `scripts/assert-user-docs-index.sh` → `USER_DOCS_INDEX_OK`

## 4. Product-loop acceptance

- [x] 4.1 Wire `e2e.json` to run the three assert scripts green via `forge e2e run`
