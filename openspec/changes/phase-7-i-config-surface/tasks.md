## 1. Settings schema

- [x] 1.1 Extend the `settings.rs` v1 schema with `[keymap] preset`, `[tools] editor`, `[viewer] default_mode`, `[panel] show_hidden`/`sort_key`/`sort_direction`, and `[safety] confirm_permanent_delete`, each optional with a default; update the schema doc comment next to the loader
- [x] 1.2 Test that a pre-existing `[ui]`-only `version = 1` file loads unchanged with every new field at its default, that each new section round-trips, and that an out-of-set value fails naming the key
- [x] 1.3 Add the new fields to `Command::UpdateSettings` as optional members and to the `Settings` query snapshot; keep the update all-or-nothing
- [x] 1.4 Extend `helm-cli settings set` to accept every new field, refusing unknown field names, and show them in `settings show`
- [x] 1.5 Update the `helm-api` public-schema snapshot deliberately and review the diff

## 2. Keymap overlay and presets

- [x] 2.1 Add a user keymap store at `data_dir()/keymap.toml` reusing the existing `[[binding]]` loader: missing file means no overrides, malformed fails naming the offending chord or unknown command, saves are atomic
- [x] 2.2 Compose layers as `default → preset → terminal variant → user` through `Keymap::layered`, and test that a user binding beats a preset and a variant binding while untouched chords resolve through the base
- [x] 2.3 Ship the `helm-default` and `vanilla-tc` preset data files; select from `[keymap] preset`, refuse an unknown preset name, and test that the selection persists across a reload
- [x] 2.4 Represent an unbind as a persisted mask so a masked chord stays unbound across a restart rather than reverting to the shipped binding

## 3. Rebinding commands

- [x] 3.1 Add `Command::RebindKey`, `UnbindKey`, and `ResetKeymap` to `helm-api` with chord and command id crossing as `String`, plus the error kinds for an unparseable chord and an unknown command id
- [x] 3.2 Add `QueryResult::KeymapRebound { displaced }` and answer it from the rebind dispatch arm, following the `SubmitJob`/`JobQueued` precedent
- [x] 3.3 Implement the three dispatch arms against the user keymap store; test that rebinding an unused chord displaces nothing, that rebinding an occupied chord succeeds and reports the displaced command ids, and that both refusals write no override
- [x] 3.4 Implement reset for one named chord and for all overrides; test that a reset chord returns to the shipped binding and that a full reset matches the no-override-file state
- [x] 3.5 Update the `helm-api` schema snapshot for the three commands and the new result variant

## 4. New commands

- [x] 4.1 Register `file.copy_path` in the catalog, resolving the cursor entry's path (readable via `Query::CursorPath`) and refusing with a typed error when no cursor entry is available
- [x] 4.2 Register `panel.toggle_hidden` taking no arguments, rejecting a call that carries arguments — **reordered to land with task 5.1**: the `ListingTable` predicate it flips does not exist yet, and registering the id against a no-op handler would be a stub-with-success
- [x] 4.3 Bind `Ctrl+H` to `panel.toggle_hidden` in `default.toml`, update the keymap default-bindings snapshot as its own reviewed diff, and add the `Ctrl+H` row to the §7.1 table in `docs/ARCHITECTURE.md`
- [x] 4.4 Point `vanilla-tc` at `file.copy_path` for `Ctrl+P` and at the saved-connection command for `Ctrl+F`; test that both resolve to their Total Commander meanings under that preset

## 5. Hidden-entry visibility

- [x] 5.1 Add a `show_hidden` predicate to `ListingTable` composed with — not replacing — the substring filter, emitting the same listing-changed event `set_sort`/`set_filter` emit
- [x] 5.2 Test the composition both ways: filter applied while hidden entries are shown narrows the same view; turning visibility off with a filter active keeps the filter; sort order survives a toggle
- [x] 5.3 Wire `panel.toggle_hidden` to flip the active pane's predicate and preserve the cursor's entry when it stays visible
- [x] 5.4 Apply `[panel] show_hidden` as the initial value for newly created tabs

## 6. Settings consumers

- [x] 6.1 Thread the configured editor into `resolve_editor_program` at its single call site (`workspace/edit.rs`); test precedence setting → `VISUAL` → `EDITOR`, that an empty setting falls through rather than failing, and that the not-configured error names all three
- [x] 6.2 Apply `[viewer] default_mode` to `ViewerOpenOptions.mode` only when `view.open` supplies no mode; test that an explicit mode still wins and that absent configuration keeps detection
- [x] 6.3 Apply `[panel] sort_key`/`sort_direction` at `Tab::new`; test that a new tab opens at the configured sort and that a tab restored from the session store keeps its saved sort instead

## 7. Permanent-delete confirmation

- [x] 7.1 Add a `confirmed` argument to `file.delete_permanent` defaulting to unconfirmed, and a typed `ConfirmationRequired` error naming the target
- [x] 7.2 Refuse unconfirmed calls while `[safety] confirm_permanent_delete` is on, proceed when confirmed, and proceed unconfirmed when the setting is off; test all three plus that `file.trash` is unaffected
- [x] 7.3 Add `--yes` to the `helm-cli` permanent-delete path and report the typed refusal without it

## 8. Headless surface

- [x] 8.1 Add `helm-cli keymap list` generated from the keymap in effect, so the reference cannot drift from the bindings; support filtering by text
- [x] 8.2 Add `helm-cli keymap set|unset|reset|preset`, each reporting the typed refusals from group 3
- [x] 8.3 Integration-test the CLI lifecycle: rebind, resolve, reset, resolve again

## 9. Product loop and closeout

- [ ] 9.1 Write the e2e script proving the loop through the real binary: rebind a chord → resolve it → restart → resolve it again → switch preset → reset → resolve, plus a confirmed and a refused permanent delete
- [ ] 9.2 Record the spine rows and the e2e steps, and run `forge e2e run` green
- [ ] 9.3 Write the ADRs for overlay precedence and the confirmation policy, and update `docs/decisions.md`
- [ ] 9.4 Update `docs/MVP-PLAN.md` Phase 7 status and `docs/running-helm.md` with the new CLI surfaces
- [ ] 9.5 Full workspace verification: `cargo test`, `cargo fmt --check`, `cargo clippy`, and the keymap and API snapshot gates
