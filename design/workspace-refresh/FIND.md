# Desktop Find redesign

Proposed September 8, 2026 from the user's four screenshots. This completes
the desktop refresh at order **8a**, after network recovery and before TUI
order 9. [PLAN.md](PLAN.md) owns sequencing; the
[change](../../openspec/changes/workspace-find-redesign/proposal.md) and
[tasks](../../openspec/changes/workspace-find-redesign/tasks.md) own delivery.
Mode: Operate — locate files, inspect matches, then return to normal file work.

## What the screenshots and code show

The dialog puts all criteria above a small results list. Opening Advanced
almost eliminates that list. The footer offers Start, Cancel, Close, Feed to
listbox and Jump without making their different effects obvious. A fed pane
crams a search badge, query and ordinary breadcrumbs into the same strip,
shows full absolute paths as names, and has no close-results button.

`FindOverlay.tsx`/`find.ts` own presentation, a 50-row result window and live
polling. `FilePanel.tsx` explicitly leaves breadcrumbs as the exit from fed
results. Core retains the real directory session under a find overlay and
has `Tab::exit_find_view`, but no dedicated exposed close-results command.
`find.cancel` drops the shared search; it is not a pane-local close operation.
These are source/screenshot findings, not a runtime fix or a claimed passing
regression. Implementation begins with failing tests for the reported cases.

## Proposed composition

[Open the interactive design study](find-preview.html). It demonstrates the
query/results layout, Advanced, running/stopped/empty/error states, a remote
root, and the fed pane's **Close results → normal folder** transition.
Controls manipulate synthetic fixtures only. These are proposed compositions,
not screenshots of Helm or approved replacements for the desktop references.

At a 1280×800 client viewport, use a roughly 1080×650 dialog with a 300px
criteria column and a flexible results region. Match the refresh's existing
system typography, surfaces, blue actions and brass focus treatment. The
header names the task and has an accessible Close button; avoid a paragraph
of shortcuts competing with the task title. Criteria scroll independently;
opening Advanced never reduces result height.

The results region has a compact query summary/status line, aligned Name,
Location, Size and Modified columns, bounded rows and a fixed local action
footer. Names lead, relative parent paths explain where a hit lives, and
full paths remain inspectable/copyable. Highlight matches without replacing
the independent cursor treatment. Location may become secondary text inside
the Name cell at narrow widths; hide Modified before useful filename space.

At 1024×768 retain a narrower criteria column and usable results. Below about
900px of available dialog width, use explicit **Criteria / Results (count)**
tabs; after a successful search starts, show Results with an **Edit criteria**
route back. Preserve all drafts and cursor/scroll state. At enlarged text or
short height, scroll content regions while title/status/actions remain
reachable. Do not shrink the result body to a decorative strip or place
document-level horizontal scrolling around the dialog.

## Criteria and results

Preserve name/content patterns, root and Current pane refill, Match case,
Regex, Whole words, All/Files/Directories, inclusive size bounds, modified
presets and depth (0 = root entries only). Keep All as the default and send
only non-default args. Group matching options beside their fields; summarize
active advanced filters when collapsed and put errors next to the failed
field. Invalid drafts never replace valid results or start a search.

Use the readable location label and trailing folder for known remote roots,
with the actual editable/copyable path available on demand. Resolve through
the completed network contracts; never fabricate a URI by rewriting a GVFS
path. The root used by a running search is fixed even if the draft changes.
Label results from the submitted query, not the current unsent form.

Search is the primary action in Criteria. In Results, **Open containing
folder** acts on the highlighted hit (`find.jump`); **Show in pane** is the
plain-language label for `find.feed_to_listbox`. Do not advertise unsupported
multi-selection, sorting or filtering over the existing fed overlay. Disable
or explain those controls while in results mode; files still resolve by full
hit path through core.

## Four different ways to leave or stop

| Action | Effect |
| --- | --- |
| Stop search | `find.stop`; stops walking and retains partial hits for inspection. Show Stopped, never Search complete. |
| Close dialog / X / Escape | Hide the desktop dialog; preserve its draft, session and results. While running, show a compact background-search status with Reopen/Stop in workspace chrome. Alt+F7 reopens the same session. |
| Discard search | Explicit secondary action; `find.cancel` drops the workspace search and consequently its fed result views. Explain that scope before dispatch; do not label it merely Cancel. A failure leaves the dialog open with its last useful state. |
| Close results | Exit only the addressed tab's fed-results overlay; restore the underlying directory, state and normal chrome. The shared search and other fed tabs remain intact. |

