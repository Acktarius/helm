# 0082. Viewer focus is frontend state; document kinds are answer fields, not modes

- **Status**: Accepted
- **Date**: 2026-08-25
- **Area**: desktop-viewer / internal-viewer / system-open
- **Related**: openspec/changes/archive/2026-08-25-quick-view-focus-and-rich-preview/, ADR-0042 (internal viewer), openspec/specs/desktop-viewer/spec.md, openspec/specs/system-open/spec.md

## Context

Total-Commander users expect to click the quick-view pane and drive it with
PageUp/PageDown/arrows, but the shell had no focus concept beyond the
core-owned active pane, and the desktop-viewer spec required quick view to
never steal the keyboard. Separately, document formats (pdf, office, epub)
fell through the binary heuristic into hex dumps, and rendering them for
real (pdf.js etc.) would violate the viewer's never-full-file-load rule and
add a major dependency.

## Decision

**Quick-view focus is pure frontend presentation state.** Clicking the
preview moves DOM focus and flips a routing predicate; the global key route
lets nav keys fall through to native scrolling while focused, and Esc/Tab/
click-out restore the panel. Core `active_side` and the quick-view session
contract are untouched — no core "focused surface" state exists, and Tab
while focused never dispatches `panel.switch`.

**Document formats are an additive answer field, not a viewer mode.** The
session detects a curated extension list once at open and reports
`document_kind` on view/quick-view answers; mode resolution (and the
configured-default-mode contract) is unchanged. The desktop renders an info
card with an "Open in system viewer" action instead of hex; explicit hex
still wins. Rich rendering (markdown, PDF) stays deferred to the roadmap R3
tech-stack decision.

**`file.open_system` mirrors `file.edit`'s external-process discipline**:
LocalProvider-only, detached spawn via the platform opener (xdg-open /
open / cmd start), typed refusals before anything spawns, injectable fake
for tests, registry-probe exclusion for the same reason as `file.edit`.

## Alternatives considered

- Core-owned focused-surface state — rejected: core has no reason to know
  about a scroll-focus nicety; frontends would all pay for one shell's UX.
- Explicit scroll commands through the keymap — rejected: duplicates native
  scrolling with no headless value.
- A `Document` viewer mode — rejected: would ripple into mode resolution
  and the configured-default contract for what is presentation.
- Embedding pdf.js / a markdown renderer — rejected here: new frontend
  layer (ADR-level), conflicts with bounded reads.

## Consequences

### Positive
- The unfocused path is byte-identical to before, pinned by tests — panel
  navigation cannot regress from the bypass.
- Core additions (span kinds, document kinds, the command) are
  frontend-neutral; the TUI can adopt them without rework.

### Negative
- The click-a-listing exit relies on the browser's native
  focus-follows-click default with no app-owned implementation (finding
  F92); the e2e shim cannot drive it.

### Neutral
- Highlighting stays the window-local best-effort engine (now 20+
  extensions + a number kind); syntect/tree-sitter remains a future
  decision.

## References

- Archive: openspec/changes/archive/2026-08-25-quick-view-focus-and-rich-preview/
- Promoted specs: openspec/specs/desktop-viewer/spec.md,
  openspec/specs/internal-viewer/spec.md, openspec/specs/system-open/spec.md,
  openspec/specs/command-registry/spec.md
- Product loop: `openspec/changes/archive/2026-08-25-quick-view-focus-and-rich-preview/scripts/e2e-quick-view.sh`
