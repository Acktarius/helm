# 0101. The toolbar is one global strip that resolves its pane at activation

- **Status**: Accepted
- **Date**: 2026-09-08
- **Area**: Desktop shell
- **Related**: ADR-0072; ADR-0100; `openspec/changes/archive/2026-09-08-workspace-shell-redesign/`; `openspec/specs/desktop-shell/spec.md`

## Context

The approved workspace images draw a single toolbar spanning the window above
both panes: back/forward/up, Locations, New folder, Quick view, Find files,
Settings. One strip over two panes raises a question no pane-owned control has
to answer — which pane does a click act on? A control that captures its target
when it is drawn will act on the wrong pane whenever focus moves between render
and click, and the failure is silent: a folder created in the other pane looks
like a user mistake.

Hiding the bottom shortcut bar (`ui.fn_bar_hidden`) makes this load-bearing in
a second way. That bar previously owned the only route to Settings, Keyboard
Help and Themes, so hiding it removed them from the product.

## Decision

Every new shell control SHALL dispatch through the one workspace-wide
`CoreCommandGateway` or its approved overlay/job adapter, and SHALL resolve its
target **at activation, never at render**. Commands that carry an explicit
`PaneArgs` resolve the active side at the moment of the click; every other
command travels with no pane and lets core resolve its own active side. No
toolbar control may hold pane, tab, selection or keymap truth.

Find and the Settings/Help/Themes menu SHALL live in the toolbar, so they
survive `ui.fn_bar_hidden`. The shortcut bar drops to eight actions and keeps
its key-caps from the live keymap.

Correctness here is proved by a **product** test, not a unit test: the two panes
are pointed at different directories and the same button is driven from each,
asserting the created directory's real path on disk and its absence in the other
pane. A single-direction test cannot discriminate, because most toolbar commands
carry no pane at all.

## Alternatives considered

- **Per-pane toolbars** — rejected: doubles the chrome the reference draws once,
  and the approved images show one strip.
- **Capture the active pane when the toolbar renders** — rejected: this is the
  bug, not a simplification. Solid re-renders are not tied to focus changes.
- **Give every toolbar command an explicit pane argument** — rejected: it would
  fork behaviour from the palette, context menu and chord paths, which already
  let core resolve the active side. Only `panel.drive_menu` needs one, because
  its `PaneArgs` has no default.
- **Chosen** — one gateway, resolve at activation, explicit pane only where the
  command's own arguments require it.

## Consequences

### Positive
- Overlay access survives a hidden shortcut bar; the preference stops being a
  way to lose Settings.
- One dispatch route for every shell surface keeps the command-boundary
  inventory meaningful.
- A concurrent pane change cannot redirect an operation already in flight.

### Negative
- The toolbar's own pane resolution is exercised by exactly one command, so a
  regression in it would only show through `panel.drive_menu`.
- Errors reaching the strip through `driveMenuFor` needed containment added by
  hand; it is not free from the shared route.

### Neutral
- Native OS window decorations stay native; the toolbar draws only the client
  strip below them.
- Core keybindings are unchanged — the toolbar adds a second way to reach
  existing commands, never a new one.

## References

- Archive: `openspec/changes/archive/2026-09-08-workspace-shell-redesign/`
- Specs: `openspec/specs/desktop-shell/spec.md`,
  `openspec/specs/desktop-discoverability/spec.md`
- Product proof: `apps/helm-desktop/frontend/e2e/toolbar-active-context.spec.ts`
- Open gap: deferral `02-4-activity-strip` (errors are actionable in the job
  panel, not the strip), recorded in
  `design/workspace-refresh/evidence/workspace-shell-redesign/README.md`
