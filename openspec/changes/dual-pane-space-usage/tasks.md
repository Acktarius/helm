## 1. Scan lifecycle

- [x] 1.1 Reproduce the two-pane loss and system disk omission with core, CLI and desktop tests.
- [x] 1.2 Isolate scan ownership and route listings, watches, clearing and waits.
- [x] 1.3 Show the picker entry on system drives and document the behavior.

## 2. Verification

- [x] 2.1 Verify the CLI product loop, core tests, desktop tests and release build.

## Product loop

- The CLI opened two different folders, selected Space usage in each pane, waited for both totals and cleared only the right tree. The left layout and byte count stayed intact.
- The Windows release showed Space usage in both pickers on a secondary disk and a system disk. The measured folders showed 75% and 50% respectively, including after the right-pane refresh shortcut. The test used an isolated profile and temporary fixtures.
- 61 focused core tests, 8 CLI integration tests and 26 desktop tests passed. Formatting, scoped Clippy, frontend build and both Windows release builds passed.
