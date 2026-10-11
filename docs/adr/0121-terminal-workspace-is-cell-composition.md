# 0121. The terminal workspace is a cell composition of the shared core

- **Status**: Accepted
- **Date**: 2026-10-11
- **Area**: Terminal frontend
- **Related**: ADR-0027; ADR-0071; `openspec/changes/archive/2026-10-11-workspace-tui-redesign/`; `design/workspace-refresh/TUI.md`; `openspec/specs/helm-tui/spec.md`

## Context

ADR-0027 makes `helm-tui` an in-process frontend of the same core as the desktop. The desktop workspace refresh then left the terminal behind: file rows, prompts, and task screens did not share one hierarchy. The terminal still had to stay usable at 80 columns, over plain SSH, and without a graphics protocol or a required icon font.

## Decision

The terminal workspace is composed in cells, not by copying desktop pixel geometry.

Layout computes the content rectangle before any window query. The 80-column dual-pane threshold stays. Below that width only the active pane renders, and the other pane stays identifiable as the destination. At 80×24 with a closed filter and one activity row, both panes expose at least 15 file rows. Compact browse stays usable at 24×6.

Cursor and selection are independent markers. Two cells survive monochrome; semantic color adds clarity where the terminal has it. Reverse video is not the only signal for both states.

Jobs, Find, the viewer, Settings, and Help are full-screen tasks that own their input. Short prompts are bounded dialogs with fixed actions and scrollable bodies. Drafts, addresses, and focus survive resize and refresh.

Operations, network, favorites, settings, keymap, and viewer search stay on the shared core. The terminal does not add a second engine, a private favorite store, or a graphics protocol.

Appearance is proved with deterministic cell and style captures. Domain effects are proved by driving the real `helm-tui` binary. Browser design studies are design material, not terminal acceptance.

## Alternatives considered

- **Copy desktop spacing into terminal rows** — rejected because the extra chrome consumes the file rows the 80×24 budget exists to protect.
- **Reverse video as the only cursor and selection signal** — rejected because one attribute cannot show both states, including on a monochrome terminal.
- **A terminal-specific queue, connection, or favorites engine** — rejected because the shared chain already owns those rules, and a second loop would drift from the desktop.
- **Browser mockups as the acceptance gate** — rejected because they do not prove terminal cells, styles, or domain side effects.

## Consequences

### Positive

- One core owns jobs, connections, favorites, settings, and keymap. The terminal is a presentation and input owner.
- Wide, narrow, and minimum terminals share one layout rule, so a later screen can reuse the same rectangle and focus contract.
- Cell captures and real-binary journeys stay separate, so a paint change cannot be mistaken for a domain proof.

### Negative

- Extra chrome reduces visible rows. The 15-row floor at 80×24 and the 24×6 browse floor are now constraints, not preferences.
- Geometry expectations in older prompt tests had to move with the new layout. Domain assertions stayed.

### Neutral

- Theme ids, store schemas, and the default command bindings stay. Daylight is the label for the stored `light` theme.
- Desktop Escape still hides Find. Terminal Escape still cancels it.

## References

- Archive: `openspec/changes/archive/2026-10-11-workspace-tui-redesign/`
- Design: `design/workspace-refresh/TUI.md`
- Spec: `openspec/specs/helm-tui/spec.md`
