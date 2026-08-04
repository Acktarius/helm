## 1. Session store (core)

- [x] 1.1 Add `helm-core` session module: v1 schema, `SessionStore::at` / `open_default`, load/save, atomic rename, typed errors
- [x] 1.2 Unit tests: missing → defaults, round-trip, malformed/unknown version typed errors, atomic save

## 2. Workspace restore & capture

- [x] 2.1 Open/restore path: rebuild panes/tabs/active side from snapshot; unreachable tab → safe local root; seed history; rebind cursor/selection by basename after listing settles
- [x] 2.2 Dirty tracking + ~400 ms debounce writer + immediate flush on close / explicit flush; inject store like settings
- [x] 2.3 Unit tests: restore structure, per-tab fallback, name rebind, flush writes disk, close flushes dirty state

## 3. API + CLI wiring

- [x] 3.1 Add `Query::Session` and `Command::SessionFlush`; refuse without workspace/store; snapshot-guard + regenerate TS types
- [x] 3.2 Wire `helm-cli workspace --session-store`; attach store on open; flush on workspace end; expose session query
- [x] 3.3 CLI/unit tests for query + flush + reopen round-trip against a temp store

## 4. Desktop + product loop

- [ ] 4.1 Desktop: resolve/attach default session store at open (soft-fail like settings); restore on open; flush on shutdown
- [ ] 4.2 Author `e2e.json` + script proving mutate → flush → reopen domain assertions; green `forge e2e run`; fill `spine.json` evidence
- [ ] 4.3 Update `docs/running-helm.md` for session restore / `--session-store`
