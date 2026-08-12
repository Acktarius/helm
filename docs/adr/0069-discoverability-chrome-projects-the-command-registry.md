# 0069. Discoverability chrome projects the command registry

- **Status**: Accepted
- **Date**: 2026-08-12
- **Area**: Desktop shell / V2-b discoverability
- **Related**: openspec/changes/archive/2026-08-12-v2-b-function-key-bar/, ADR-0068

## Context

V2-b adds several always-visible surfaces that expose existing core commands to
the mouse (function-key bar first; context menu and F1 help overlay to follow).
Each could carry its own hardcoded list of command labels and key-caps and its
own dispatch call, which would let the surfaces drift from the loaded keymap
(showing `F5 Copy` after the user rebound copy) and would multiply command
dispatch paths just as ADR-0068 collapsed them into one gateway.

## Decision

Desktop discoverability chrome is a **projection of the live command registry**,
not a hand-authored copy. A surface renders from `Query::Commands` — `title` for
the label and the current `bindings` for the key-cap — so a rebound or unbound
command moves the cap with no code change; a pure projector (mirroring
`sortHeaders.ts`) turns the registry into the button model and is unit-tested,
while the DOM component is proven only in the real-WebKit product loop. Dispatch
reuses the command palette's execute-then-route path
(`shouldExecuteFromPalette` + the shell's post-execute `shellOverlayForCommand`
routing) through the one workspace `CoreCommandGateway` (ADR-0068) — a chrome
click introduces **no new gateway call site** and the boundary inventory audit
enforces that. A surface owns only its own presentation and any visibility
preference; it holds no file-panel, registry, or keymap domain state. A
persisted UI preference for such chrome is an additive, optional, defaulted
field in the v1 settings schema, toggled from Settings, applied before first
render — the `pane_split_percent` pattern, no schema-version bump.

## Alternatives considered

- **Hardcode each surface's labels and key-caps** — rejected: guaranteed to
  drift from a rebound keymap, the exact "generated from the live keymap"
  failure V2-b exists to prevent.
- **Give each surface its own dispatch path** — rejected: reintroduces the
  multiple-dispatch-path race ADR-0068 closed and bypasses the boundary audit.
- **Put the fn-bar visibility toggle in a bar menu item** — rejected: hiding it
  would then have no discoverable way back; Settings is the sanctioned home
  (D12, "hideable in settings").
- **Chosen: registry projection + palette routing + additive setting** — one
  rule every V2-b chrome surface reuses, with drift and dispatch-bypass both
  caught by existing gates.

## Consequences

### Positive
- The fn-bar (and the coming context menu / help overlay) cannot drift from the
  keymap; a rebind is reflected automatically.
- No new dispatch seam or command contract growth; the gateway ordering and its
  audit stay intact.
- Pure projectors are cheaply unit-tested; only real behaviour needs the webview.

### Negative
- Each surface pays one `Query::Commands` read and depends on the registry being
  populated; an empty/failed registry renders labelled-but-capless buttons that
  still dispatch by id (a deliberate graceful degrade, not a crash).

### Neutral
- Surface visibility that users toggle grows the settings schema by one additive
  optional field each; older readers ignore it and legacy files default it.
- "Help" waits for the F1 help-overlay slice; a menu item with no command would
  be a stub, so it is omitted until that command exists.

## References

- Archive: openspec/changes/archive/2026-08-12-v2-b-function-key-bar/
- Builds on: ADR-0068 (one desktop gateway owns core command dispatch)
- Promoted specs: openspec/specs/desktop-discoverability/spec.md,
  openspec/specs/settings-store/spec.md
