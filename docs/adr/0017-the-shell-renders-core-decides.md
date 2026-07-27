# 0017. The shell renders; core decides. The bridge forwards and nothing more

- **Status**: Accepted
- **Date**: 2026-07-27
- **Area**: apps/helm-desktop / frontend boundary
- **Related**: openspec/changes/archive/2026-07-27-phase-2b-i-desktop-shell/, ADR-0004, ADR-0009, ADR-0010

## Context

Phase 2A built the whole UI *state* layer in `helm-core` — panes, tabs, cursor, selection, sort,
filter, history, command registry, keymap — and proved it through `helm-cli`. Phase 2B-i put a
window on top. The question a window forces, which a CLI never does, is where behaviour lives when
there is a render loop tempting you to keep it close.

Two pressures push the wrong way. A frontend that mirrors core's state renders faster and feels
simpler. A frontend that handles arrow keys itself avoids a round trip per keystroke. Both are
locally reasonable and both would make a second frontend a rewrite instead of a data file.

There is also an open risk. R9 — whether WebKitGTK can hold 60 fps on Linux — is unresolved, and
the escape hatch is "the same SolidJS app in a different shell". That hatch is only cheap while
everything Tauri-shaped is confined to one place.

## Decision

The desktop shell **owns one `Workspace` and renders what core reports**. It holds no state core
owns: not the cursor, not the selection, not the active pane, not the sort or filter or tab set.
The frontend keeps only what a renderer must — scroll offset, viewport geometry, and the last
window it was handed.

Every crossing of the boundary goes through one **bridge** module that forwards to
`helm_core::handle_command` / `handle_query` and does nothing else: no key mapping, no sorting, no
filtering, no path arithmetic, no caching. That constraint is enforced by tests that read the
module's own source, because behaviour cannot distinguish "asked core and got `nav.parent`" from
"looked up `nav.parent` locally and asked core to run it".

Keys are **transcribed, never mapped**: the frontend turns a `KeyboardEvent` into a chord *name*
and asks core what it means. If per-keystroke resolution ever proves too slow, the remedy is a
core-side binding-table query, never a keymap in the frontend.

## Alternatives considered

- **Mirror core state in a frontend store for responsiveness** — rejected: two sources of truth
  for a selection is a display bug today and a delete aimed at the wrong file once Phase 3A-ii
  lands, because the selection is what an operation acts on.
- **Handle navigation keys locally, forward the rest** — rejected: it is exactly what makes a
  second frontend a rewrite, and P3's keymap contract is a core snapshot gate (ADR-0009).
  Measured instead: resolution costs **1.3 µs** per keystroke in a debug build, ~0.008% of a frame.
  The optimisation was premature by four orders of magnitude.
- **Let the bridge grow small conveniences** — rejected: each one is individually harmless and
  collectively the reason the shell stops being swappable. The structural test exists because a
  reviewer can hold this line today and forget in six months.

## Consequences

### Positive
- A second frontend consumes the same API rather than reimplementing behaviour; the TUI at Phase
  3½ inherits the keymap as a data file.
- R9's escape hatch stays a configuration change. The frontend talks to `helm-api`, so swapping
  the shell replaces one thin module.
- The rule caught real violations twice during the change itself — including one of mine, where an
  acceptance-mode query was added to the bridge and the guard failed it immediately.

### Negative
- Every interaction pays a round trip. Measured at ~1 ms idle (well inside R2's 5 ms budget), but
  under a saturated main thread an answer can wait ~15 ms to be *delivered* — scheduling, not
  transport, and worth remembering when the operation engine pushes progress into the same loop.
- The frontend cannot be optimised locally without violating the rule. That is the point, and it
  will feel wrong at some future moment when it would have been easy.

### Neutral
- The shell ships behind an unresolved R9, deliberately. The instrument to answer it is built and
  automated; what is missing is hardware. Shipping behind an open risk is affordable **because**
  of this decision, not despite it.

## References

- Archive: `openspec/changes/archive/2026-07-27-phase-2b-i-desktop-shell/`
- Specs: `openspec/specs/desktop-shell/spec.md`, `openspec/specs/file-panel/spec.md`,
  `openspec/specs/keymap/spec.md`
- The enforced boundary: `apps/helm-desktop/src/bridge.rs`
