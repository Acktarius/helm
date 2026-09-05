## Context

The approved review found a reproduced hostname fallback bug, deliberate suppression of a server once a share mounts, absent SMB disconnect and inconsistent setup completion. Existing architecture delegates SMB mounts and credentials to the OS; SFTP remains in-process. The selected approach extends OS assistance rather than introducing an SMB file provider.

## Goals / Non-Goals

Goals: independent share identity/lifecycle, persistent server access, explicit bounded browse with recoverable errors, consistent connection setup and keyboard use, and a headless product loop.

Non-goals: an SMB wire-protocol client, privileged/force unmount, background authentication, new network protocols, or unrelated file-manager redesign.

## Decisions

1. Preserve authoritative optional SMB endpoint metadata in platform DriveEntry, core Location and wire LocationInfo. Parse Linux CIFS source/GVfs identity, macOS SMB mount sources, and Windows UNC/mapped paths. Normalize DNS case/trailing dot and complete share components; never infer equality from display labels or host/share substrings. Preserve existing root-derived Location ids and secret-free persisted connection format.
2. Add an injectable platform SMB service for bounded browse and exact mount disconnect. Production uses OS facilities; a fake controls results and mutable mount snapshots. Linux desktop reuses its GIO/GTK main-context/auth seam. Headless Linux uses GIO without GUI prompting. Windows uses native network facilities. macOS supports normal selected-mount disconnect but exposes browsing as unsupported: smbutil's minimum-width text columns cannot prove exact share identity, including apparently short rows. Known shares and manual entry remain available. Missing facilities/credentials yield explicit capabilities/errors and manual-entry recovery, never empty successful lists. No password command arguments or shell-interpreted user input.
3. Shared core commands own browse/disconnect and their state. Cached queries only read state. Browse caps output and work, permits cancellation or bounded abandonment, and carries request/server identity so stale results cannot replace newer UI state. Known mounted/saved shares remain available on browse failure. Platform services cannot depend on acquiring the workspace lock to honour their timeout/cancellation.
4. Disconnect uses the chosen Location id and endpoint, rejects active operations covering the mount, requests a normal OS unmount, refreshes drives and verifies removal. Keep sibling mounts and saved shortcuts. Coordinate affected tabs and viewer/quick-view resources into a safe local or disconnected state; failure leaves truthful mount state and an actionable error. Expose platform capability limitations instead of routing OS shares through SFTP mount-table removal.
5. Places retains compact local-drive sections, groups network server identities with directly openable connected shares, and provides a bounded server drill-in view. A shared typed query supplies known/enumerated share facts; the frontend owns only navigation/focus/filter state. Per-row action menus support keyboard and focus return. Server/share identity is readable; OS paths and service identifiers move into details.
6. Connect to server focuses address first, parses explicit addresses into editable fields, preserves protocol drafts and provides share browse/manual entry. Save this location defaults off, creates an editable generated name, and enables Connect when Helm starts. Connect and open works for both protocols and preserves the invoking pane; Save only preserves setup-for-later. SFTP reuses keychain/password/host-key prompts with mismatch refusal. Port and Starting folder move to Advanced; commands move to details.

## Risks / Trade-offs

- OS mount operations affect other apps → never force, show scope in supporting text, preserve busy/permission errors and distinguish unsupported mounts.
- Server/share names are untrusted → parse validated components, preserve escaped/Unicode names, cap output and avoid shell interpolation. Do not merge short DNS names and FQDNs without authoritative evidence.
- OS enumeration varies → test native adapter parsers and commands, expose missing facilities/auth clearly, retain manual share entry and known shares. Do not advertise an unsupported platform operation as working.
- API fields touch many fixtures → deliberate generated-type/snapshot updates and downstream compilation; existing saved files/root ids stay valid.
- Native harness previously failed attaching to a release binary → use the documented e2e-enabled build and existing harness; diagnose attach/build issues and verify visible domain state without weakening assertions.

## Migration Plan

Add optional endpoint metadata and additive command/query shapes; old saved files need no migration. Update all workspace consumers and snapshots together. Revise the locations spec's server-as-share deduplication rule. Archive with an ADR explaining OS-assisted browse/disconnect and separate identities after tests and final review pass.

## Open Questions

No pending user decisions. Platform feasibility details are implementation verification work within the approved capability/error contract. Any need for new external test infrastructure must be raised before building it; existing fixture/harness extensions are authorized.
