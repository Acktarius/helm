## 1. Contracts and migration

- [x] 1.1 Add failing regression fixtures for the incomplete seven-minute scan, startup contention and drive editor opening only the first folder. Record failures before fixes and register Rust integration modules in the shared binaries.
- [x] 1.2 Extend the shared API, settings descriptions and machine policy with tool evidence, exclusions, grants, coverage, activity and independent drive timestamps. Verify snapshots, old report decoding and a round trip through all three clients.
- [x] 1.3 Implement guarded upgrades and rollback. Load a fixture with two drives, five folders, a pinned path, a reservation, eight cache mappings, old hooks and a daily task. Assert no unsolicited writes, privilege expansion or older worker acting on unsupported policy.

## 2. Reliable space checks and inventory

- [x] 2.1 Publish volume readings and committed growth before discovery. Use a fake clock and paused inventory to prove two five-minute readings arrive independently during a seven-minute scan and one unavailable drive cannot hide the other.
- [x] 2.2 Coordinate startup, scheduled, manual and job requests. Hold a real worker lock across a second caller and prove no spurious failure, duplicate work, lost genuine error, overwritten newer sample or refused fitting job.
- [x] 2.3 Persist bounded inventory slices with a fair queue and mid-directory continuation. Count work for a tree above 500,000 entries, a large single directory, nested sizing and a small sibling. Verify restart, forward progress, cancellation and no full healthy rewalk.
- [x] 2.4 Invalidate changed scope, inaccessible branches, corrupt checkpoints and aliases safely. Test replacement, hard links, stale sizes, retry limits and honest partial totals.
- [x] 2.5 Prioritize pressure on the affected volume using fresh authorization and file proofs. Verify active builds, unknown producers and replaced items survive while the measured result and any remaining deficit are reported.

## 3. Installed tools and selection

- [x] 3.1 Implement bounded install probes for the eleven catalog tools. Verify local and project installations, duplicates, stale caches, declared-only dependencies and unreadable paths with inert fixtures that detect any unexpected execution.
- [x] 3.2 Implement default selection, persistent exclusions, refresh and automatic observation of newly installed tools only in approved folders. Check empty selection, reinstall, changed evidence and a new tool with existing automatic cleanup enabled.
- [x] 3.3 Bind tool grants and previews to reviewed facts. Exclude a tool mid-operation and verify stale plans and subsequent batches are blocked, mixed output is protected and existing paths stay unchanged.
- [x] 3.4 Expose detection, choices, exceptions, monitored folder edits, activity and previews through the shared core and CLI JSON. Verify read-only dry runs, invalid paths, stale review rejection and editing one drive without changing another.

## 4. Organize new output

- [x] 4.1 Propose one home and supported mappings with current and proposed paths. Verify idempotent reuse, custom path conflicts, unsupported tools, missing volumes and no enrollment through routing alone.
- [x] 4.2 Apply reviewed mappings with ownership records and targeted rollback. Use the wiring sandbox to inject a failed write and user edits. Verify no hooks, global temp writes, file relocation or unrelated cache changes.
- [x] 4.3 Extend supervised CLI and participating launch paths with tool selection and JSON path preview. Verify two Cargo worktrees and concurrent test children receive isolated destinations, preserve argv and exit status, release reservations and record session completion.
- [x] 4.4 Detect literal path overrides in bounded approved instructions and scripts. Run fixtures for Jest temp and Cargo target paths, verify source and usable guidance, and check that no secrets, out-of-scope reads, execution or file edits occur.

## 5. Settings and interaction quality

- [x] 5.1 Replace the Advanced wizard with the setup and review layouts in design.md. Test visible names, checked defaults, mixed All, no tools, monitor-only approval, separate permissions, Back and Cancel with keyboard input.
- [x] 5.2 Build the compact overview and one-action inline editor. Verify selected names and overflow, exact counts, all folders per drive, exclusions, late detection and restored focus after editing.
- [x] 5.3 Surface current readings, partial coverage, deficits, activity, cleanup preview, progress and targeted remedies. Verify live updates preserve drafts and that concurrent checks never show the failure banner.
- [x] 5.4 Retain Settings search, protection exceptions, legacy effects, targeted retirement and restore access. Test a migrated installation without exposing the old editor or reinstalling hooks.
- [x] 5.5 Implement equivalent TUI setup, overview, tool editing, drive controls, review and activity. Verify keyboard journeys and narrow terminal rendering in the TUI harness.
- [x] 5.6 Inspect rendered WebView2 captures at the full Settings size and 1280 × 720, including 200% zoom, long paths, zero and twelve tools, dark, light and high contrast. Verify legible text, distinct focus and selection, accessible names, stable rows and reachable actions without clipping.

## 6. Product verification and guidance

