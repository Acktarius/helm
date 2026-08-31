## Why

An unmounted SMB server discovered inside Helm currently ends at an inert
`Mount with OS` label. Slice 6 closes that dead end while preserving ADR-0038:
the OS still owns authentication and mounting, and Helm only prepares or opens
a validated SMB URL.

## What Changes

- Add a typed SMB-assistance plan containing a canonical URL and exact
  platform-specific command.
- Let Helm hand that URL to the existing OS default-handler boundary without
  invoking a mount tool or handling credentials.
- Turn unmounted discovered SMB rows into a keyboard-ready share dialog with
  **Copy command** and **Open in system file manager** actions.
- Add a headless CLI preview/open path using the same planner and opener.
- Record the refined ADR-0038 boundary in a new ADR.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `assisted-network-mount`: define URL planning, CLI assistance, and the strict
  no-credentials/no-mount boundary.
- `system-open`: allow a validated SMB URL through the injected OS opener.
- `frontend-api`: expose the bounded assistance query and open command.
- `desktop-overlays`: replace only the unmounted SMB row's inert behavior with
  the assisted-mount dialog.

## Impact

The change touches `helm-platform` opener/planning code, `helm-api` wire shapes,
`helm-core` dispatch and command registration, `helm-cli`, the desktop locations
overlay, generated TypeScript/schema snapshots, tests, product-loop evidence,
and networking/ADR documentation. It adds no dependency and no SMB protocol,
credential, or privileged-mount code.

## Decision record

This change is recorded by
[ADR-0090](../../../../docs/adr/0090-smb-assistance-hands-validated-urls-to-os-opener.md),
which keeps SMB credentials and mount lifecycle in the operating system while Helm
hands only a validated URL to the system opener.
