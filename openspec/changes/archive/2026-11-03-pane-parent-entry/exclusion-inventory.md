# Parent-entry exclusion inventory

Task 1.2. Every path below **reads** listing rows or view indexes. Group 2 emits the parent entry; nothing emits it today. Disposition is what the entry does once it exists.

- **participates** — the entry is a real view row (cursor can rest on it, filter keeps it, activation navigates).
- **excluded** — the path must not mark it, count it, or target it.
- **converted** — the path does index arithmetic. Wire indexes (`offset`, `cursor_index`, range ends, reveal targets) are view indexes. `WindowResult.total` is content only, so view length is `total + has_parent_entry as u64` (Decision 5, Resolved Question 10).

`..` is the rendered name, not the identity. These call sites still match the literal name and must switch to `Row.is_parent` in groups 2 and 3 (Decision 3):

| Call site | What it decides today |
| --- | --- |
| `crates/helm-core/src/selection/mod.rs:41` `is_synthetic_parent` | `is_parent` flag, else `name == ".."` |
| `crates/helm-core/src/session.rs:1191` `selection_entry_inputs` | summary input `is_parent` |
| `crates/helm-core/src/session.rs:1278` `export_rows` | drop the row from a file export |
| `crates/helm-core/src/session.rs:1793` `resolve_keyboard_range_view` | `markable` bit for keyboard ranges |
| `crates/helm-core/src/workspace/activate.rs:93` `activate` | Enter on that row calls `nav.parent` |
| `crates/helm-core/src/workspace/interchange.rs:996` `resolve_drop_destination` | refuse the row as a drop target |
| `crates/helm-core/src/workspace/selection.rs:249` `prepare_context_target` | do not mark it |
| `apps/helm-desktop/frontend/src/panel/dropDestination.ts:77` `isSyntheticParent` | `row.name === ".."` |

The typed empty-target outcome these operation paths already return is `CoreError::NothingChosen` (`ApiErrorKind::NothingChosen`), from `Workspace::chosen_paths` (`crates/helm-core/src/workspace/commands.rs:1231`).

