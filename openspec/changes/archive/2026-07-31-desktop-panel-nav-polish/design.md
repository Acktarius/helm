## Context

Every executed chord currently calls `refetch()` on the workspace `createResource`, which recreates pane props and forces the virtualized panel through a heavy refresh — visible as flicker on Up/Down. The panel never adjusts `scrollTop` when `cursor_index` moves off-screen.

## Goals / Non-Goals

**Goals:** usable keyboard navigation — visible cursor, clearer selection, parent via known chords, less flicker on cursor moves.

**Non-Goals:** 60 fps R9 gate; `..` row; 2B-ii features; theme system redesign.

## Decisions

1. **`scrollTopToRevealCursor`** pure helper beside `windowFor`; FilePanel applies it when `cursor_index` changes, then `needsRefetch` / fetch as today.
2. **Refresh class** — cursor/selection/pane-switch commands refresh the active panel window (and workspace only when path/tabs/totals may change). Listing-mutating and nav.enter/parent/root always `refetch()` workspace.
3. **Tokens** — bump `--selection-bg` / `--cursor-outline` for stronger contrast in dark default; keep cursor=outline, selection=fill.
4. **Parent** — verify bindings; no new command.

## Risks / Trade-offs

- [Risk] Under-refetching after a command that changed listing without an event → Mitigation: keep workspace refetch for any file.* / nav.enter|parent|root|refresh / tab commands; only skip for a documented allowlist of cursor/selection ids.
- [Risk] Scroll-follow fights user scroll during mouse use → Mitigation: only adjust when cursor leaves the visible range (reveal), not on every move inside the viewport.

## Open Questions

None — scope locked.
