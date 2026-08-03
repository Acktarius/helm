## Context

MVP-PLAN Phase 2B-ii requires command palette, hotlist UI, and history UI.
Core already has `Query::Commands` (fuzzy), `Query::Hotlist`, per-tab
`History` stacks, and keymap bindings. The desktop shell never opens UI for
those chords; `palette.open` / `nav.history_list` are permanently
`CommandNotWired`. History stacks are not on `TabSnapshot`.

Brainstorm locked three `<dialog>` overlays, noop wiring, hotlist picker for
`hotlist.go` name-needed, and a history query. Drive menu, restore, and
Playwright are out.

## Goals / Non-Goals

**Goals:**

- Palette / hotlist / history usable from the desktop via TC chords.
- Product logic stays in core; overlays are thin.
- History list data comes from a bounded API query.
- Autorun proves at least one open→pick path on a real window.

**Non-Goals:**

- Alt+F1/F2 locations menu; session restore; Playwright; hotlist disk
  persistence; redesign of NamePrompt/Intro.

## Decisions

1. **Noop UI entry commands** — attach handlers for `palette.open` and
   `nav.history_list` that return `Ok(())` without mutating workspace. Update
   the registry test that currently asserts `CommandNotWired` for those ids
   (keep `panel.drive_menu` unwired).
2. **History query** — add `Query::TabHistory` (active tab of active side, or
   explicit pane/tab ids) returning bounded `back` / `forward` path lists
   (`VPathRepr`). Prefer a dedicated query over bloating every
   `TabSnapshot` (ADR-0002 — history depth is small but workspace snapshots
   are frequent). Snapshot-guard + regenerate TS.
3. **Hotlist picker vs NamePrompt** — when chord resolution / execute path
   would show `needsName` for `hotlist.go`, open `HotlistOverlay` instead.
4. **Shared chrome** — small helper or conventions for dialog showModal,
   Esc, focus restore, chord suppression flag (extend intro/name-prompt
   suppress pattern).
5. **History pick action** — navigate active tab to chosen path via existing
   navigation (`nav.enter`-style path open / workspace navigate API already
   used by hotlist.go). Prefer reusing the same navigate-to-path path
   hotlist uses rather than inventing a new command unless required.
6. **Autorun** — extend `HELM_UI_AUTORUN` with an overlays scenario (or
   dedicated value) that opens palette, executes a known command, asserts
   side effect; optional second step for hotlist add→go.

## Risks / Trade-offs

- [Risk] Noop commands look like “fake success” → Mitigation: specs state
  they are UI entry points; desktop MUST open overlay; helm-cli may print
  success with no UI (P2: CLI documents entry-point noops).
- [Risk] History navigate from list duplicates hotlist.go semantics →
  Mitigation: shared navigate helper in core if one exists; else execute
  equivalent path open.
- [Trade-off] Dedicated `Query::TabHistory` vs embedding in Workspace —
  choose dedicated to keep Workspace slim.
