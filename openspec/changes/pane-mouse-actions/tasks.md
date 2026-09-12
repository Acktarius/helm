Implementation pending. Dependencies and decisions are in [design.md](design.md). Use existing native input infrastructure; if a required path needs new infrastructure, follow the repository’s product-loop approval rule before building it.

## 1. Background and destination contracts

- [x] 1.1 Confirm selection-contract integration and rebase file-panel/file-interchange deltas against landed parent, activation and drag work.
- [x] 1.2 Add failing tests for background activation/clearing, folder-scoped menu commands and stale folder contexts; implement through the existing gateway.
- [x] 1.3 Add failing core destination tests for child/background/file rows, synthetic parent refusal, replaced targets and same-pane internal refusal.
- [x] 1.4 Implement captured child-directory destination resolution for internal and supported native external drops, retaining engine validation, selection-first sourcing and modifier precedence.

## 2. Feedback and viewport

- [x] 2.1 Highlight/name the actual target and Copy/Move effect without changing row geometry; test cleanup on drop, cancellation, refusal, leave and failure.
- [x] 2.2 Add regression coverage for a visible last row hidden by resize, manual offscreen cursor position and page capacity changes in empty/small/large directories.
- [x] 2.3 Implement resize-only minimum visibility correction and refreshed page capacity while preserving inactive-pane wheel behavior and bounded window requests.
- [x] 2.4 Integrate menu/drop/scroll behavior with pending inline drafts when that change is present; ensure no implicit rename commit.

## 3. Product verification and delivery

- [x] 3.1 Prove captured nested destinations through helm-cli/queued operations, asserting resulting paths and bytes rather than success text.
- [x] 3.2 Use native background left/right clicks and every offered menu action in empty/six/10,000-file fixtures (in the 10,000-file fixture a full page of rows covers the scroller, so no background point is reachable — recorded as `no-reachable-background-10k`; menu targeting is still checked there); check Properties acts on the folder and Copy marks remain separate.
- [x] 3.3 Use native internal Copy/Shift-Move and external OS drops onto child directories, ordinary files and background; verify destination disk paths and modifier feedback. External drops need a foreign X client as the drag source: build the operator-approved (2026-09-11) e2e-only GTK drag-source helper on the `gtk` crate helm-desktop already uses (offers `text/uri-list`, driven by the existing XTest pointer helper), rather than substituting synthetic events.
- [x] 3.4 Repeat wheel, arrows, Home/End, PageUp/PageDown and resize at 1280×800 and 1024×640; record current-row visibility and active pane, including small text-scaled layouts.
- [x] 3.5 Run narrow affected tests and formatting/clippy; update drag/navigation docs and shared snapshots/consumers where required, then record actual e2e outcomes and screenshots.
- [ ] 3.6 Validate strictly and reconcile all shared requirement blocks before archive; archive only after implementation passes and perform the ADR judgment.
