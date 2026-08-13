## 1. Store and presentation foundations

- [x] 1.1 Write failing startup tests, then add the TUI connections-file resolver, attach the existing `ConnectionStore`, and honor the existing fake-credential fixture switch without making browse depend on either store.
- [x] 1.2 Extend the crate-wide guarded test-store helper with isolated connections, known-hosts, and fake-credential state; prove parallel tests cannot reach developer data or race ambient variables.
- [x] 1.3 Write failing projection tests, then add bounded palette filter, selection, paging, stale-result, and minimum-size layout state in `palette.rs`.
- [x] 1.4 Write failing projection tests, then add connection rows, nickname-stable selection, secret-free form, nested prompt, stale-result, and responsive layout state in `connections.rs`.

## 2. Command palette runtime path

- [x] 2.1 Write failing app tests, then route a keymap-resolved `palette.open` into a fresh bounded `Query::Commands` and exclusive Palette mode.
- [x] 2.2 Add failed-first keyboard tests for filter editing, row/page movement, resize, close, and zero-height refusal; implement the palette input lifecycle.
- [x] 2.3 Add failed-first routing tests, then run palette selections through the same TUI-aware Search, Viewer, Jobs, Quick Filter, Connections, and ordinary command paths as key chords.
- [x] 2.4 Add render-buffer tests for command metadata, current bindings, stale/error markers, key hints, and minimum-size output; implement the full-screen palette renderer.

## 3. Connection manager CRUD and pane lifecycle

- [x] 3.1 Write failing app tests, then dispatch `connections.manager_open`, query connections, enter exclusive Connections mode, and preserve marked last-good rows on refresh failure.
- [x] 3.2 Add failed-first keyboard/form tests for new, edit, field traversal, text/port/auto-reconnect editing, cancel, and secret-free save arguments; implement the form lifecycle.
- [x] 3.3 Add failed-first domain tests, then implement save/upsert, refresh, confirmed delete, selection reconciliation, and typed mutation failures through `connections.*`.
- [x] 3.4 Add failed-first domain tests, then implement disconnect and direct Open from queried location ids, including the rule that failed Open leaves current connected truth visible.

## 4. Credentials and host-key trust

- [ ] 4.1 Write failing branch tests, then route credential-present connect through password-free `connections.connect` and first-time connect through password-prompted `locations.connect` with credential storage enabled.
- [ ] 4.2 Add failed-first lifetime tests, then clear the visible password after submit and clear private pending secret state on success, mismatch, failure, abort, and manager close.
- [ ] 4.3 Add failed-first typed-error tests, then implement first-seen TOFU accept-and-retry and host-key-mismatch refusal without parsing message text or exposing an accept route for mismatch.
- [ ] 4.4 Add integration tests against isolated store, existing fake credential, known-hosts, and SFTP paths for connect-refresh-open, secret-free persistence, malformed-store diagnostics, disconnect, and delete.

## 5. Terminal surface and product proof

- [ ] 5.1 Add render-buffer and input-ownership tests for connection list/form, connected and credential badges, password/TOFU/mismatch/delete prompts, error/stale states, key hints, resize, and minimum-size output; complete the full-screen renderer.
- [ ] 5.2 Extend the dependency-free PTY harness with an embedded SFTP connection-manager fixture, isolated files, and the existing fake-credential switch; add observable release-binary checkpoints for palette, manager, trust prompts, remote pane, and lifecycle state.
- [ ] 5.3 Update the TUI user/developer guide and V2-c progress text, then run format, scoped tests, and scoped Clippy for every touched crate without changing existing API snapshots.
- [ ] 5.4 Run the planned Forge product loop through the release-shaped binary, assert remote bytes/listing and secret-free TOML plus mismatch refusal, and record a current green `forge e2e run` before verify.
