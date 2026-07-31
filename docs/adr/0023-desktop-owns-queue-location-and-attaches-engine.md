# 0023. The desktop owns queue location and attaches one engine at open

- **Status**: Accepted
- **Date**: 2026-07-30
- **Area**: helm-desktop / helm-platform
- **Related**: openspec/changes/archive/2026-07-30-phase-3b-queue-ui/, ADR-0017, ADR-0020, openspec/specs/queue-ui/spec.md, openspec/specs/desktop-shell/spec.md

## Context

Phase 3A-ii left writes proven through `helm-cli` with an explicit `--queue` path. A GUI needs a durable default journal without teaching `helm-ops` about XDG/AppData, and without constructing an engine per F5. Attachment failure must not take down navigation.

## Decision

- `ShellState::open` resolves a queue directory, opens the journal, and attaches **one** operation engine for the process lifetime.
- Default path: Helm platform data directory + `queue` child (via `helm-platform`). `HELM_QUEUE_DIR` replaces the complete default when set.
- Queue-location policy stays in the desktop/platform layer. The engine continues to accept a path and remains free of OS directory policy.
- If prepare/attach fails, navigation still opens; the shell exposes an actionable error (`queue_status` → statusbar) and file/job commands fail with typed `NoEngine` — never false success.
- The bridge forwards file and job commands with no category refusal (`refuse_writes` removed). Product policy (Ask, progress, conflict chrome) stays in core + Solid, not the bridge.

## Alternatives considered

- **Resolve the path inside `helm-ops`** — rejected: storage location is frontend/platform policy, not engine correctness (ADR-0020 workspace-blindness).
- **Require a configured path with no default** — rejected: a shipping desktop needs a safe durable default; env override remains for tests/operators.
- **Engine-per-command** — rejected: loses long-lived recover/show-and-wait and makes the queue look empty between keystrokes.
- **Keep structural `refuse_writes` until a modal UI exists** — rejected: Phase 3B supplies strip/panel/card; refusing after attach would strand a working engine.

## Consequences

### Positive
- CLI and desktop share the same engine + wire; only the path policy differs.
- Failed attach is visible and non-fatal to browsing.
- Shell-swap (ADR-0017) stays cheap: bridge still only forwards.

### Negative
- Desktop must document `HELM_QUEUE_DIR` and platform data-dir behaviour.
- Attach failure UX depends on shell IPC (`queue_status`), not a core query.

### Neutral
- Concurrency remains 1; path policy does not imply engine scheduling changes.

## References

- `openspec/specs/queue-ui/spec.md`, `openspec/specs/desktop-shell/spec.md`
- `apps/helm-desktop/src/{state,queue_dir,bridge}.rs`, `crates/helm-platform/src/paths.rs`
