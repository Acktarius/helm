# 0104. A dialog handoff is owned by the shell, not by either dialog

- **Status**: Accepted
- **Date**: 2026-09-08
- **Area**: Desktop shell / overlay lifecycle
- **Related**: ADR-0103; `openspec/changes/archive/2026-09-08-workspace-keyboard-help-redesign/`; `openspec/specs/desktop-shell/spec.md`; `openspec/specs/desktop-config-ui/spec.md`

## Context

Keyboard Help now offers "Customize this shortcut", which must open Settings on
Keymap with one exact command selected, and offer a way back that preserves what
the user was reading. That is a round trip between two modal dialogs, and every
obvious way to build it is a leak.

If Help opens Settings, two modals are briefly up at once and focus belongs to
neither. If Settings remembers where it came from, an ordinary Settings visit
inherits a stale "Back" action from someone else's round trip. And between the
two — Help closed, Settings not yet open — no overlay flag is set, so the shared
chord suppression lapses and a keystroke aimed at a dialog reaches the panes.

## Decision

One shell-owned context object owns the whole round trip. It holds the
originating filters, the optional target command id, and the fact that a visit
is live; the dialogs only report intent to it.

The order is fixed and tested: **close Help, then open Settings** (never both
modal); on return, **close Settings, then reopen Help**. The gap between them is
itself a suppression state, so workspace chords stay blocked while neither
dialog is open. "Back to Keyboard Help" exists only while a visit is live, so an
ordinary Settings opening cannot show it. Back waits for whatever Keymap already
dispatched before closing — a write in flight is never discarded to make the
transition look quick — then reopens Help on the remembered filters with a
**fresh** registry query, so the reference cannot teach the binding the user just
replaced. Done ends the visit and hands the workspace back the origin captured
when Help first opened; the next independent opening starts clean.

The destination refuses to improvise: a handed-over command id that is no longer
registered shows a missing-command state and disables its actions rather than
selecting whatever came first.

Future dialog-to-dialog handoffs take this shape rather than teaching two
dialogs about each other.

## Alternatives considered

- **Let Help open Settings directly and pass a callback** — shortest diff, and
  the one that produces both the simultaneous-modal window and the stale Back
  action.
- **Keep a `cameFromHelp` flag inside Settings** — puts the round trip's memory
  in the dialog that outlives it; an ordinary visit then has to remember to
  clear it, and one missed reset is a stale return link.
- **Nest Keymap inside Help as a sub-view** — no handoff at all, but it forks
  the keymap editor: capture, conflict reporting, presets and persistence would
  need a second implementation or a shared component with two owners.
- **Chosen** — one context in the shell; dialogs report intent, the shell
  sequences the transition.

## Consequences

### Positive
- Only one modal is ever open, and chord suppression has no gap to leak through.
- Help's filters, and the origin control focus returns to, survive a round trip
  neither dialog is alive for.
- The Keymap editor keeps exactly its existing capture/conflict/persistence
  behaviour; the handoff adds an entry point, not a second editor.

### Negative
- The shell carries three more signals and a controller for a flow that touches
  two dialogs, so the round trip is not readable from either dialog alone.
- Two `<dialog>` close paths now branch on a pending-intent flag (Help's
  customize, Settings' back) — a third intent would want a better shape than a
  boolean.

### Neutral
- Dismissal still goes through `HTMLDialogElement.close()` in both dialogs; the
  intent flag only decides which callback the single `onClose` fires.

## References

- Archive: `openspec/changes/archive/2026-09-08-workspace-keyboard-help-redesign/`
- Specs: `openspec/specs/desktop-shell/spec.md`, "Help participates in the
  shared overlay lifecycle"; `openspec/specs/desktop-config-ui/spec.md`,
  "Help customization opens the exact Keymap context"
- Code: `apps/helm-desktop/frontend/src/overlays/helpHandoff.ts`,
  `src/overlays/helpFocus.ts`, `src/overlays/suppress.ts`
- Guards: `src/overlays/helpHandoff.test.ts`, `src/overlays/helpLifecycle.test.ts`,
  `e2e/keyboard-help-redesign.spec.ts` (real toolbar → rebind → Back, verified
  through `helm-cli keymap list`)