Consistent desktop Escape/Close behavior is an intentional change to the
current `desktop-find` contract. Update its tests and user documentation;
retain TUI Escape-to-cancel unless separately changed. A nested validation
popover or confirmation consumes Escape first. Successful Jump/Show in pane
still close the dialog after core accepts the action; failed dispatch stays
visible and never claims navigation succeeded.

## The results-pane exit

Use a dedicated compact search strip below the normal tab bar:
**Find results · logo · 5 matches** with **Edit search** and **Close results**
at the trailing edge. Put the search location on a separate readable line
when needed; avoid repeating both raw search root and full breadcrumbs on one
line. Result rows use filename plus relative parent rather than repeating
`/home/irena/temp/` for every file.

Close results is a labelled button, keyboard-focusable and always reachable.
At a very narrow split it can reduce to an X with the accessible name/tooltip
**Close find results**, minimum target size and a visible action-menu fallback.
It does not use the tab's close button. The shared command is also in Commands
and Help with its availability reason; no new global chord is required.

Proposed command: `find.close_results`, optional `tab_id`, defaulting to the
active tab for keyboard/CLI use. Pointer controls capture the exact TabId.
Resolve that ID in core atomically; a missing tab returns a typed error, never
falls back to whatever is active. A valid tab already out of results is a
safe no-op. Closing an inactive pane's result view must not activate it or
disturb the active sibling pane.

Reuse the live directory session under the overlay: retain current path,
cursor identity, selection, filter, sort and navigation stacks. Restore the
tab's underlying viewport with normal clamping if directory content changed.
Do not navigate to the same path, reload the directory, pop history, close
the tab or cancel the shared session. Refresh chrome/window and quick view
from resulting authoritative state; no stale hit may remain an action target.

## State coverage

| View | Acceptance |
| --- | --- |
| F01 Ready | Clear name/root, all existing filters, no fake zero-results state |
| F02 Results | Readable names/locations, count/scanned summary, bounded paging, one highlighted hit |
| F03 Advanced | All options and inline validation; results retain their viewport |
| F04 Searching | Actual count/scanned/current folder, Stop and close-in-background behavior |
| F05 Stopped | Partial-result wording persists after hide/reopen; no false complete claim |
| F06 Empty | Successful no matches, explicit submitted scope and Edit criteria |
| F07 Failure | Root failure versus refresh error, labelled retained results and Retry; no empty-success substitute |
| F08 Remote | Readable location identity, full path inspection, unavailable/retry wording from shared state |
| F09 Fed pane | Separate search chrome, Close results, long paths/narrow split and truthful operation restrictions |
| F10 Restored pane | Normal directory chrome, exact tab and surviving selection/filter/sort/history, no search cancellation |

Cover Daylight/Night/Dark/System, 1280×800 and 1024×768, narrow splits, enlarged
text, keyboard-only focus, reduced motion, no results/many results, file hits
from different directories, closed/moved tabs and late responses. The preview
illustrates these states; the implementation must prove them with real data.

## Shared changes and proof

Expose the close command through the existing registry/Exec path with typed
args and catalog snapshots. Add authoritative find completion reason to the
wire observation so a stopped session stays Stopped after requery/reopen;
preserve existing `complete`/enumeration semantics for old consumers. Record
the applied query identity/criteria needed to label retained results; consume
existing fields where present and add only missing bounded metadata. Unknown
legacy observations must not be relabelled as successful full completion.

Core tests first reproduce absent close behavior and prove exact state
restoration, multi-tab isolation, no new listing session, stopped observation
and correct file targets. CLI workspace tests drive find → feed → close →
ordinary listing and confirm the same search remains queryable. Frontend tests
cover races, submitted-versus-draft criteria, close/stop/discard and resizing.
Update API/generated types, command/help snapshots and TUI consumers together.

Extend existing `find-form-jump.spec.ts`, `find-failed-root.spec.ts` and the
native fixture helpers for Show in pane/Close results, Advanced and background
search. Assert domain state as well as visible controls. Store real captures,
comparisons and actual e2e outcomes under `evidence/workspace-find-redesign/`.
New infrastructure requires a separate scoped decision under AGENTS.md; no
new harness is necessary merely to plan this work. Planning e2e:
`notApplicable`; implementation and regression tests remain pending.

Design-pass checks: both OpenSpec changes pass strict validation and the new
artifact links resolve. Browser checks exercised all ten illustrative views,
Advanced retaining a 376px result body at the captured wide size, Show in
pane → Close results, Stop → Reopen, and narrow Criteria/Results access without
page overflow at 1024, 760 and 390px. Daylight, Night, Advanced and pane views
were visually inspected. The detector's border-plus-shadow advisory is kept
because the existing desktop dialog visual language uses both; it is not a
runtime acceptance result. No product code or product test was changed here.
