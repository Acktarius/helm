## 1. Contracts and migration

- [ ] 1.1 Add failing regression fixtures for the incomplete seven-minute scan, startup contention and drive editor opening only the first folder. Record failures before fixes and register Rust integration modules in the shared binaries.
- [ ] 1.2 Extend the shared API, settings descriptions and machine policy with tool evidence, exclusions, grants, coverage, activity and independent drive timestamps. Verify snapshots, old report decoding and a round trip through all three clients.
- [ ] 1.3 Implement guarded upgrades and rollback. Load a fixture with two drives, five folders, a pinned path, a reservation, eight cache mappings, old hooks and a daily task. Assert no unsolicited writes, privilege expansion or older worker acting on unsupported policy.

## 2. Reliable space checks and inventory

- [ ] 2.1 Publish volume readings and committed growth before discovery. Use a fake clock and paused inventory to prove two five-minute readings arrive independently during a seven-minute scan and one unavailable drive cannot hide the other.
- [ ] 2.2 Coordinate startup, scheduled, manual and job requests. Hold a real worker lock across a second caller and prove no spurious failure, duplicate work, lost genuine error, overwritten newer sample or refused fitting job.
- [ ] 2.3 Persist bounded inventory slices with a fair queue and mid-directory continuation. Count work for a tree above 500,000 entries, a large single directory, nested sizing and a small sibling. Verify restart, forward progress, cancellation and no full healthy rewalk.
- [ ] 2.4 Invalidate changed scope, inaccessible branches, corrupt checkpoints and aliases safely. Test replacement, hard links, stale sizes, retry limits and honest partial totals.
- [ ] 2.5 Prioritize pressure on the affected volume using fresh authorization and file proofs. Verify active builds, unknown producers and replaced items survive while the measured result and any remaining deficit are reported.

## 3. Installed tools and selection

- [ ] 3.1 Implement bounded install probes for the eleven catalog tools. Verify local and project installations, duplicates, stale caches, declared-only dependencies and unreadable paths with inert fixtures that detect any unexpected execution.
- [ ] 3.2 Implement default selection, persistent exclusions, refresh and automatic observation of newly installed tools only in approved folders. Check empty selection, reinstall, changed evidence and a new tool with existing automatic cleanup enabled.
- [ ] 3.3 Bind tool grants and previews to reviewed facts. Exclude a tool mid-operation and verify stale plans and subsequent batches are blocked, mixed output is protected and existing paths stay unchanged.
- [ ] 3.4 Expose detection, choices, exceptions, monitored folder edits, activity and previews through the shared core and CLI JSON. Verify read-only dry runs, invalid paths, stale review rejection and editing one drive without changing another.

## 4. Organize new output

- [ ] 4.1 Propose one home and supported mappings with current and proposed paths. Verify idempotent reuse, custom path conflicts, unsupported tools, missing volumes and no enrollment through routing alone.
- [ ] 4.2 Apply reviewed mappings with ownership records and targeted rollback. Use the wiring sandbox to inject a failed write and user edits. Verify no hooks, global temp writes, file relocation or unrelated cache changes.
- [ ] 4.3 Extend supervised CLI and participating launch paths with tool selection and JSON path preview. Verify two Cargo worktrees and concurrent test children receive isolated destinations, preserve argv and exit status, release reservations and record session completion.
- [ ] 4.4 Detect literal path overrides in bounded approved instructions and scripts. Run fixtures for Jest temp and Cargo target paths, verify source and usable guidance, and check that no secrets, out-of-scope reads, execution or file edits occur.

## 5. Settings and interaction quality

- [ ] 5.1 Replace the Advanced wizard with the setup and review layouts in design.md. Test visible names, checked defaults, mixed All, no tools, monitor-only approval, separate permissions, Back and Cancel with keyboard input.
- [ ] 5.2 Build the compact overview and one-action inline editor. Verify selected names and overflow, exact counts, all folders per drive, exclusions, late detection and restored focus after editing.
- [ ] 5.3 Surface current readings, partial coverage, deficits, activity, cleanup preview, progress and targeted remedies. Verify live updates preserve drafts and that concurrent checks never show the failure banner.
- [ ] 5.4 Retain Settings search, protection exceptions, legacy effects, targeted retirement and restore access. Test a migrated installation without exposing the old editor or reinstalling hooks.
- [ ] 5.5 Implement equivalent TUI setup, overview, tool editing, drive controls, review and activity. Verify keyboard journeys and narrow terminal rendering in the TUI harness.
- [ ] 5.6 Inspect rendered WebView2 captures at the full Settings size and 1280 × 720, including 200% zoom, long paths, zero and twelve tools, dark, light and high contrast. Verify legible text, distinct focus and selection, accessible names, stable rows and reachable actions without clipping.

## 6. Product verification and guidance

- [ ] 6.1 Drive the CLI against isolated policy, scheduler and wiring fixtures from setup through discovery, routing, pressure, exclusion, retirement and disablement. Record real path, process, space and configuration outcomes in the change.
- [ ] 6.2 Exercise the native five-minute trigger and concurrent desktop startup on a test profile. Record independent readings, resumable work and genuine failure recovery. Record platform coverage gaps explicitly.
- [ ] 6.3 Run the desktop keyboard journey and TUI harness against shared saved state. Record setup, later tool detection, the one-action edit, an incomplete inventory, manual cleanup cancellation and migration evidence.
- [ ] 6.4 Update Helm's agent path guidance, user and agent guides, settings UX rules, examples and the decision record for retiring Advanced. Check documented commands against CLI help and sandboxed JSON previews.
- [ ] 6.5 Run affected native suites, frontend tests, API snapshots, formatting, Clippy and strict OpenSpec validation. Record pass, failure and deferred evidence separately before archive.
