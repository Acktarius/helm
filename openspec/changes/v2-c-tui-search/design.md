## Context

`helm-tui` now has explicit input modes for prompts, jobs, filtering, and the full
viewer. Core already owns recursive search through one workspace `FindSession`:
`find.start` creates/replaces it, bounded `Query::Find` reads hit windows,
`find.jump` navigates to a hit, `find.feed_to_listbox` selects compatible hits, and
`find.cancel` removes the session. Alt+F7 is already in the composed keymap.

The missing piece is terminal presentation. The TUI must not cache every hit or
create its own search worker. It must remain usable over plain SSH, preserve pane
state while search is visible or hidden, and distinguish a failed walk from a clean
zero-hit completion.

## Goals / Non-Goals

**Goals:**

- Provide one keyboard-first form/results workspace for name and optional content
  search under an editable root.
- Keep all result reads viewport-bounded and core authoritative.
- Support hide/resume separately from cancel/session destruction.
- Make jump and feed actions reach the existing core command path.
- Preserve useful last-good results across fresh typed failures.
- Work at wide, narrow, resized, and minimum terminal geometry in all four themes.
- Prove production input, command, query, render, lifecycle, and pane effects through
  the real release binary in a pseudo-terminal.

**Non-Goals:**

- Global indexing, regex, saved searches, result sorting, or cross-provider merge.
- Changes to `helm-api`, core find semantics, default keymaps, or desktop search.
- Connection management, static packaging, or the final real-SSH release gate.
- A generic form, overlay, or table framework for later TUI surfaces.

## Decisions

### Use one explicit full-screen Search mode

Add a Search input mode backed by focused presentation state: three draft fields,
focused field/results, highlighted absolute hit, bounded window offset, last-good
`FindResult`, and a typed error/stale marker. The form occupies a compact header and
the result list receives the remaining content area.

A bottom panel was rejected because paths and result counts become unusable on SSH
widths. Separate form and results modes were rejected because editing and rerunning a
query would require avoidable mode changes. A generic form framework is out of scope.

### Resolve Alt+F7 through the keymap, then distinguish start from resume

On first open, normal key handling resolves Alt+F7 to `find.start`; successful core
dispatch opens Search and seeds the form root from the active pane. While Search owns
input, Alt+F7 hides presentation without dispatching `find.cancel`. The TUI retains a
small `search_hidden` presentation marker.

When Alt+F7 next resolves to `find.start` and that marker is present, the frontend
first issues bounded `Query::Find`. If a live session exists it reopens and resumes
without redispatching `find.start`; if core reports `NoFindSession`, the marker is
cleared and the ordinary `find.start` dispatch proceeds. This keeps user keymap
resolution authoritative while preventing an accidental restart of hidden work.

### Keep form drafts local; commands make them real

Name, Content, and Root drafts are presentational until Enter starts/restarts the
search. Tab/Shift+Tab cycle the three fields and results. Backspace and printable
characters edit only the focused field. Root is initially the active pane path.

Enter in a form field dispatches `find.start` with the exact drafts, omitting empty
optional values. Success resets result offset/highlight and fetches a bounded window.
Failure keeps the form and prior pane state visible with the typed error. This is
preferred to live search-on-keystroke because recursive remote work must not restart
for every character.

### Use bounded current-generation result refreshes

Every visible read is `Query::Find { offset, len }`, with non-zero `len` taken from
the current result viewport. While visible and incomplete, the normal TUI tick/event
loop requests the current window. Refreshes are coalesced and only the newest
generation may update presentation. Hidden search does not poll; the core worker
continues independently. Minimum geometry issues neither listing nor find queries.

The TUI retains at most one last-good bounded result window. A later query failure
shows it as stale with the typed error. A `Failed` enumeration phase uses the core
listing error and never becomes “Complete · 0 hits.”

### Give result focus local navigation and explicit core actions

Up/Down, PgUp/PgDn, Home, and End move the highlighted absolute hit with saturating
bounds and fetch a new bounded page only when needed. These keys do not move a pane
cursor. Enter dispatches `find.jump` with the absolute index; `f` dispatches
`find.feed_to_listbox`. Each closes presentation only after command success, then
refreshes the panes from core. Failures retain Search ownership and selection.

Esc dispatches `find.cancel`; successful cancellation closes Search, clears hidden
state, and makes a fresh `Query::Find` return `NoFindSession`. Failed cancel keeps
Search ownership because the core session may still exist.

### Reuse semantic TUI roles and responsive structure

Wide and narrow layouts keep the same form/result hierarchy. Narrow rendering uses
short labels and horizontal clipping rather than removing fields or actions. Search
keeps the existing queue/progress strip and status row. Focus, highlighted result,
selection, slow progress, failure, stale state, and completion use existing semantic
theme roles plus text or markers so monochrome terminals retain meaning.

### Extend the committed PTY pattern

Add a dependency-free PTY driver beside this change, reusing the streaming-safe VT
screen model and isolated environment pattern from the archived viewer harness. It
drives the release binary through a distinct nested fixture corpus and asserts
fixture-specific hits and pane effects. `TUI_SEARCH_OK` is printed only after start,
completion, paging, hide/resume, jump, feed, cancel/NoFindSession, resize, and clean
exit are proven.

## Risks / Trade-offs

- **Polling can duplicate work or apply stale windows** → coalesce visible refreshes,
  record query counts/generations, and discard older results.
- **Alt+F7 already names `find.start`** → preserve keymap resolution but intercept only
  the known hidden-live-session case after a successful bounded resume query.
- **Async local listings can make tests flaky** → wait for named rows/current find
  phase and assert work, never sleep or assume fixed cursor steps.
- **Long paths can crowd narrow terminals** → clip by display width and keep full path
  in the bounded result data for jump/feed.
- **Core commands and subsequent queries can fail independently** → close only after
  command success and retain a labeled last-good window after query failure.
- **A full-screen form adds more state to `App`** → keep focus/movement/status
  projection in a focused search module; `App` remains coordinator only.

## Migration Plan

No data or API migration is required. Add pure search presentation primitives, then
form/open lifecycle, result refresh/actions, responsive rendering, and finally the
release PTY proof. Rollback is a code revert with no stored-data conversion.

## Open Questions

None. The operator approved hide/resume on Alt+F7 and Esc cancellation.