- [x] 6.1 Drive the CLI against isolated policy, scheduler and wiring fixtures from setup through discovery, routing, pressure, exclusion, retirement and disablement. Record real path, process, space and configuration outcomes in the change.
- [x] 6.2 Exercise the native five-minute trigger and concurrent desktop startup on a test profile. Record independent readings, resumable work and genuine failure recovery. Record platform coverage gaps explicitly.
- [x] 6.3 Run the desktop keyboard journey and TUI harness against shared saved state. Record setup, later tool detection, the one-action edit, an incomplete inventory, manual cleanup cancellation and migration evidence.
- [x] 6.4 Update Helm's agent path guidance, user and agent guides, settings UX rules, examples and the decision record for retiring Advanced. Check documented commands against CLI help and sandboxed JSON previews.
- [x] 6.5 Run affected native suites, frontend tests, API snapshots, formatting, Clippy and strict OpenSpec validation. Record pass, failure and deferred evidence separately before archive.


## Windows verification

- Drive sampling and recovery (1.1, 2.1–2.5, 6.2) — A disposable Windows Task Scheduler entry launched the GUI-subsystem worker with a private configuration. The first run recorded a successful reading while another owner held the inventory lock. A second trigger 298 seconds later advanced the inventory. No false failure was recorded. The test removed the task. This exercised the actual worker with a separately named trigger and a manual test policy, without replacing the installed production task.
- Continuation (2.3) — `node scripts/ci/developer-storage-inventory.mjs` counted 500,001 files in one directory and one in a second root, across 31 fresh CLI processes. The sibling finished during the first check. A further healthy check kept the same total. This count measures newly inspected entries. Reopening a directory can enumerate names already seen to reach its offset.
- Safety (2.4, 2.5) — Core regressions cover overlapping checks, lost folder access, corrupt state, a blocked branch across restart, preservation of earlier Cargo permissions and a protected descendant. The product loop exercised reviewed in-place removal, cancellation and a replaced folder. An inventory checkpoint only identifies paths to verify again.
- Output and consent (3, 4) — The CLI loop discovered a newly installed local Jest package, compared two worktree destinations, verified the environment inherited by a child, checked its released reservation and confirmed exclusion and targeted restoration. The separate launch test checked the private temp folder and the child's exit code 17. User environment writes ran against the wiring sandbox.
- Desktop (5.1–5.4) — The focused frontend run passed 46 tests across ten files, including the legacy daily job, separate review and restored focus.

- Migration (1.3, 5.4, 6.1) — `node scripts/ci/developer-storage-migration.mjs <previous-helm-cli>` exercised two local volumes, five folders, a protected marker, a lost reservation, existing shell setup and eight cache mappings. Opening version 1 kept the policy unchanged. A reviewed drive edit preserved the other goal and existing effects. The previous installed CLI rejected the version 2 policy on check without changing it. A failed launch ended its lease, the next scan found the session, and retiring a deleted setting respected the user's deletion. Daily-task independence and hook retirement ran in separate sandbox tests.
- WebView2 (5.1–5.6, 6.3) — Native desktop passed keyboard setup, mixed selection, Back, confirmation, overview, one-action tool editing, focus return, cleanup cancellation, legacy search and existing file actions. A separate CLI process verified the saved exclusions. Inspected dark, light and forced-color runs at 1440 × 960 and 1280 × 720 including a 640 × 360 logical viewport for 200% zoom. Checked zero, six and all eleven supported tools. The extra twelfth row was a layout fixture only. The review action stays reachable while scrolling.
- Frontend verification (6.5) — Production TypeScript and Vite build passed. The focused run passed 70 tests in 13 files. The wider run found two regressions in byte formatting and the command inventory. Both were fixed. Repeating the failed files from the frontend folder left five unrelated failures, reproduced on the unchanged base in attributesSplitDialogs, filePreview.documentCard, TransferDetails.overlay, fileRowHoverStyles and toolbarMenuDismissal. The tests were left intact.
- Limits — Verification used native Windows. No live macOS or Linux scheduler, soak run or production profile changes. A five-minute check cannot guarantee headroom for uncoordinated writers. Routing affects supported future launches or approved user settings. Existing files are left in place.
- Terminal (5.5, 6.3) — The ratatui harness opened a saved two-tool project after installation, displayed the mixed All state and preserved the policy on Escape. A separate 52 × 16 render kept the twelfth tool in view. Both cases failed before their respective fixes and passed afterwards.
- Native (6.5) — All 93 API library tests including snapshots, 101 managed core tests, 63 managed CLI integration tests and 21 managed TUI tests passed. The TUI count is from repeating its full filter after the mixed indicator fix. Workspace Clippy with warnings denied, formatting, strict OpenSpec validation and the three Forge CLI product steps passed. The native test scope covered the affected suites only.
- Final review — Claude Opus 5.5 approved the implementation with no critical or important findings. Two follow-up regressions reproduced and fixed stale health on the first successful drive check and incomplete identification of package caches. Both package caches stay review-only. The updated suites passed 102 managed core and 64 managed CLI tests. Formatting, the three CLI product steps and migration against the previous release passed again. Detection warnings remain in the activity notes and the tool list offers a manual refresh.
