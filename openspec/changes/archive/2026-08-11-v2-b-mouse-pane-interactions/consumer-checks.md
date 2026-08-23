# Downstream consumer checks — v2-b mouse/pane interactions

Date: 2026-08-11  
Change: `v2-b-mouse-pane-interactions`

This audit covers the discoverability-layer consumers after the mouse selection,
opaque-tab activation, and typed pane-split contracts landed. The desktop owns only
projection and interaction intent: paths, tabs, cursor, selection, sort, and filter
remain core state. The shell may hold transient splitter geometry, then writes the
completed value through the common typed settings command.

## Consumer matrix

| Consumer | Contract and exact paths checked | Exact command actually run | Result |
| --- | --- | --- | --- |
| Desktop | Rust `ShellState` and bridge: [`apps/helm-desktop/src/state.rs`](../../../apps/helm-desktop/src/state.rs), [`apps/helm-desktop/src/bridge.rs`](../../../apps/helm-desktop/src/bridge.rs); generated transport: [`apps/helm-desktop/frontend/src/generated/api.ts`](../../../apps/helm-desktop/frontend/src/generated/api.ts); projection/intent and split completion: [`apps/helm-desktop/frontend/src/main.tsx`](../../../apps/helm-desktop/frontend/src/main.tsx), [`apps/helm-desktop/frontend/src/panel/paneSplitPersistence.ts`](../../../apps/helm-desktop/frontend/src/panel/paneSplitPersistence.ts); Rust fresh-query wiring: [`apps/helm-desktop/tests/workspace_wiring.rs`](../../../apps/helm-desktop/tests/workspace_wiring.rs); real-WebKit test path and stable semantics: [`apps/helm-desktop/frontend/e2e/mouse-pane-interactions.spec.ts`](../../../apps/helm-desktop/frontend/e2e/mouse-pane-interactions.spec.ts) | `cargo test -p helm-desktop --test workspace_wiring`<br>`cd apps/helm-desktop/frontend && npm run typecheck && npm run test:e2e:list -- e2e/mouse-pane-interactions.spec.ts` | PASS: 10 Rust wiring tests; typecheck regenerated the TS API and passed; Playwright listed 3 `tauri` real-webview tests. The list command verifies registration and selection of the WebKit/Tauri path, **not execution** of those three tests. |
| CLI | Settings transport/output in [`apps/helm-cli/src/lib.rs`](../../../apps/helm-cli/src/lib.rs); selection and tab behavior through fresh queries in [`apps/helm-cli/tests/workspace_selection.rs`](../../../apps/helm-cli/tests/workspace_selection.rs) and [`apps/helm-cli/tests/workspace_navigation.rs`](../../../apps/helm-cli/tests/workspace_navigation.rs) | `cargo test -p helm-cli settings_set_pane_split_percent_then_show_round_trip`<br>`cargo test -p helm-cli --test workspace_selection`<br>`cargo test -p helm-cli --test workspace_navigation`<br>`D=$(mktemp -d); cargo run -q -p helm-cli -- settings --store "$D/settings.toml" set ui.pane_split_percent 63 && cargo run -q -p helm-cli -- settings --store "$D/settings.toml"; status=$?; rm -rf "$D"; exit $status` | PASS: 1 pane-split settings round-trip test, 8 selection tests, and 7 navigation/tab tests. The isolated manual check printed `set: ui.pane_split_percent=63`, then `settings: ui.theme=system ui.first_run_seen=false ui.pane_split_percent=63 ...`; no user config was touched. |
| TUI | [`apps/helm-tui/src/state.rs`](../../../apps/helm-tui/src/state.rs) and [`apps/helm-tui/tests/settings_keymap_reuse.rs`](../../../apps/helm-tui/tests/settings_keymap_reuse.rs) | `cargo test -p helm-tui --test settings_keymap_reuse`<br>`cargo check -p helm-tui` | PASS: 1 keymap/settings reuse test and a clean compile. TUI is a checked-compatible consumer of the shared core/settings/keymap contract, but is intentionally **not a consumer** of desktop pointer chrome or the graphical splitter; no TUI frontend change is required. |
| API snapshot | Typed shapes and snapshot: [`crates/helm-api/src/lib.rs`](../../../crates/helm-api/src/lib.rs), [`crates/helm-api/src/snapshots/helm_api__tests__public_api_schema_snapshot.snap`](../../../crates/helm-api/src/snapshots/helm_api__tests__public_api_schema_snapshot.snap). The `helm-api` snapshot pins `SettingsSnapshot.ui.pane_split_percent`, optional `Command::UpdateSettings.pane_split_percent`, and only the generic `Command::Execute { id, args }` transport used for registry commands. It does **not** contain or pin the ids or argument schemas for `select.toggle_at`, `select.range_to`, or `tab.activate`. Those are core catalog/registry snapshot contracts in [`crates/helm-core/src/command/catalog.rs`](../../../crates/helm-core/src/command/catalog.rs), [`crates/helm-core/src/command/args.rs`](../../../crates/helm-core/src/command/args.rs), the [`registry_snapshot` test](../../../crates/helm-core/src/keymap/default.rs), and its [`helm-core` registry snapshot](../../../crates/helm-core/src/keymap/snapshots/helm_core__keymap__default__tests__registry_snapshot.snap); those core snapshot tests were not run by `cargo test -p helm-api` or claimed as part of this command. | `cargo test -p helm-api` | PASS: 51 unit/snapshot tests and doc-tests passed, including typed pane-split round-trip and the `helm-api` public-schema snapshot. Desktop/CLI rows separately exercised the generic Execute ids through fresh queries; the linked core catalog/registry snapshot was source-audited, not added to this command. |
| OpenSpec | All nine delta capabilities: [`desktop-discoverability`](specs/desktop-discoverability/spec.md), [`desktop-playwright`](specs/desktop-playwright/spec.md), [`desktop-shell`](specs/desktop-shell/spec.md), [`file-panel`](specs/file-panel/spec.md), [`frontend-api`](specs/frontend-api/spec.md), [`selection-model`](specs/selection-model/spec.md), [`settings-store`](specs/settings-store/spec.md), [`shell-acceptance`](specs/shell-acceptance/spec.md), and [`workspace-session`](specs/workspace-session/spec.md) | `openspec validate v2-b-mouse-pane-interactions --strict` | PASS: `Change 'v2-b-mouse-pane-interactions' is valid`. |
| Docs/config | [`docs/user-guide.md`](../../../docs/user-guide.md), [`docs/running-helm.md`](../../../docs/running-helm.md), and the structured-config contract [`crates/helm-core/settings.toml.example`](../../../crates/helm-core/settings.toml.example) | `git diff --check` plus manual link and `ui.pane_split_percent` spelling scan | PASS: no whitespace errors; links resolve to checked source/test/spec files; docs describe desktop-only pointer/splitter scope, inclusive 25–75 bounds, completion persistence, restart restore, and visible write failure. |

