# 0091. Reconnect saved SFTP locations before remote session restore

- **Status**: Superseded by ADR-0115 (reconnect before live remote listing)
- **Date**: 2026-08-31
- **Area**: helm-core / session restore / saved SFTP connections
- **Related**: openspec/changes/archive/2026-08-31-networking-auto-reconnect/,
  ADR-0040, ADR-0053, ADR-0054, ADR-0115

## Context

ADR-0040 makes saved SFTP auto-reconnect best-effort, while ADR-0053 restores
session tabs from core-owned TOML. Product startup currently restores tabs before
the saved connection is mounted. A remote tab therefore falls back before its
provider exists. Because SFTP mount roots use local-shaped VFS paths below
`/remote/sftp`, an absent mount can also let restore open unrelated local data at
the same path.

## Decision

Stage startup around one existing workspace. Build it at the caller's safe local
root, attach the resolved connection and credential stores, run every enabled
saved SFTP auto-reconnect, and only then apply the session snapshot to that same
workspace. Reuse the existing connection path and host-key, credential, mount,
and error policy; frontends must not construct a second SFTP runtime.

Reserve `/remote/sftp` and its descendants as a provider-owned namespace during
session restore. A saved path there may open only when a registered remote
Location root covers it by whole path segments. If no matching remote Location
exists, or the remote open fails, restore must use the safe local root, discard
the saved cursor and selection, and report the remote fallback. It must never
resolve that saved path through the local root provider, even when an identical
local path exists.

Reconnect and restore remain best-effort startup work. Failures do not prevent
the workspace from opening, but callers receive a bounded, deterministic,
secret-free report naming the saved connection or path and its reason. CLI
prints failures to stderr; desktop carries the same facts through its existing
startup diagnostics. Passwords and keychain values never enter the report.

## Alternatives considered

- **Reconnect after restoring tabs** — rejected because the tab has already
  lost its provider identity and fallen back before the mount exists.
- **Build SFTP providers in each frontend before core opens** — rejected because
  it duplicates core's credential, host-key, mount-root, label, and error policy.
- **Let MountTable resolve an unmounted `/remote/sftp` path locally** — rejected
  because a same-shaped local directory would be presented as the saved remote.
- **Make reconnect failure fatal** — rejected because offline startup must remain
  usable at the safe local root.

## Consequences

### Positive

- Reachable saved remote tabs restore through the intended SFTP provider.
- Missing remotes fail closed instead of opening local path collisions.
- CLI and desktop can explain reconnect and remote-tab fallback without exposing
  credentials.

### Negative

- Startup may wait for the existing bounded reconnect attempts before restoring
  tabs.
- Local directories below the reserved namespace cannot be restored as local
  tabs, even if a user created them deliberately.

### Neutral

- Session and connection TOML schemas do not change.
- Ordinary local and OS-mounted tab restore keeps the ADR-0053/0054 behavior.
- Background reconnect, new retry policy, and live connection-status chrome
  remain separate work.

## References

- Archive: `openspec/changes/archive/2026-08-31-networking-auto-reconnect/`
- Design: `openspec/changes/archive/2026-08-31-networking-auto-reconnect/design.md`
- Canonical connection spec: `openspec/specs/connection-manager/spec.md`
- Canonical session spec: `openspec/specs/workspace-session/spec.md`
- Canonical desktop shell spec: `openspec/specs/desktop-shell/spec.md`
