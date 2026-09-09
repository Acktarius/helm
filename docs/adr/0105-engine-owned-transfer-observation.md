# 0105. Transfer observation is engine-owned, Active stays ahead of History

- **Status**: Accepted
- **Date**: 2026-09-09
- **Area**: Operation engine / queue inspection / frontend API
- **Related**: ADR-0020; ADR-0023; `openspec/changes/archive/2026-09-09-workspace-operations-redesign/`; `openspec/specs/operation-engine/spec.md`; `openspec/specs/frontend-api/spec.md`; `openspec/specs/queue-ui/spec.md`; `openspec/specs/helm-cli-ls/spec.md`

## Context

The queue surface could hide running work under finished history, blend several
jobs into one percentage, and leave long copies without a truthful current-file
track. Frontends were tempted to invent route, bytes and speed from the panes
they happened to show. That collides with P2: if helm-cli cannot see the same
facts, the feature is not finished.

## Decision

The engine records transfer observation on the same runner path that already
counts bytes (generic copy, fast-copy segments, copy-then-delete move). Route,
phase, current-file counters, per-item outcomes and monotonic timing samples
are engine state. Frontends and helm-cli only query them. Missing facts are
`Unknown` / unavailable — never inferred from the current listing or the
current-item row.

Queue inspection is a separate index from byte progress. Active includes every
unfinished job through paging and is independent of History’s retention cap.
History is newest-first among terminal jobs. A fixed-size summary feeds the
closed band so painting it does not fetch every active page. Byte updates bump
job generation, not order generation.

The shared API is additive: bounded window queries (max 128 rows), a transfer
detail query, a file-outcome window, and session-scoped issue acknowledgement.
Existing `Jobs` / `Job` / `JobErrors` / pause / resume / cancel / conflict /
Undo stay. There is no observation daemon; a second process reports volatile
samples unavailable rather than inventing a service.

The desktop band addresses one or two jobs, or a named featured job plus counts
for larger queues. It never shows a blended queue percent. Queue and Details
are separate targets. Each row keeps fixed Details / Pause-Resume-Review /
Cancel slots; a missing action leaves its slot empty.

File outcomes stay bounded (128-row windows, 1,024 retained per job, 8,192 per
engine). Settled transferred bytes are measured streams, not pre-scan estimates
and not a split of the current item.

## Alternatives considered

- **Reverse the recent-N job array for History** — still drops older running
  work and can bury errors under finished copies.
- **Let the desktop invent route/bytes from the panes** — fastest UI, and it
  lies whenever the user has navigated away or the other pane is unrelated.
- **A daemon so `helm-cli queue` can watch another process live** — extra
  process and protocol for volatile samples that already exist in-process.
- **Blended aggregate percent on the desktop band** — the shell’s previous
  many-job presentation; it hides which job the controls would hit.
- **Chosen** — engine-owned observation, Active/History indexes, additive
  bounded queries, no daemon, individually addressed desktop rows.

## Consequences

### Positive
- Desktop, CLI and TUI read the same typed facts; helm-cli proves destination
  bytes and window bounds without a GUI.
- Unfinished work cannot be paged out by History growth.
- Copy accounting does not grow an unbounded file list or a timer per job.

### Negative
- Volatile speed/ETA is this-process only; a reopened queue must say
  unavailable instead of looking precise.
- The TUI still consumes `JobInfo` aggregates; this change does not redesign
  that strip.

### Neutral
- Visual mockups are written-spec references, not accepted pixel goldens.
- Issue acknowledgement is session-scoped; recovered errors may reappear after
  restart.

## References

- Archive: `openspec/changes/archive/2026-09-09-workspace-operations-redesign/`
- Promoted specs: `openspec/specs/operation-engine/spec.md`,
  `openspec/specs/frontend-api/spec.md`, `openspec/specs/queue-ui/spec.md`,
  `openspec/specs/helm-cli-ls/spec.md`, `openspec/specs/desktop-playwright/spec.md`
