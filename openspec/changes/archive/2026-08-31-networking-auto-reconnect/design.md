## Context

`Workspace::run_auto_reconnect` already mounts every saved SFTP entry flagged
`auto_reconnect`, using the keychain and existing host-key policy. CLI invokes it only
after `open_from_session`; desktop attaches `connections.toml` only after the same
restore. A saved remote tab has therefore already fallen back before its provider is
available. Worse, SFTP roots use local-shaped `/remote/sftp/...` VPaths, so an absent
remote mount can let restore open an unrelated local directory at the same path (F70).

Startup must remain usable when the network, keychain, host key, or store fails. The
failure must be visible and secret-free. Core owns all pane/session and connection
semantics; frontends only order the shared calls and present the report.

## Goals / Non-Goals

**Goals:**

- Run saved SFTP auto-reconnect before restoring tabs in desktop and CLI.
- Reuse the existing connection and credential path without a second SFTP factory.
- Prevent a saved SFTP VPath from resolving through a local provider.
- Preserve safe-root fallback while returning bounded, actionable failure details.
- Surface failures through CLI stderr and the desktop's existing diagnostics UI.
- Prove success and failure through the headless product entry point.

**Non-Goals:**

- Live reconnect latency/status chrome or pane-edge tint.
- Async/background startup reconnect, connection pooling, or retry-policy changes.
- New connection kinds, session fields, secrets, or dependencies.
- Changing how ordinary local and OS-mounted tabs restore.

## Decisions

### Stage startup around an existing Workspace

Both product frontends SHALL build the safe-root workspace first, attach the same
resolved stores/credentials they already own, run `run_auto_reconnect`, and then apply
the session snapshot to that workspace. Core will expose one mutating restore entry
point and retain the old construction helpers as delegates, so all tab-building and
fallback rules stay in one implementation.

This is preferred over reconnect-after-restore, which loses provider identity, and over
building SFTP providers outside Workspace, which would duplicate keychain, host-key,
label, mount, and error policy.

### Reserve the synthetic SFTP namespace during restore

A saved path under `/remote/sftp` SHALL open only if a registered remote Location's
root is a whole-segment prefix of it. Otherwise restore SHALL use the safe local root,
drop saved cursor/selection, and record a restore issue. It SHALL NOT ask MountTable to
resolve that path through the local root provider.

The namespace is already the deterministic SFTP mount path. Enforcing its provider
meaning closes F70 without a session schema migration and protects existing session
files, not only newly written ones.

### Return one bounded, secret-free startup report

Core SHALL combine `AutoReconnectReport` with per-tab remote fallback issues. The
report is bounded by configured connections plus saved tabs and includes nicknames,
paths, and existing typed error text, never passwords or keychain values.

CLI SHALL print failures to stderr. Desktop SHALL keep a formatted startup reason on
`ShellState`, add `connectionsError` to bridge-local `ConfigDiagnostics`, and let the
existing statusbar/General diagnostics render it. The bridge forwards facts and makes
no restore decision.

## Risks / Trade-offs

- **Startup can wait on configured SFTP attempts** → keep the existing bounded
  reconnect/backoff policy; background startup is separate work.
- **The reserved path could match a real local directory** → that namespace is already
  core-generated for SFTP; failing closed is safer than opening local data as remote.
- **Several failures can produce long UI text** → bound by finite stores/tabs and use a
  compact deterministic formatter with one entry per failure.
- **Refactoring restore can disturb local sessions** → keep existing constructors as
  delegates and retain all current session tests before adding remote cases.

## Migration Plan

No data migration is required. Existing session files already contain the synthetic
remote path and immediately gain the fail-closed check. Rollback restores the prior
startup order; no file written by this change becomes unreadable by older builds.

## Open Questions

None. The user approved recommended choices and asked execution to continue without
further prompts.
