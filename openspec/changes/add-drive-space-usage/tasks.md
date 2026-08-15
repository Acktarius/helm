## 1. Native platform capacity

- [x] 1.1 Add failed-first tests and optional capacity fields plus a distinct typed space-query error to the drive model.
- [x] 1.2 Implement cached Unix `statvfs` capacity decoration with overflow-safe byte calculation and failure isolation.
- [x] 1.3 Implement Windows `GetDiskFreeSpaceExW` capacity decoration through the existing FFI boundary.
- [x] 1.4 Add the `helm-platform` dependency/docs entries and pass its focused tests, format, and Clippy checks.

## 2. Shared Locations API contract

- [ ] 2.1 Carry optional capacity through core Locations and `LocationInfo`, add mapping tests, update API snapshots and generated desktop TypeScript, and pass focused core/API checks.

## 3. Headless CLI path

- [ ] 3.1 Extend deterministic drive fixtures with optional capacity and add failed-first CLI output tests for known, unknown, and filtered rows.
- [ ] 3.2 Implement stable human-readable `helm-cli drives` capacity output while preserving per-drive warning and filter behavior.
- [ ] 3.3 Update operator documentation for the new output and pass focused CLI tests, format, and Clippy checks.

## 4. Desktop locations overlay

- [ ] 4.1 Add pure failed-first tests and helpers for byte formatting, used-space ratios, unknown capacity, and location-row composition.
- [ ] 4.2 Render kind-specific glyphs, capacity text, and a slim used-space bar in the existing locations row with accessible labels.
- [ ] 4.3 Add visible-row wiring coverage, extend the real-webview locations Playwright check, and pass focused frontend tests and type checks.

## 5. TUI locations picker

- [ ] 5.1 Add failed-first projection tests for bounded queried rows, byte formatting, target-pane state, and unknown capacity.
- [ ] 5.2 Route `panel.drive_menu` into a `Query::Locations` picker with arrow, Enter, and Escape input handling.
- [ ] 5.3 Render the bounded picker and open the selected id through `locations.open` for the stored target pane.
- [ ] 5.4 Pass focused TUI tests, format, and Clippy checks.

## 6. Product proof and cross-cutting verification

- [ ] 6.1 Run the deterministic CLI and PTY TUI product loops and prove both raw fixture values and user-visible capacity output through production entry points.
- [ ] 6.2 Run the affected workspace tests, full workspace tests, formatting, Clippy, OpenSpec validation, and deliberate diff/snapshot review.
