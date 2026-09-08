# 0103. Help groups registry metadata for reading, and never re-files it in core

- **Status**: Accepted
- **Date**: 2026-09-08
- **Area**: Desktop discoverability / command registry
- **Related**: `openspec/changes/archive/2026-09-08-workspace-keyboard-help-redesign/`; `openspec/specs/desktop-discoverability/spec.md`

## Context

Keyboard Help renders every registered command. Core files those commands under
ten enum values (`Panel`, `Cursor`, `Hotlist`, `Palette`, `Ui`, …) chosen for
dispatch, not for reading: `Hotlist` means nothing to someone looking for
"saved places", `Cursor` and `Selection` are one idea to a user and two to the
keymap, and the five `connections.*` commands sit under `Navigation` while a
user hunting for "connect to a server" looks under Locations.

The obvious fixes are both wrong. Renaming the core categories to read well
changes a wire enum that the palette, the CLI listing and the TUI all consume,
to suit one dialog. Hand-maintaining a second, readable command catalogue in the
frontend guarantees that the day a command is added, one of the two lists is
already wrong — the defect this dialog exists to prevent.

## Decision

Presentation grouping is a **frontend projection over the live registry**, and
core metadata is never changed to serve it. Help SHALL derive eight fixed
groups from `CommandInfo.category`, apply the one per-id override
(`connections.*` → Locations) **before** filtering and counting, keep the raw
category verbatim in that row's details, and put any category this build does
not recognise into a labelled fallback group rather than dropping it.

The projection is bound by three invariants, all asserted: the unfiltered
result set equals the registry's unique id set; a command appears exactly once;
and the fixed navigation order never reorders around the selected group. Group
counts are taken after the search and the unassigned filter but **before** the
selected group narrows the list, so choosing one group cannot make the others
report zero.

Any future surface that wants friendlier grouping does the same thing: project
locally, keep the complete set reachable, leave the enum alone.

## Alternatives considered

- **Rename the core categories** — reads best, but rewrites a wire enum shared
  by `helm-cli`, the palette and the TUI to satisfy one dialog, and breaks every
  consumer that groups by it.
- **Add a second `presentation_category` field to `CommandInfo`** — puts the
  decision in core where it can be reused, but it is a wire/schema change for
  something no other consumer asked for, and the `connections.*` override is a
  view of the *ids*, not a property of the commands.
- **Ship a hand-written readable command catalogue in the frontend** — rejected
  outright: two lists that must agree, and one of them is not generated.
- **Chosen** — a pure local projection with the three invariants above under
  test.

## Consequences

### Positive
- A command added to core shows up in Help with no frontend edit, under a real
  group or a labelled fallback.
- The palette, the CLI listing and the TUI keep the categories they already
  group by.
- The stable id and raw category stay visible on demand, so Help still teaches
  what to type in a script.

### Negative
- Two vocabularies now exist for the same commands (registered vs. presented),
  and a reader of the code has to know which one a given site means.
- The override list is per-id, so a future `connections.*`-shaped case needs a
  line added here rather than being derived.

### Neutral
- `Query::Commands { query: null }` is unchanged; Help simply asks for all of
  it on every open and every retry.

## References

- Archive: `openspec/changes/archive/2026-09-08-workspace-keyboard-help-redesign/`
- Spec: `openspec/specs/desktop-discoverability/spec.md`, "Help categories are
  stable and complete"
- Code: `apps/helm-desktop/frontend/src/overlays/help.ts`
- Guards: `src/overlays/help.test.ts` (id-set parity, single appearance, fixed
  order, override precedence, counts before narrowing)
