## 1. Settings and rendering

- [x] 1.1 Add defaults, validation, API schema and CLI tests.
- [x] 1.2 Implement file and toolbar artwork with independent native overrides.
- [x] 1.3 Add live preview, import, reset, settings search and documentation.

## 2. Verify

- [x] 2.1 Check settings round trips, rendering, desktop integration and release build.

## Product loop

- The Windows release displayed Outline in both panes and the toolbar on an existing profile without icon settings. The live preview stayed local until Apply. Mixed Prism/Solid choices, System, tint, native application toggle, reopening, the checked-in JSON pack and resetting to Outline worked. Inspected the preview in Night Helm and Daylight.
- After desktop shutdown the release CLI read back the defaults and all 15 pack paths. CLI tests covered dry runs and invalid values. The test profile and fixtures were removed.
- 188 focused frontend tests, 93 API tests, 10 CLI settings tests, the new core test, frontend build, release build, formatting and scoped Clippy passed.
- The wider core settings run had 61 passes and one pre-existing example mismatch. The checked-in example lists an empty pinned_commands array that the serializer skips. Compared the two tables and confirmed this was the only difference.
