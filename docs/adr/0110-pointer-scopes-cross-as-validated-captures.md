# 0110. A pointer target crosses to core as a captured scope core re-validates

- **Status**: Accepted
- **Date**: 2026-09-12
- **Area**: crates/helm-core (selection, interchange) / apps/helm-desktop, apps/helm-cli
- **Related**: openspec/changes/archive/2026-09-12-pane-mouse-actions/, ADR-0106, ADR-0107, ADR-0104

## Context

Mouse work in the pane names things the keyboard never had to: the folder
behind a background right-click, and the child directory under a drag at the
moment the button is released. Both are read from the DOM, both take time to
travel to core, and in between the listing can sort, restream, refresh or
navigate away. The frontend already holds a path string for each — the cheap
move is to send that path and let core act on it. That is precisely how a drop
lands in the wrong directory after a refresh, or how folder Properties opens
the folder the user left rather than the one they clicked.

## Decision

A pointer target crosses the boundary as a **capture that core issues and core
re-validates**, never as a bare path. The frontend asks core to capture a scope
(`select.context_prepare` with `folder: true`, or a `FileDestination` carrying
`source_id` and row), and core hands back a token bound to the tab, the
listing's `source_id` and — for row-shaped captures — its generation and
selection revision. Every action re-validates before it writes. A capture that
no longer describes the same thing is refused with a typed error
(`ContextScopeStale`, `CursorGenerationMismatch`) and **queues no job**.

Two rules follow from what each capture actually names:

- A **folder** scope survives marks, sorts, landed batches and rescans — the
  folder is the same folder however its rows are ordered — and dies on a tab
  change or navigation.
- A **row** scope dies on a new generation, because the row it named may have
  moved.

The destination is resolved at **drop time**, not at first hover, and the same
resolver serves in-app drags, OS drops and the `helm-cli` `query destination`
directive, so a scripted transfer and a mouse drag cannot disagree.

## Alternatives considered

- **Send the resolved path** — simplest, and wrong under exactly the conditions
  mouse use creates: the window between reading the DOM and core acting on it.
- **Let the frontend re-check before sending** — moves an invariant core must
  hold into a caller core cannot audit; a second caller (the CLI) would have to
  reimplement it identically.
- **Version the whole listing and refuse any change** — would refuse the folder
  menu on any streaming or actively-watched directory, which is the common case
  on a large folder.
- **Chosen** — core issues the capture, core refuses it, and the refusal is
  typed so callers can tell "stale" from "failed".

## Consequences

### Positive
- A stale capture writes nothing; the refusal is observable and testable on
  disk, not inferred from success text.
- The CLI and the desktop share one contract, so `helm-cli` can prove drop
  behaviour headlessly.
- The two staleness rules are stated per capture shape rather than guessed per
  call site.

### Negative
- Every pointer action is a two-step exchange (capture, then validate-and-act),
  which is more traffic and more state than sending a path.
- The asymmetry between folder and row staleness is a real trap: tightening the
  folder rule to match the row rule looks like a cleanup and silently breaks the
  folder menu on streaming directories. A core test now guards it.

### Neutral
- Frontends may keep their own hover feedback, but it is presentation only; the
  destination of record is the one core validates.

## References

- Archive: openspec/changes/archive/2026-09-12-pane-mouse-actions/
- Promoted specs: openspec/specs/frontend-api/spec.md, openspec/specs/file-panel/spec.md,
  openspec/specs/file-interchange/spec.md, openspec/specs/helm-cli-ls/spec.md
