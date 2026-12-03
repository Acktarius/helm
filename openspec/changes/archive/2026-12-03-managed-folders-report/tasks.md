## 1. Configuration

- [x] 1.1 Test and implement `managed.toml` and `managed.local.toml` loaders: merge by id, dormant roots, rejection of unknown keys, overlaps, volume roots and malformed input.
- [x] 1.2 Ship `.example` files and document the schema next to the loaders.

## 2. Lease

- [x] 2.1 Test and implement lease parsing: required fields, unknown-field preservation, newer versions, duplicate keys, size bound, non-following read.
- [x] 2.2 Test path binding: a copied lease is reported as mismatched; retention clamping.
- [x] 2.3 Publish the JSON Schema under `docs/`.

## 3. Report, new, pin, adopt

- [x] 3.1 Test the report against `FakeVfs` roots: sizes pending versus known, lease states, pins, `.keep`; count scanned entries, not time.
- [x] 3.2 Implement `new`, `pin`, `unpin` and `adopt` with atomic writes.
- [x] 3.3 Add API query and commands; update snapshots.

## 4. Configuration commands

- [x] 4.1 Test and implement `managed config show|validate|add-root|remove-root|set|add-kind|remove-kind` with `--json` and `--dry-run`; dry run writes nothing; rejected values leave files unchanged.
- [x] 4.2 Add the setting description records and `managed describe --json`; test every setting has a label, description and default.
- [x] 4.3 Test that error messages name the file, setting, problem and a fix.

## 5. Product loop

- [x] 5.1 Through `helm-cli managed config` (no hand-edited files), configure an allocate root in a temporary directory, create a folder with `managed new`, copy it, pin another, adopt a third, and assert the JSON report shows the correct kind, retention, pin and mismatch reasons.
- [x] 5.2 Update running-helm, the user guide and the managed-folders section of `docs/agent-settings-guide.md`.

Product loop passed on Windows with `cargo test -p helm-cli --test managed_product_loop --jobs 2 -- --test-threads=2`.
