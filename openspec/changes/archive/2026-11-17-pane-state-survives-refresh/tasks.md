## 1. Watcher ignores staging names

- [x] 1.1 Add a failing `helm-vfs` notify-mapping test: no event for a `.helm-staging.*` path under any event kind, and a two-path rename from a staging name onto its final name yields only `Created` for the final name. Verify: red before the change (it was).
- [x] 1.2 Skip staging names in `emit_for_paths`. Verify: 1.1 green; `cargo test -p helm-vfs` green.

## 2. A vanished path is a removal

- [x] 2.1 Add a failing `helm-core` session test: a `Created` event whose re-stat answers `NotFound` removes the name and causes no rescan (the enumeration epoch is unchanged, and other events in the batch still apply). Verify: red before the change.
- [x] 2.2 Change `apply_watch_batch` to fold `NotFound` into a removal. Verify: 2.1 green.

## 3. Rescan reconciles in place

- [x] 3.1 Add failing `ListingTable::reconcile` tests:
  - survivors keep ids and get fresh metadata;
  - gone names are removed;
  - new names are inserted;
  - a different object identity or kind under the same name gets a new id;
  - a cached directory size survives;
  - view order, filter and hidden visibility are correct.
- [x] 3.2 Add a failing workspace test: a tab with marks and a cursor keeps both across a `Rescan` for entries that still exist, and a relative cursor move after the rescan moves from the cursor (not from the parent entry).
- [x] 3.3 Implement `ListingTable::reconcile` and make `rescan()` use it without moving the epoch. Rewrite the existing rescan tests that asserted id reassignment or selection clearing. Verify: `cargo test -p helm-core` green.

## 4. Specs, docs and product loop

- [x] 4.1 Update the delta specs (this change) and the audit report status.
- [x] 4.2 Desktop product loop: copy 135k files into the folder shown in a pane, mark 5 entries and page down during the copy. Marks and scroll position must hold to the end, and no rescan may happen (epoch unchanged). Record the outcome in `e2e.json`.
- [x] 4.3 `cargo clippy -p helm-core -p helm-vfs --all-targets -- -D warnings` and `cargo fmt --check`.
