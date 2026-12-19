## 1. Core and settings

- [x] 1.1 Add shared mode commands, window state, safe scanning and keyboard steps.
- [x] 1.2 Persist the opt-in setting, expose CLI control and keep the TUI in Details.

## 2. Desktop and verification

- [x] 2.1 Render all three layouts, settings and the per-pane picker.
- [x] 2.2 Verify CLI, snapshots, desktop behavior and update guides.

## Verification

- The CLI product loop retained the cursor, moved by the grid width and returned usage measurements from the local scan. Settings dry runs left the file unchanged.
- Windows release e2e passed with isolated settings. The picker switched layouts, Downloads and Pictures followed the enabled setting, and disabling it persisted across navigation. All three views kept the extension flush with the filename.
- API snapshots, core and TUI tests, focused desktop tests, text fit, formatting and Clippy passed. The wider panel suite still has the pre-existing row hover selector mismatch in fileRowHoverStyles.test.ts.
