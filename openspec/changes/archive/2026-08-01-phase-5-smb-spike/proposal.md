## Why

Phase 5’s NAS promise (MVP-PLAN R1) needs a recorded decision: in-app SMB vs
libsmbclient vs assisted OS mount. Pure-Rust SMB crates are young or incomplete
for shipping; GPL/`libsmbclient` is unacceptable in the default build. Without
an ADR and Tier 3 clarification, the team risks either pulling a bad dependency
or leaving “browse a NAS” undocumented while the Tier 1 Locations path already
works for OS-mounted shares.

## What Changes

- Timeboxed spike notes under `spikes/smb-viability/` (crate matrix + compile
  check) concluding **assisted OS mount** for MVP.
- **ADR-0038**: MVP Tier 3 NAS browsing = OS-mounted SMB/NFS (and mapped/UNC)
  via existing `LocationKind::Network` + LocalProvider — no in-app SmbProvider
  and no GPL in the default build.
- Specs/docs: clarify assisted-network MVP; mount recipes + verify path in
  `docs/running-helm.md`; mark Tier 3 in `docs/MVP-PLAN.md`.
- Thin CLI glue: `helm-cli drives --kind network` (and matching workspace
  verify) so operators can confirm Helm sees network mounts.
- Product-loop script asserting fixture-backed network Location list→open
  (real NAS remains manual / OS-dependent).

**Not in this change:** in-app `SmbProvider`, mDNS discovery, connection-manager
UI, SMB keychain, libsmbclient/`pavao`.

## Capabilities

### New Capabilities

- `assisted-network-mount`: Documented MVP path for NAS via OS mounts; CLI
  verify of network Locations; no in-app SMB in default build.

### Modified Capabilities

- `locations`: Clarify that Network kind OS mounts are the Tier 3 MVP NAS path
  (open via LocalProvider); assisted-mount operator workflow.
- `platform-drives`: CLI filter/verify surface for network-classified mounts
  (behavior already classifies Network; expose filter for operators).

## Impact

- **Crates:** primarily `helm-cli` (drives filter); docs/ADR/MVP-PLAN; spike
  artefacts. No new VFS provider or GPL deps.
- **Downstream:** frontends unchanged — continue `locations.list` /
  `locations.open`. In-app SMB deferred to a future change when crates mature.

## Decision record

This change is recorded as ADR-0038
(`docs/adr/0038-mvp-nas-assisted-os-mount.md`).
