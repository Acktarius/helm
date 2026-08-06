## 1. Shell wiring the editor depends on

- [x] 1.1 Attach a `UserKeymapStore` in `ShellState::open`, reusing the shell's existing keymap-path resolution rather than adding a second mechanism; test that a rebind dispatched through the shell reaches the resolved file and that the path override is honoured
- [x] 1.2 Add a bridge-local diagnostics surface carrying all four config-load reasons (queue, settings, session, keymap) with one `#[tauri::command]`, leaving `QueueStatus` alone; test that a malformed settings file yields a reason naming the file while the shell still opens
- [x] 1.3 Confirm the bridge-purity guard is still green and that the new forwarder derives, formats and decides nothing

## 2. Persisted tab view state

- [x] 2.1 Add sort key/direction and hidden-entry visibility to `TabSession`, written on capture and applied on restore; keep the fields optional so a session file written before them still loads
- [x] 2.2 Test that a saved sort and a saved visibility both survive a restart even when the configured default differs, and that restoring does not resort a tab that is already open
- [x] 2.3 Verify ADR-0059 still holds: configured defaults apply to tabs being *created*, never retroactively — this task must not touch the creation path

## 3. Config UI overlay shell

- [x] 3.1 Add the overlay component following the `.shell-overlay` pattern — native `<dialog>` + `showModal()`, dismissal via `closeShellDialog` — with a left section list (Appearance, Keymap, Tools, General) and pure logic in a `.ts` sibling
- [x] 3.2 Add `settingsOpen` to `shouldSuppressChords` and prove a workspace chord does not execute while the overlay is open
- [x] 3.3 Route the overlay open/close through the existing command/overlay routing so it opens the same way from a chord and from the palette

## 4. Appearance section

- [x] 4.1 Theme picker over the shipped themes, applying immediately via the root theme attribute and persisting through `UpdateSettings`; assert no per-component colours are introduced
- [x] 4.2 Test the picker reflects the stored value on open (not a stale default), applies without a restart, and survives a restart — closing finding F23

## 5. Keymap editor

- [x] 5.1 Render the command list from `Query::Commands` with every live chord per command and the query field as the text filter; test that it shows a rebound chord rather than the shipped default
- [x] 5.2 Implement chord capture: transcribe the raw key event via `keys/chord.ts` **without** feeding `ChordResolver`; test that an armed field does not execute the command the pressed chord is currently bound to
- [x] 5.3 Decide and document the excluded-key list (`Escape` must close the editor) and whether multi-key sequences are captured or only single chords — every exclusion is a chord the user can then never bind from the GUI, and a truncated sequence must not be accepted silently
- [x] 5.4 Dispatch `RebindKey` and render `KeymapRebound.displaced` inline, including the multi-victim case where one binding shadows several longer sequences
- [x] 5.5 Surface all four typed refusals with their reason, leaving the binding unchanged: unparseable chord, unknown command, arguments a bare chord cannot supply, and a shadowing bound prefix
- [x] 5.6 Wire unbind, reset-one, reset-all and the preset switch; test that reset-one restores the shipped binding and reset-all matches the no-overrides state

## 6. Tools and General sections

- [x] 6.1 Editor and viewer settings forms over `UpdateSettings`, re-querying `Query::Settings` after each write so a value the store refused is never displayed as saved
- [x] 6.2 Panel and safety settings forms on the same path, including hidden-file visibility and the permanent-delete confirmation toggle
- [x] 6.3 Surface the config-load reasons from task 1.2 where a user will see them, so a malformed settings or keymap file is explained rather than silent

## 7. Permanent-delete confirmation

- [x] 7.1 Render core's typed `ConfirmationRequired` as a prompt naming the target, following the `ConflictCard`/`NamePrompt` precedent; the shell renders, core keeps the policy
- [x] 7.2 Re-issue the same delete with `confirmed: true` on acceptance; test that dismissing leaves the target on disk and that accepting deletes through the ordinary queued path
- [x] 7.3 Test that with the confirmation setting off the chord deletes directly, with no prompt

## 8. Window-driven acceptance

- [ ] 8.1 Add a `HELM_UI_AUTORUN=config-ui` mode driving the overlay against a real window and reporting a machine-readable token, following the intro/overlays/locations-menu precedent
- [ ] 8.2 Playwright coverage for the three paths that were live defects: theme selectable from the window, a rebind reported, and the permanent-delete chord prompting instead of doing nothing
- [ ] 8.3 Confirm the autorun fails, rather than exiting green, when the Config UI cannot be opened or driven

## 9. Closeout

- [ ] 9.1 Record the spine rows and e2e steps; `forge e2e run` green
- [ ] 9.2 Resolve the findings this slice closes (F23 and the four slice-7-i desktop findings) with evidence, and re-check whether `Query::CursorPath`'s missing reader should be adopted here or stay filed
- [ ] 9.3 ADR for the diagnostics-surface decision if it proves architectural; update `docs/decisions.md`/ADR index
- [ ] 9.4 Update `docs/MVP-PLAN.md` Phase 7 status and `docs/running-helm.md`; re-check the §5 checklist items this slice moves
- [ ] 9.5 Full verification: `cargo test --workspace`, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -D warnings`, frontend `npm run typecheck` and `npm test`, Playwright, and the keymap/API snapshot gates
