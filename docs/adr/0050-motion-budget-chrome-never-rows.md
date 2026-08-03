# 0050. Motion lives on chrome and never on rows, enforced by a gate

- **Status**: Accepted
- **Date**: 2026-08-02
- **Area**: helm-desktop frontend
- **Related**: openspec/changes/archive/2026-08-02-phase-7-ux-polish/, ADR-0049

## Context

P1's scroll budget is the shell's hardest constraint: the panel virtualizes a
100k-row directory, and `.panel__rows` is re-translated every scroll frame. A
transition on a row is a frame the budget cannot spare. Phase 7 adds a motion
pass, which is exactly the kind of change that quietly puts a transition on a
row two years from now.

## Decision

- Transitions and animations appear **only** on chrome — tab strip, queue
  strip, overlays, prompts, progress bar, empty-state entrances — run ≤200ms
  with an ease-out curve, and degrade to instant under
  `prefers-reduced-motion` while state indicators stay *visible*.
- Nothing may target `.row`, its BEM descendants, or anything inside the
  virtualized window.
- The rule is **machine-enforced**, not documented and hoped for:
  `scripts/check-row-motion.mjs` parses the stylesheets and fails on four
  shapes — a selector naming `.row` (including `.row--selected` /
  `.row__name`), a universal selector that reaches rows, an inherited property
  animated on a row ancestor (resolved through `@keyframes` too), and motion
  declared directly on `.panel__scroller` / `__spacer` / `__rows`.
- Looping busy indicators (the 1s streaming pulse, the 1.2s indeterminate bar)
  are exempt from the ≤200ms ceiling: it governs state *transitions*, and a
  200ms infinite loop is a strobe.

## Alternatives considered

- **State the rule in a comment only** — rejected: the first version of the
  checker excluded `-` and `_` from its match, so every BEM row selector
  slipped through. A guard nobody has watched fail is decoration; this one is
  verified against 19 violation shapes and 6 negative controls.
- **A transition-group dependency for enter/exit** — rejected: a new
  dependency to animate one panel's exit.

## Consequences

### Positive
- A future edit that animates a row fails CI instead of costing frames.
- Reduced-motion is honoured globally rather than per-rule.

### Negative
- The queue strip animates open but closes instantly: it unmounts, and CSS
  cannot animate an exit. Keeping it mounted would resize the panes row every
  frame next to a `clientHeight`-reading panel — the exact hazard this ADR
  exists to prevent.
- The checker's coverage is selector-shaped; inline styles and JS-driven
  animation are outside it, as its own blind-spot list records.

## References

- Archive: `openspec/changes/archive/2026-08-02-phase-7-ux-polish/`
- Spec: `openspec/specs/desktop-theming/spec.md` — "Motion budget"