## Verification

The automated Desktop, CLI test, TUI, API snapshot, OpenSpec, frontend typecheck/test-list,
and diff-check rows above were executed together, in order, with this fail-fast command:

```bash
cargo test -p helm-desktop --test workspace_wiring && cargo test -p helm-cli settings_set_pane_split_percent_then_show_round_trip && cargo test -p helm-cli --test workspace_selection && cargo test -p helm-cli --test workspace_navigation && cargo test -p helm-tui --test settings_keymap_reuse && cargo check -p helm-tui && cargo test -p helm-api && openspec validate v2-b-mouse-pane-interactions --strict && (cd apps/helm-desktop/frontend && npm run typecheck && npm run test:e2e:list -- e2e/mouse-pane-interactions.spec.ts) && git diff --check
```

Automated combined exit code: `0`. The earlier intermittent
`each_tab_is_readable_by_its_own_id` failure was a test-harness race: `tab.new` starts
asynchronous enumeration, so its immediate Workspace snapshot could report total `0` before a
subsequent ListWindow reported the landed fixture entries. The wiring test now bounded-polls
actual work for every active-pane tab (`complete` and snapshot/window total agreement), with no
fixed-delay assertion or production change. The identical isolated command reproduced the
unsettled harness on run 19 of 100 before the fix and passed 100 of 100 runs after the fix.

The manual CLI settings round trip was a separate isolated check against a temporary store,
not part of the combined command:

```bash
D=$(mktemp -d)
trap 'rm -rf "$D"' EXIT
SET_OUTPUT=$(cargo run -q -p helm-cli -- settings --store "$D/settings.toml" set ui.pane_split_percent 63)
SHOW_OUTPUT=$(cargo run -q -p helm-cli -- settings --store "$D/settings.toml")
printf '%s\n%s\n' "$SET_OUTPUT" "$SHOW_OUTPUT"
test "$SET_OUTPUT" = 'set: ui.pane_split_percent=63'
printf '%s\n' "$SHOW_OUTPUT" | grep -F 'settings: ui.theme=system ui.first_run_seen=false ui.pane_split_percent=63 keymap.preset=helm-default'
```

Isolated CLI exit code: `0`; the printed set line and settings-summary line matched, and the
temporary store was removed. This task is documentation/configuration and consumer auditing
only; it changes no runtime behavior, so a RED→GREEN TDD cycle is not applicable.