| Path | Reads rows / indexes | Disposition | Why | Test |
| --- | --- | --- | --- | --- |
| View window `ListingTable::query_window` | `crates/helm-core/src/listing.rs:668` | participates | Decision 1–2, 5. View index 0, no `EntryId`, `total` is content only. | `non_root_window_pins_parent_and_counts_content_only` |
| Session window `ListingSession::query_window` | `crates/helm-core/src/session.rs:930` | participates | Same window, plus `entry_token` minted per id at `session.rs:984`. Parent has no token. | `watch_and_rescan_keep_parent_without_an_entry_id` |
| Tab decoration `Tab::query_window_with_ids` | `crates/helm-core/src/workspace/tab.rs:1089` | participates | Selection and `cursor_index` (`tab.rs:1043`) are painted here. Parent stays selection-neutral. | `non_root_window_pins_parent_and_counts_content_only` |
| List-window poll `Workspace::query_list_window` | `crates/helm-core/src/workspace/find.rs:169` | participates | Applies `FirstRow` / `Name` landings (`find.rs:188` → `tab.rs:758`) then serves find or directory rows. | `entering_a_directory_lands_on_the_parent_entry` |
| `cursor.up` / `cursor.down` / page | `crates/helm-core/src/workspace/cursor.rs:152` `move_cursor_relative` | converted | Participates (cursor may rest on it). Movement uses `query_window` `total` and `view_index` (`cursor.rs:49`). View length must include the entry. | `cursor_up_from_first_content_lands_on_parent`, `cursor_commands_address_view_indexes` |
| `cursor.first` (`cursor.home`) | `cursor.rs:207` | participates | Resolved Question 11. Lands on view index 0. | `cursor_commands_address_view_indexes` |
| `cursor.last` (`cursor.end`) | `cursor.rs:226` | converted | Last view index is `total` when the entry is present, `total - 1` at a root. | `cursor_commands_address_view_indexes` |
| `cursor.to` | `cursor.rs:265` via `resolve_id_at_with_generation` `session.rs:1829` | converted | View index → content id. Index 0 is the entry and has no id. | `cursor_commands_address_view_indexes` |
| Cursor restore after watch / rescan | `tab.rs:1010` `write_cursor` (basename) and `session.rs` watch apply | participates | Entry stays at index 0 with no id; content cursor rebinds by name. Decision 1. | `watch_and_rescan_keep_parent_without_an_entry_id` |
| Cursor restore after rename / reveal | `reconcile.rs:1031` `begin_cursor_continuity`, `reconcile.rs:1139` `apply_cursor_continuity` | converted | Reveal target is a view index onto the renamed content row. Entry stays at 0. | `rename_reveal_keeps_parent_at_index_zero` |
| Pending `FirstRow` | `navigation.rs:544` `queue_first_row_landing`, resolved `tab.rs:783` `resolve_id_at(0)` | participates | Resolved Question 11. View index 0, so the entry in a non-root dir. | `entering_a_directory_lands_on_the_parent_entry` |
| Pending `Name` after `nav.parent` | `navigation.rs:577`, resolved `tab.rs:814` `resolve_basenames` | participates | Unchanged: land on the exited directory by name. | `nav_parent_lands_on_the_exited_directory_by_name` |
| Activation Enter / double-click | `activate.rs:82` `activate`, desktop `FilePanel.tsx:1501` `onRowActivate` | converted | Spec: activation is `nav.parent`, not a file open. Desktop forwards the view index; core decides. | `activating_the_parent_entry_matches_nav_parent` |
| `nav.enter` on a content directory | `navigation.rs:501` `enter` | participates | The directory just entered gets `FirstRow`. | `entering_a_directory_lands_on_the_parent_entry` |
| `nav.parent` | `navigation.rs:560` `parent` | participates | Entry exists exactly when this navigates (Resolved Question 12), including an archive root (`navigation.rs:1793`). | `namespace_root_has_no_parent_entry`, `archive_root_parent_matches_nav_parent` |
| `select.toggle` | `selection.rs:124` | excluded | No-op on the entry (no `EntryId` to toggle). | `toggling_the_parent_entry_selects_nothing` |
| `select.toggle_at` | `selection.rs:143` via `resolve_id_at_with_total` `session.rs:1814` | excluded | View index 0 toggles nothing. | `toggling_the_parent_entry_selects_nothing` |
| `select.all` | `selection.rs:580` via `resolve_view_ids` `session.rs:1695` | excluded | Spec "Select-all leaves it out". | `select_all_and_invert_skip_the_parent_entry` |
| `select.invert` | `selection.rs:563` | excluded | Same view-id set as select-all. | `select_all_and_invert_skip_the_parent_entry` |
| `select.range_to` | `selection.rs:173` via `resolve_range_context` `session.rs:1747` | excluded | Spec "A range selection spanning it skips it". | `range_from_the_parent_selects_content_only` |
| Shift range up/down/page/home/end | `selection.rs:393`–`418` `apply_keyboard_range` `selection.rs:422`, markable mask `session.rs:1788` | excluded | Keyboard range uses the same markable mask. | `range_from_the_parent_selects_content_only` |
| `select.pattern` / `select.pattern_deselect` | `selection.rs:518` / `541` via `resolve_matching_view_ids` `session.rs:1710` | excluded | A pattern that matches `..` still must not mark it. | `select_by_pattern_skips_the_parent_entry` |
| Context menu `select.context_prepare` | `selection.rs:219` | excluded | Name guard at `selection.rs:249` becomes the flag. | `select_by_pattern_skips_the_parent_entry` (flag path; name guard listed above) |
| Selection summary | `tab.rs:1223` via `selection_entry_inputs` `session.rs:1173`; fold `selection/summary.rs:23` | excluded | Decision 5. Footer counts use this, not the row array. | `selection_summary_counts_content_only` |
| `chosen_paths` / `cursor_path` | `commands.rs:1224` / `1362` | excluded | Empty chosen set is `NothingChosen`. Must not join the parent directory. | `delete_on_the_parent_refuses`, and the other `*_on_the_parent_refuses` tests |
| `file.copy` / `file.move` | `commands.rs:213` / `224` | excluded | Decision 6. | `copy_and_move_on_the_parent_refuse` |
| `file.rename` (inline and Shift+F6) | `commands.rs:1486` `rename_captured` | excluded | Cursor fallback `commands.rs:1569`. | `rename_pack_and_multi_rename_on_the_parent_refuse` |
| `file.multi_rename.preview` / `.apply` | `multi_rename.rs:50` / `73` | excluded | Both call `chosen_paths`. | `rename_pack_and_multi_rename_on_the_parent_refuse` |
| `file.delete_permanent` / `file.trash` | `commands.rs:276` / `309` | excluded | Decision 6. Side effect: parent directory remains, no job. | `delete_on_the_parent_refuses`, `trash_on_the_parent_refuses` |
| `file.pack` | `commands.rs:350` | excluded | Decision 6. | `rename_pack_and_multi_rename_on_the_parent_refuse` |
| `file.properties` / `file.open_with` | `commands.rs:1098` via `capture_clipboard_files` `interchange.rs:524` | excluded | Dialog must not open over the entry. | `properties_open_with_and_clipboard_on_the_parent_refuse` |
| `file.copy_path` / `file.copy_names` / clipboard copy / cut | `commands.rs:235`, export `interchange.rs:734`, name drop `session.rs:1278` | excluded | Drag source and clipboard share this export. | `properties_open_with_and_clipboard_on_the_parent_refuse` |
| Drop destination | `interchange.rs:967` `resolve_drop_destination`; desktop `dropDestination.ts:53` and `FilePanel.tsx:720` | excluded | Parent row is not a drop target (refused, not the pane folder). | `drop_on_the_parent_row_refuses`; desktop render owned by 3.2–3.5 |
| Desktop drag source | `fileSource.ts:17` `fileSourceOf`; `pointerDrag.ts:31` | excluded | The pane reports the window; core export drops the entry. | `properties_open_with_and_clipboard_on_the_parent_refuse` |
| `view.open` (F3) / quick view | `view.rs:39` `open_view` (`cursor_path`); `commands.rs:1060` `view.quick_toggle` | excluded | Decision 6. | `view_edit_and_open_in_other_on_the_parent_refuse` |
| `file.edit` | `edit.rs:31` | excluded | Decision 6. | `view_edit_and_open_in_other_on_the_parent_refuse` |
| `select.toggle_size` | `selection.rs:626` | excluded | Must not walk the parent directory. | `dir_size_on_the_parent_refuses` |
| `nav.open_in_other_pane` | `navigation.rs:659` via `cursor_target` `navigation.rs:51` | excluded | Must not open the parent directory in the other pane. | `view_edit_and_open_in_other_on_the_parent_refuse` |
| Quick filter | `navigation.rs:703` `quick_filter` → `ListingTable::set_filter` `listing.rs:840` | participates | Decision 4. Not removed. `total` stays the content match count. | `filter_keeps_the_parent_entry` |
| Find results | `find/engine.rs:980` `FindSession::query_window`; fed pane `find.rs:222` | excluded | Decision 7. `has_parent_entry` stays false. | `find_results_omit_the_parent_entry` |
| `find.feed_to_listbox` | `find.rs:858` | excluded | The fed window is the find window. | `find_results_omit_the_parent_entry` |
| Sort | `navigation.rs:735` `set_sort` | participates | Decision 2. Pinned at 0 for every `SortKey` × `SortDirection`. Content reorders under it. | `parent_stays_at_view_index_zero_under_every_sort` |
| `helm-cli ls` / `sort` / `filter` | `apps/helm-cli/src/lib.rs:3608` `query_window_output`, print `lib.rs:8700` `format_window`; callers `lib.rs:3633`, `3641`, `4346` | excluded | Resolved Question 8. Filter by the flag, never the name. | owned by 3.6 |
| Workspace-script `query window` | `lib.rs:8711` `format_window_with_sizes` (script text `lib.rs:6019`) | participates | Same window contract as the desktop, flag included. | `non_root_window_pins_parent_and_counts_content_only` (core window); print owned by 3.6 |
| TUI `query_list_window` | `apps/helm-tui/src/app.rs:11532` | participates | Reads the same core window. | core tests above; rendering owned by 3.5 |
| TUI row draw | `app.rs:12070` into `format_row_at_width` `app.rs:12135` | participates | Render the entry (up-arrow, `..`, empty ext/size/mtime, no mark). Identify by the flag. | owned by 3.5 |
| TUI cursor name / reveal | `app.rs:11507` `cursor_name_from_pane`; scroll `apps/helm-tui/src/window.rs:34` `window_for` and `:75` `scroll_to_show_cursor` | converted | `cursor_index` is a view index. Scroll math uses `tab.total` (content) and must add the entry. | owned by 3.5 |
| TUI footer | `app.rs:11929` `pane_footer` from `SelectionSummary` at `app.rs:9518` | excluded | Item and selected-size totals are the summary, content only. | `selection_summary_counts_content_only` (core); TUI paint owned by 3.5 |
| Desktop virtualizer / footer | `FilePanel.tsx:843` `listingTotal` (`window.total`); footer `paneFooter.ts:10` `paneSelectionSummary`; checkbox `FilePanel.tsx:1512` | converted | View length is `total + has_parent_entry`. Footer item count uses `total` (content). Checkbox must not be drawn on the entry. | owned by 3.2–3.4 |
