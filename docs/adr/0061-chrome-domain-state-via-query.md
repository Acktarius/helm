# 0061. Viewer / find / rename / connections state is read via Query

- **Status**: Accepted
- **Date**: 2026-08-07
- **Area**: helm-api / helm-core / helm-desktop / helm-cli
- **Related**: openspec/changes/archive/2026-08-07-phase-7-iii-deferred-chrome/,
  ADR-0017, ADR-0018, ADR-0037, ADR-0040–0045, ADR-0051, ADR-0056

## Context

Viewer, quick-view, find, multi-rename, and connections shipped in core/CLI
(Phases 5/6) but desktop chrome could not observe their state: `Command::Execute`
returns `Ok(None)`, and in-process `Workspace` reads are closed to the bridge.
F3 / Ctrl+Q / Alt+F7 / Ctrl+M already dispatched real work with nothing to
render.

## Decision

Expose those domains through dedicated, schema-guarded Query variants —
`View` / `QuickView`, `Find`, `MultiRenamePreview`, `Connections` — handled in
`handle_query` and consumed by desktop overlays and CLI scripted directives
alike. Keep Execute as the mutation path; re-query after commands (find panel
polls while open). Type host-key failures as `HostKeyUntrusted` /
`HostKeyMismatch` (never string-match `Vfs`). Add `CredentialStore::has` for
badges without returning secrets. Open chrome via UI entry-point no-ops /
routing (ADR-0051); quick-view stays out of chord suppression by design.

## Alternatives considered

- **Widen Execute to return payloads** — rejected: changes every command's
  contract for a read problem.
- **Shell-local Tauri commands** — rejected: domain state must stay on the
  wire (P2 / ADR-0017); `queue_status`-style shell policy is not the precedent.
- **New Event variants for every surface** — deferred: poll/re-query keeps
  the event schema stable this slice.

## Consequences

### Positive
- One read contract for desktop and CLI; schema snapshot guards drift.
- TOFU / credential UI can be structural, not prose-matched.

### Negative
- Find progress is poll-driven until instrumentation justifies events.

### Neutral
- Overlay shapes follow existing shell conventions; no new bridge entry points.

## References

- Archive: openspec/changes/archive/2026-08-07-phase-7-iii-deferred-chrome/
- Precedents: ADR-0052 (`TabHistory`), ADR-0056 (`Locations`)
