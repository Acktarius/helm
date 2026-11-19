## Context

See proposal.md and audit phase 4 (F1–F4, F6, L2, K2/K3, T3/S1). Core owns cursor, marks and matching; frontends hold bounded windows. Initial desktop rows remain hidden until completion under ADR-0144. Existing operation reconciliation has identity/revision guards and a 4,096-source capture limit. Session dirty marking currently captures every selected filename and starts a debounce thread per input.

## Goals / Non-Goals

Make normal keyboard work usable without moving expensive listing/selection work into JavaScript. Preserve current command IDs where compatibility matters. No new dependency, global listing cache, Undo implementation or phase 5/6 redesign.

## Decisions

- Queue a first-row cursor for new tabs. Resolve a parent or available first row during enumeration; allow named restore/navigation intent to wait without overriding newer user input. Keep newest-file favorite landings completion-bound.
- Preserve the parent row in the empty panel and place the empty hint beneath it. Enter/Down in the filter commits the latest draft and focuses the results without activating a file. Escape from results clears the filter.
- Type-to-jump defaults to plain typing, as explicitly selected by the user. Support Ctrl+Alt typing and Off through typed settings. Core keeps a bounded per-tab prefix, timeout and matching state; shared commands support text, backspace, clear and match cycling. Match visible content names case-insensitively, wrap in current view order, preserve marks/filter, and reset on navigation. Existing explicit shortcuts and editable/IME/modal ownership take priority.
- Keep preview-content search separate and label it clearly. Preserve compatibility for its old command if an ID alias is needed.
- Windows fast listings omit file IDs. Add an optional operation-scoped provider identity observation: explicit rename captures before mutation and explicit mkdir after creation. Keep at most 16 observations per job, outside undo receipts/journals. Destination listing identity is enriched on a bounded worker, outside table/workspace locks, and bound only if epoch, slot stamp and listing generation still match. Unsupported identity fails closed; ordinary enumeration/copy/bulk move does no extra identity I/O.
- Reuse terminal operation evidence for rename/create arrival and clean full-selection clearing, preserving source, epoch, revision and replacement-identity safety. Partial/skipped/cancelled outcomes do not pretend to prove an entire selection succeeded.
- Publish only selection/context revisions and the current window's range-baseline mask (at most 128 rows). Share the original Rust range baseline across continuing keys instead of cloning the full selection.
- Keep optimistic feedback bounded to rendered rows and pending input. It is display-only; every operation still uses core captures. Discard it on refusal, source/view changes and disposal, and reconcile it in command order.
- Persist at most 1,000 selected names per tab; larger selections persist no marks, never an arbitrary subset. Plan bounded coherent capture intent cheaply and resolve names/materialize the session only when writing. Bound debounce workers and serialize explicit flush against pending writes. Keep basename/epoch/slot safety when deferring reads.

## Risks / Trade-offs

- Early automatic placement can steal input: explicit user placement cancels automatic cursor intent, with race tests.
- A delayed operation or preview can refer to a replaced row: validate source/context and identity, never just a view index or name.
- Deferring persistence can observe recycled slots: capture and validate coherent identity evidence before materializing names.
- Selections above the persistence limit will not survive restart; in-session selection remains unlimited and the rule is documented.
- Full-workload native transfer tests must write only task-owned fixtures. `S:\Archive` and `S:\Test\verify` remain untouched.

## Migration Plan

Additive optional API/settings fields decode with defaults. Preserve existing settings/session formats, add checked-in examples, regenerate the schema/bindings, and update desktop, CLI and TUI consumers. Ship regression and public headless/native evidence before archive; record cursor/persistence boundary decisions in ADRs.

## Decision-record judgment for finalization

Three boundaries warrant ADRs under docs/decisions.md section 2: bounded client
feedback over authoritative core state; deferred bounded session capture; and
selective operation-arrival identity observations. These are architectural
choices rather than a catalog of fixes.

The session ADR will amend ADR-0054: missing restored cursor names fall back to
the directory's own first-row rule, and saved selections stop at 1,000 names.
The saved-directory confinement rule remains required. The arrival ADR will keep
runtime cursor evidence separate from undo authorization, receipts and journals.
The feedback ADR will require command-ordered core capture for action targets,
including the click-then-Rename race reproduced by the native driver.
