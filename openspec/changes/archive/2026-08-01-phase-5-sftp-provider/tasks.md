## 1. SFTP provider (browse)

- [x] 1.1 Add `russh`/`russh-sftp` deps; `SftpProvider` skeleton + capabilities (list/meta/read; watch/write false)
- [x] 1.2 Implement list/metadata/read; map remote errors to `VfsError`
- [x] 1.3 Unit/integration tests against fixture SFTP server (temp tree)

## 2. Remote connect + Locations

- [x] 2.1 `LocationKind::Remote`; registry hooks for connected remotes
- [x] 2.2 Connect/disconnect: mount `SftpProvider` on MountTable; commands + API shapes/snapshots
- [x] 2.3 `locations.open` navigates remote root via MountTable

## 3. CLI + docs + e2e

- [x] 3.1 helm-cli connect flags/env + workspace script against fixture
- [x] 3.2 Docs: running-helm + MVP-PLAN Tier 2 browse status
- [x] 3.3 Green `forge e2e run`
