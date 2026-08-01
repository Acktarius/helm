## 1. Shared mounts + capabilities

- [x] 1.1 Shared `Arc<RwLock<MountTable>>` (or equivalent) + mounted facade used by Workspace and Engine
- [x] 1.2 `MountTable::unmount` + tests
- [x] 1.3 Path-scoped `capabilities_at` + pathless intersection; fix first-mount-only behavior
- [x] 1.4 Wire desktop / TUI / CLI workspace open so Engine shares the workspace mount table

## 2. Sniffer + archive providers

- [x] 2.1 Add `zip`, `tar`, `flate2` deps; `ArchiveKind` sniffer (extension + magic) + unit tests
- [x] 2.2 `ZipArchiveProvider`: list/read + rewrite-on-commit write/mkdir/delete/rename; watch unsupported
- [x] 2.3 `TarArchiveProvider` (tar + tar.gz/tgz): same contract as zip
- [x] 2.4 Conformance suite coverage for zip/tar write caps (temp parent)
- [x] 2.5 Trash/delete-in-archive = member delete (no OS trash path)

## 3. Workspace enter / leave

- [x] 3.1 `nav.enter` / open-in-other-pane: allowlist → sniff → mount → navigate; bad magic typed error
- [x] 3.2 Parent from archive root unmounts when unused; nested leave keeps outer mount
- [x] 3.3 Unit/integration tests for enter/leave/nested

## 4. Fuzz + docs

- [x] 4.1 `cargo-fuzz` targets + in-repo corpus for zip/tar; never-panic tests on truncated fixtures
- [x] 4.2 CI bounded fuzz smoke job (ci-reliability)
- [x] 4.3 Docs: running-helm + MVP-PLAN Phase 4 slice (i) status

## 5. Product loop + integrity

- [x] 5.1 Spine rows + `e2e.json` steps (enter archive → ls → copy out → copy in → parent)
- [x] 5.2 Green `forge e2e run` (wiring: shared mounts visible to engine copy path)
