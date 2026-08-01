## 1. Platform mount enumeration

- [x] 1.1 Expand `VolumeKind` to System/Local/Network; update all match sites (replace Other)
- [x] 1.2 Linux `/proc/mounts` parser + pseudo-FS filter + nfs/cifs network classify; fixture unit tests
- [x] 1.3 macOS multi-mount probe + best-effort network classify
- [x] 1.4 Windows letters + mapped/UNC network roots classified Network
- [x] 1.5 Keep DriveCache/refresh + degrade-on-error contracts green

## 2. Core Locations + commands

- [x] 2.1 `Location` type + registry mapping from DriveSnapshot; stable ids
- [x] 2.2 Register + implement `locations.list` (optional refresh) and `locations.open`
- [x] 2.3 Wire workspace DriveCache/native inject for tests; unknown-id refuse
- [x] 2.4 Resolve `panel.drive_menu` fail-closed vs locations.* contract (tests/docs)

## 3. CLI + docs + product loop

- [ ] 3.1 `helm-cli` locations list/open (or workspace exec) with injectable probe/fixtures
- [ ] 3.2 Docs: running-helm + MVP-PLAN Phase 5 Tier 1 status
- [ ] 3.3 Spine + `e2e.json` + script; green `forge e2e run`
