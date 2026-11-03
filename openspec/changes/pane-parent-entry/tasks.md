## 1. Settle the two open questions and pin the exclusions

- [x] 1.1 Answer design.md's open questions before any code: whether `helm-cli-ls` and `helm-tui` render the parent entry or filter it, and whether the Ext/Size/Modified cells are empty rather than `—`. Record both answers in design.md; the first decides whose snapshot tests move.
- [x] 1.2 Enumerate every path that reads listing rows and decide, per path, whether the parent entry participates: cursor movement and reveal, page up/down, select-all, range selection, drag source, each file operation's target resolution, the footer's item and size totals, quick-filter counts, and find results. Record the list; it is the test list for task 1.3.
- [x] 1.3 Add failing tests for the whole exclusion list, for view-index-0 pinning under every sort key and direction, for root directories having no entry, for the filter never removing it, for totals counting content only, and for `Rescan` leaving it alone. Each must fail for a real domain reason, not a missing symbol.

## 2. Core: the view emits it

- [x] 2.1 Answer "does this directory have a parent" through the provider abstraction so archive, network and virtual roots each answer for themselves; add the provider-level tests before the view uses it.
- [x] 2.2 Emit the parent entry from the active view at index 0, ahead of the sort and outside the filter, holding no `EntryId` and surviving watch patching and `Rescan`.
- [x] 2.3 Keep `WindowResult::total` counting content only, and convert between view index and content index at one boundary rather than adjusting each caller. Test the conversion directly.
- [x] 2.4 Keep the entry selection-neutral in the table and out of the session layer's selection decoration; make select-all, range selection and operation-target resolution unable to address it.
- [x] 2.5 Keep it out of find results, which embed the same window shape.

## 3. Wire and pane

- [x] 3.1 Add the `Row` flag, regenerate the frontend API, and record the schema snapshot bump through the existing guard.
- [x] 3.2 Render the entry in `FilePanel` with the up-arrow glyph, `..`, empty Ext/Size/Modified and no checkbox, identified by the flag and never by name.
- [ ] 3.3 Activate it through the existing gateway to the same operation `nav.parent` performs — no second way to navigate up — and let the cursor rest on it so keyboard navigation reaches it.
- [x] 3.4 Make the footer's item count and selected-size totals exclude it, and confirm the virtualized window's offset arithmetic is right at the top of a long listing.
- [x] 3.5 Render the entry in the `helm-tui` pane with an up-arrow marker, `..`, empty Ext/Size/Modified cells and no mark, identified by the flag; activate it through the same `nav.parent` operation; let the cursor rest on it; keep it out of the TUI's marks and footer totals.
- [ ] 3.6 Keep `helm-cli ls` and its `sort`/`filter` output content-only by filtering on the flag, and let workspace-script window queries report the entry with its flag; update the affected CLI tests and snapshots.

## 4. Acceptance

- [ ] 4.1 Run the affected native suites and the frontend suite; run the desktop e2e paths that touch listing windows, selection and find on the current instrumented binary.
- [ ] 4.2 Exercise the real product: navigate up by cursor and Enter, by double-click, and by `nav.parent`, in a local directory, an archive, and a network location; confirm the entry is absent at each provider's root.
- [ ] 4.3 Attempt every excluded operation against the parent entry in the real product — select-all, range selection, drag, and each file operation with the cursor on it — and confirm none of them addresses the parent directory.
- [ ] 4.4 Compare the pane region against `design/workspace-refresh/daylight-workspace.png` and `night-workspace.png`, which draw this row in both panes, and record the result in the change's evidence.
- [ ] 4.5 Review, fix findings, and archive with ADR judgment only after every gate passes.
