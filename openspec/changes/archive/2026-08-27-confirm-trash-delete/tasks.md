# Tasks — confirm-trash-delete

## 1. Core policy (settings + command)

- [x] 1.1 Add `[safety] confirm_trash` (default `true`) through the settings
      store: `SafetySettings` struct, TOML doc headers, parse/save doc types,
      defaults, round-trip + absent-field tests (settings-store delta
      scenarios), and the `settings.set` mutation surface in
      `workspace/commands.rs`.
- [x] 1.2 Replace `file.trash`'s `NoArgs` with `TrashArgs { confirmed: bool }`
      (deny unknown fields, default unconfirmed) in `helm-core` command args +
      `command/catalog.rs` registration; chords/dispatch with no args must
      still parse as unconfirmed.
- [x] 1.3 Extend the core refusal to carry the permanent subset:
      `CoreError::ConfirmationRequired { target, permanent_subset: Option<String> }`
      (or equivalent), with `error.rs` wording the ApiError `reason` — trash
      wording when none, "cannot go to the OS trash and would be permanently
      deleted: …" naming targets when present. Existing
      `file.delete_permanent` refusals keep their current reason.
- [x] 1.4 Implement the `file.trash` handler policy per the os-trash delta:
      resolve targets, probe each provider's `to_os_path` (pattern from
      `open_system.rs`), refuse unconfirmed when the setting is on OR the
      permanent subset is non-empty (subset refusal ignores the setting);
      confirmed or (setting off + empty subset) submits the same
      `JobRequest::Trash`. Unit tests for all five os-trash delta scenarios,
      including the setting-off + fallback case.

## 2. API surface

- [x] 2.1 Add `confirm_trash` to `helm-api` `SettingsSnapshot` and the
      `settings.set` args; update the delete-confirmation doc comments that
      claim trash never confirms; regenerate the frontend TS API
      (`generated/api`), and trace every consumer of `SettingsSnapshot` /
      settings.set across desktop, TUI, CLI so nothing compiles against the
      old shape silently.

## 3. Desktop shell

- [x] 3.1 Teach the confirm gate trash: `confirmableDeleteCommand` accepts
      `file.trash`; `ConfirmDeleteRequest` carries the refusal `reason`;
      prompt wording keyed by command id ("Delete to Trash" vs "Delete
      Permanently"), reason rendered whole; accept re-issues the refused
      command id with `{confirmed: true}`. Unit tests in the confirmDelete
      suite for both ids and the reason display.
- [x] 3.2 Verify every `file.trash` dispatch surface routes refusals through
      the gate — keyboard chord, fn bar button, context menu (see
      `command-call-sites.md`) — and add/extend tests where a surface
      bypasses it.
- [x] 3.3 Config UI: add the confirm-trash toggle beside
      confirm-permanent-delete in the safety controls
      (`setting-controls.ts` + section component), keyboard-operable,
      write-through-then-re-read, refused-write handling; tests per the
      desktop-config-ui delta scenario.

## 4. TUI

- [x] 4.1 Extend the TUI confirm flow to `file.trash`: `app.rs` parks the
      refusal (condition currently keyed to `file.delete_permanent` only),
      `Mode::ConfirmDelete` carries/show the reason, `y` re-issues
      `file.trash` confirmed, `n`/`Esc` cancels. Tests for both helm-tui
      delta scenarios.

## 5. Product loop + docs

- [x] 5.1 Desktop e2e (Playwright real-webview harness): F8 over a fixture →
      prompt appears with trash wording → accept → file gone; second run
      dismiss → file stays. Record spine rows + `e2e.json`, green
      `forge e2e run`.
- [x] 5.2 Update user docs (`docs/`/user-docs surface) and the os-trash
      related doc comments: F8 asks by default, `[safety] confirm_trash`
      turns it off, fallback always asks; CLI unaffected.
