# 0053. Session state is a separate versioned TOML store in core

- **Status**: Accepted
- **Date**: 2026-08-04
- **Area**: helm-core / session restore
- **Related**: openspec/changes/archive/2026-08-04-phase-2b-ii-session-restore/, ADR-0047, ADR-0023

## Context

Phase 2B-ii requires panes, tabs, active side, cursor, selection, and
directory history to survive process restart. Settings already use a
versioned TOML store under `data_dir()`, but session state churns far more
often than preferences. Frontends must not own durable layout (P2).

## Decision

Own workspace session restore in `helm-core` as a versioned
`data_dir()/session.toml` store (injectable path), mirroring settings/
connections: schema beside the loader, atomic temp+rename, typed load
errors. Capture via dirty marks + ~400 ms debounce; flush immediately on
close and `Command::SessionFlush`. Corrupt or unsupported files soft-fail
open to dual-pane at the caller `safe_root` with a surfaced load reason.
Missing file is defaults without error. Sort/filter are out of v1.

## Alternatives considered

- **Frontend localStorage / webview prefs** — rejected: fails P2; CLI and
  desktop would diverge.
- **Embed session fields in `settings.toml`** — rejected: high write
  frequency would thrash preference files and muddy review diffs.
- **Reuse the op-queue journal** — rejected: wrong abstraction (jobs ≠
  layout); recovery semantics differ.

## Consequences

### Positive
- One headless product loop (`helm-cli workspace --session-store`) proves
  restore for every frontend.
- Settings stay stable; session churn is isolated.

### Negative
- Hard kill inside the debounce window can lose the last edits (accepted;
  clean close / Flush mitigate).

### Neutral
- Desktop attaches the default store like settings (`HELM_SESSION_FILE`);
  CLI injects a path for tests and e2e.

## References

- Archive: `openspec/changes/archive/2026-08-04-phase-2b-ii-session-restore/`
- Specs: `session-store`, `workspace-session`, `frontend-api`, `desktop-shell`
- Sibling: ADR-0047 (settings TOML pattern)
