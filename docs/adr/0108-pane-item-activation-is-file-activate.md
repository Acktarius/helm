# 0108. Pane item activation is one shared `file.activate` command

- **Status**: Accepted
- **Date**: 2026-09-10
- **Area**: Core, platform, keymap, desktop, TUI, CLI
- **Related**: ADR-0017; ADR-0028; ADR-0044; ADR-0057; [pane-item-activation archive](../../openspec/changes/archive/2026-09-10-pane-item-activation/); `openspec/specs/system-open/spec.md`; `openspec/specs/file-panel/spec.md`; `openspec/specs/keymap/spec.md`

## Context

Double-click previously placed the cursor and dispatched `nav.enter`, which
opens directories and archives and ignores ordinary files. Users expect Enter
and double-click to open an associated application or launch a runnable
executable as well. `file.open_system` already opens local associations; it
is not a launch path and must stay the explicit Open-with-system command.

## Decision

Ship one core command, `file.activate`, as the shared activation path for the
current row or an explicitly validated rendered target (source identity,
generation, view index). Directories, synthetic parents, and supported
archives keep existing navigation. Runnable OS targets launch through a
platform launcher with exact argv or native APIs, off the workspace lock,
detached from workspace lifetime. Ordinary local files reuse association
open. Marks are not the activation source; OS handoffs leave unrelated marks
in place.

Default pane Enter binds `file.activate`. Ctrl+PageDown remains `nav.enter`
(navigation-only). F3 View, F4 Edit, and `file.open_system` keep their
meanings. Overlays and editors that own Enter consume it. User keymap
overrides stay authoritative. Typed refusals (unsupported runnable form,
missing OS path, stale listing) surface as existing `reason — action`
errors, not silent no-ops.

Native launch proof is per OS: Linux product loops are required; Windows and
macOS compile/unit coverage is not a substitute for launch validation on
those hosts.

## Alternatives considered

- **Keep Enter/`nav.enter` and teach `nav.enter` to open files** — would
  change scripts and archive contracts that rely on navigation-only enter.
- **Separate Open vs Launch commands on Enter** — two chords for one user
  gesture; classification belongs behind the platform boundary.
- **Launch from the listing/hover path** — extra filesystem work on the
  bounded listing; classify on demand at activation.
- **Shell-string spawn (`cmd /C start`, interpolated shebang lines)** —
  metacharacters in paths become command syntax; pass structured argv.
- **Chosen** — one `file.activate` command, `nav.enter` preserved, platform
  launcher off the lock.

## Consequences

### Positive

Keyboard, mouse, context-menu Open, TUI, and helm-cli share one handler.
Launch does not hold the workspace lock. Failures are typed and visible.

### Negative

Windows and macOS native activation remain compile/unit until those hosts
run the product loop. Inline-rename Enter vs launch is deferred to
`pane-inline-rename`. Inactive-pane double-click still switches pane first
in the shell, then activates.

### Neutral

Find overlay Enter stays `find.jump`. Find-results pane mode still reveals
the parent via existing `enter()` / jump behavior when `file.activate` runs
there.

## References

- Archive: `openspec/changes/archive/2026-09-10-pane-item-activation/`
- Promoted specs: `openspec/specs/system-open/spec.md`,
  `openspec/specs/file-panel/spec.md`, `openspec/specs/keymap/spec.md`
- Native audit: `docs/reports/pane-audit-2026-09-09/`
