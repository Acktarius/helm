# 0154. Shift+F4 optionally launches the external editor after clean local create

- **Status**: Accepted
- **Date**: 2026-12-01
- **Area**: helm-core / helm-api / helm-ops / frontends
- **Related**: openspec/changes/archive/2026-12-01-tc-daily-ergonomics/, ADR-0026, ADR-0004, openspec/specs/operation-engine/spec.md, openspec/specs/settings-store/spec.md, openspec/specs/frontend-api/spec.md

## Context

ADR-0026 kept `Shift+F4` (`file.create`) create-only until external-editor (`F4`)
support existed. With F4 editor resolution and launch now in place across core,
CLI, desktop, and TUI, Total Commander users expect a quick path to create a new
file and open it in their configured editor, without silently surprising existing
scripts or users who rely on create-only behavior, and without pushing editor
lifecycle logic into frontends (P2).

## Decision

Amend ADR-0026 with opt-in, core-owned post-create editor launch:

- Keep `Shift+F4` bound to `file.create` under `ConflictPolicy::Fail`.
- Add `tools.open_created_file_in_editor: bool` (default `false`) to settings
  and an optional `open_in_editor: Option<bool>` override on `FileCreateArgs`.
  When omitted, `file.create` inherits the setting; an explicit boolean overrides
  it for that invocation without mutating stored settings.
- Record pending post-create launches inside `Workspace` (`pending_create_edits`)
  only after `helm-ops` accepts the `CreateFile` job, and launch via the existing
  platform `EditorLauncher` seam only during core reconciliation once the job
  reaches `JobState::Completed` cleanly. Failed, cancelled, or erroring creates
  never spawn an editor.
- On non-local providers where `VfsProvider::to_os_path` is `None`, creation
  still succeeds and core records a sticky, monotonically sequenced
  `EditorNoticeSnapshot` (`ApiErrorKind::EditorPathUnsupported`) on
  `WorkspaceSnapshot` so pull-only frontends (ADR-0004) surface the notice once
  per sequence number without treating the create as failed.

## Alternatives considered

- **Let frontends launch `file.edit` after polling the create job** — rejected:
  duplicates job-completion and non-local-path logic across CLI, desktop, and
  TUI, violating P2.
- **Default `tools.open_created_file_in_editor` to `true`** — rejected: changes
  existing `Shift+F4` / `helm-cli new-file` behavior unexpectedly for headless
  scripts and users who have not configured an editor.
- **Fail the create job on non-local targets when `open_in_editor` is set** —
  rejected: the file was already created cleanly on the remote/archive target;
  a non-fatal typed notice is truthful without discarding or rolling back a
  valid create.

## Consequences

### Positive

- TC users can enable create-and-edit as a persistent default or toggle it per
  prompt (`Shift+F4` checkbox in desktop, `Tab` toggle in TUI, `--open-editor`
  in `helm-cli create`).
- Frontends stay thin: they only forward `open_in_editor`, persist the setting,
  and render `WorkspaceSnapshot.editor_notice` once per `seq`.
- Existing callers omitting `open_in_editor` or `open_created_file_in_editor`
  remain wire-compatible and create-only by default.

### Negative

- Post-create launch runs on reconciliation pull (`Query::Workspace`,
  `Query::Job`, `Query::Jobs`, or listing reconciliation), so callers that never
  poll after `file.create` do not trigger the launch until the next pull.

### Neutral

- Remote external editing (download-to-temp + upload-back) remains out of scope.

## References

- Archive: `openspec/changes/archive/2026-12-01-tc-daily-ergonomics/`
- Specs: `openspec/specs/operation-engine/spec.md`, `openspec/specs/settings-store/spec.md`, `openspec/specs/frontend-api/spec.md`
- Prior decision amended: `docs/adr/0026-shift-f4-creates-an-empty-file-via-the-engine-fail-on-exists-no-editor-yet.md`
