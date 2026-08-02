## Context

`DriveCache` + `DriveEntry` exist with System/Other kinds; Unix probe returns only `/`; Windows probes letters. `panel.drive_menu` is registered with `PaneArgs` but handlers fail closed (`CommandNotWired`). Phase 5 Tier 1 needs Locations + OS network mounts without remote providers or listing budgets.

## Goals / Non-Goals

**Goals:**

- Location registry in core fed by enriched platform enumeration.
- list + open commands; helm-cli proves navigate-to-root.
- Network mounts visible when the OS already mounted them.

**Non-Goals:**

- SFTP/SMB client, mDNS, keychain, listing deadlines/streaming budgets, full GUI menu polish.

## Decisions

1. **Location in core, not platform-only** — platform stays portable probe; core owns product ids/commands.
2. **VolumeKind::{System, Local, Network}`** — replace `Other` with `Local` (migration in platform API).
3. **Stable Location id from normalized absolute root** — no separate DB.
4. **Split list/open** — P2-friendly; frontends render menus.
5. **LocalProvider for all OS roots** — including network mounts; no new VFS provider.
6. **Inject DriveProbe in tests** — FakeDriveProbe / fixture `/proc/mounts` lines; no real NAS in CI.
7. **`panel.drive_menu`** — either returns/lists via same data as `locations.list` for the pane or documents that GUI must call `locations.list`; must not remain an infinite fail-closed trap for the Tier 1 story. Prefer: wire `panel.drive_menu` to mean “ensure locations available / emit list event” OR retire fail-closed by making Alt+F1 open via frontend calling list — CLI uses locations.* exclusively. Spec: `locations.*` are the product contract; updating fail-closed test accordingly.

## Risks / Trade-offs

- [Risk] `/proc/mounts` filtering wrong (show tmpfs / miss NFS) → Mitigation: allowlist/denylist FS types; tests with fixtures; degrade on parse errors.
- [Risk] Breaking `VolumeKind::Other` consumers → Mitigation: rename carefully; update all match sites.
- [Risk] Opening a hung network root blocks listing → Mitigation: accepted this slice; follow-up budgets.
- [Risk] macOS network classification imprecise → Mitigation: best-effort; document.

## Migration Plan

- API rename Other→Local is **BREAKING** within workspace only (same repo bump).
- No persisted Location store.

## Open Questions

None — listing budgets deferred by proposal.
