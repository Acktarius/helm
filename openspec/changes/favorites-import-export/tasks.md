## 1. Reconcile foundations and freeze contracts

- [x] 1.1 Confirm `workspace-favorites-navigation` (8b) and `workspace-tui-redesign` (9) are completed and synced. Reconcile 8b's final store transaction, the Undo token shape (single-record vs batch inverse), typed target identity, lossless path encoding, explicit-path parser, completion service and API version mechanism. Record whether `favorite-places` (F3), `favorite-alias-paths` (F4) and `favorite-dynamic-targets` (F6) have synced, and pick the design.md Decision 7/8 branch. Verify: a reconciliation note in the evidence folder names each contract and branch.
- [x] 1.2 Capture real fixtures:
  - TC 10/11 `wincmd.ini` in UTF-16LE and ANSI with per-value `EF BB BF` values;
  - DC 1.x `doublecmd.xml` on Windows and Linux;
  - GTK 3/4 bookmarks.

  Confirm the default config locations and DC's variable syntax against them. Verify: the fixtures are committed under `crates/helm-core/tests/fixtures/favorites-interchange/` with a README naming each source version and how it was produced.
- [x] 1.3 Freeze the command IDs (`hotlist.import.preview|apply|cancel`, `hotlist.export`), argument schemas, the `FavoritesImportPreview` query and result types, the candidate status and note enums, the typed errors and the CLI record names. Verify: catalog and API schema snapshots are reviewed with no default binding added.
- [x] 1.4 Add failing regressions before implementation:
  - a dry run must not change store bytes;
  - a stale revision must not write;
  - a `cm_` entry must never become a favorite;
  - an entity-declaration XML must be refused.

  Verify: the tests exist and fail for the missing behaviour.

## 2. Parse sources as bounded untrusted input

- [x] 2.1 Implement the bounded source reader and shared label sanitising: read cap + 1, typed limit errors, control and bidi character removal, empty-label fallback, left-shortening at 256 bytes. Verify: unit tests cover the 8 MiB/16 MiB caps, the 64 KiB line cap and each note.
- [x] 2.2 Implement TC `[DirMenu]` parsing:
  - `menuN`/`cmdN`/`pathN`, stopping at the numbering gap;
  - separators and submenus, including unbalanced ones;
  - `cd` detection, and skipped-command reporting limited to label plus first token;
  - `RedirectSection` reported and not followed;
  - unsupported target forms.

  Verify: fixture tests assert the exact candidates and reports.
- [x] 2.3 Implement strict TC decoding:
  - UTF-16LE and UTF-8 byte-order marks;
  - per-value UTF-8 signatures;
  - `auto`, `utf-8`, `utf-16le` and `windows-1252` (built-in table);
  - Windows `codepage:N` and system ANSI through `helm-platform` (feature flag on the existing `windows` dependency).

  Verify: fixtures decode Cyrillic, Japanese and `ü` exactly; the ambiguous file on non-Windows returns the typed encoding error; no replacement characters appear.
- [x] 2.4 Implement DC `DirectoryHotList/HotDir` parsing with `quick-xml` (version pin moved to workspace dependencies): DOCTYPE rejected, depth 32 enforced, `cm_` commands skipped, `Target` read, sort attributes noted. Verify: fixture tests pass, and the entity-bomb fixture is refused without large allocation.
- [x] 2.5 Implement GTK bookmarks parsing: percent decoding into lossless paths, labels, `sftp://`/`smb://` handed to remote matching, virtual schemes unsupported, credentials in URIs rejected and redacted. Verify: fixture tests pass, and a password never appears in the debug or display output of any result.
- [x] 2.6 Implement the Helm favorites file reader and its `favorites-export.toml.example`: strict top-level fields and version, per-entry unknown kinds, `unresolved` entries. Verify: the checked example parses, and the unknown-kind fixture reports one unsupported candidate among valid ones.
- [x] 2.7 Add property tests over arbitrary bytes for every parser. Verify: no panic, all bounds respected, and deterministic output for identical input.

## 3. Classify, preview, apply and export in core

- [x] 3.1 Implement shared classification:
  - one-level flattening with ` › ` prefixes and group joining by the alias case rule;
  - digit accelerator mapping only when unambiguous;
  - `%NAME%` handling on the F6 or single-pass expansion branch, with overrides;
  - second-pane targets on the F3 pair or noted-drop branch;
  - exact-one saved-connection matching and foreign-platform paths, with Windows UNC imports explicitly unsupported while local UNC routing remains a separate VFS change.

  Verify: unit tests cover each spec scenario.
- [x] 3.2 Implement preview status and selection: already saved by typed target identity, duplicate in source, shared-label note, Explorer unselected by default, limit excess. Also record the preview's digest, revisions and options, keep one pending preview per workspace computed off the workspace critical lock, and page it 50/200. Verify: tests cover determinism, stale-preview errors and counting zero provider, metadata and connection calls.
- [x] 3.3 Implement the append-only apply transaction on 8b's store: revision check, alias and slot re-check under the lock, whole-document limit validation, one publication, and one bounded Undo record for created favorites and groups. Verify: tests cover the stale-revision conflict, injected write failure leaving the exact prior store, append order, group reuse, full Undo, and Undo conflict after an edit.
- [x] 3.4 Implement Helm-file and GTK export writers and the atomic destination writer: overwrite confirmation, refusal of the store path and its temporary files, dropped-field counts. Verify: an export → import round trip into an empty store matches labels, groups, order, aliases, slots and targets, and the exported bytes contain no ID, revision or secret.
- [x] 3.5 Implement the Windows Quick Access probe in `helm-platform` and its fake: COM worker thread, attributes and file-system path only, 500 items, 10 s deadline, cancellation, typed unavailable elsewhere. Verify: fake-based core tests cover timeout, cancellation and filtering. A manual Windows 10 22H2 run, and Windows 11 if available, is recorded in evidence.

## 4. Expose the API, registry and CLI

- [ ] 4.1 Add the API query, command and result types, and register the unbound commands with availability metadata and search wording. Update the schema and catalog snapshots, the version narrative and the generated TypeScript together. Verify: `cargo test -p helm-api` and the catalog snapshot tests pass after deliberate snapshot review, and the default keymap snapshot is unchanged.
- [ ] 4.2 Add `helm-cli hotlist import|export`:
  - flags `--from`, `--encoding`, `--set-var`, `--select`/`--select-all`/`--exclude`, `--dry-run`, `--expect-digest`/`--expect-revision`, `--store` and `--connections-store`;
  - machine-readable records;
  - non-zero typed failures.

  Verify: CLI tests assert that dry-run store bytes are unchanged, that the digest and revision binding refuses a changed store, the created IDs, and that an export file re-imports into a fresh store.
- [ ] 4.3 Add workspace directive coverage: preview, paged `query-api`, apply, favorites Undo, cancel and export in one session against the fixtures. Verify: the product loop asserts the favorites collection before, after import and after Undo, not printed success.

## 5. Desktop wizard and TUI consumer

- [ ] 5.1 Build the Import… wizard in 8b's favorites manager:
  - source choice, with Explorer shown only on Windows;
  - path field with bounded completion and "Use selected file";
  - suggested default locations checked only after the user opens a source;
  - encoding and variable prompts only when needed.

  Verify: frontend tests cover the step logic, and no file is read before confirmation.
- [ ] 5.2 Render the paged preview grouped by status, with counts, notes and checkboxes only on selectable candidates. Apply with Undo feedback, recompute on conflict while keeping selections, and keep inputs on error. Verify: frontend tests plus native acceptance: import a TC fixture with one candidate deselected, assert the store records, then Undo.
- [ ] 5.3 Build Export…: format choice, destination path, overwrite confirmation, dropped-field summary. Verify: native acceptance asserts the file content and the refusal to write over the store path.
- [ ] 5.4 Update TUI exhaustive matches for the new API variants, show imported records after 8b's external-change refresh, and point help text to `helm-cli hotlist import`. Verify: `cargo test -p helm-tui` passes, and a PTY check shows the records imported by the CLI.

## 6. Docs, examples and finish

- [ ] 6.1 Update the docs:
  - `docs/tc-migration.md`: a "Bring your directory hotlist" section with dry run, flattening, accelerators, variables, second-pane paths, commands, `RedirectSection`, encodings and Undo;
  - `docs/user-guide.md`: all sources, both export formats and platform limits, including that Finder is unsupported and Explorer pin state is unknown;
  - `docs/running-helm.md`: the CLI grammar;
  - `docs/AGENT-INDEX.md`: new rows if needed.

  Verify: every example command is run against the fixtures and its output is quoted in evidence.
- [ ] 6.2 Run the scoped checks: `cargo test -p helm-core -p helm-platform -p helm-api -p helm-tui`, `cargo test -p helm-cli --lib` plus the affected non-soak CLI targets, scoped clippy with `-D warnings`, `cargo fmt --check`, and the frontend type, lint and test checks. Verify: all pass, and pre-existing failures are listed separately.
- [ ] 6.3 Measure preview and apply for a 10,000-entry TC fixture on recorded reference hardware against the 500 ms and 1 s targets. These are not gates. Verify: results, hardware and the counted zero target I/O are recorded under `design/workspace-refresh/evidence/favorites-import-export/`.
- [ ] 6.4 Record the evidence (CLI transcripts, native acceptance, Windows Explorer manual run, platform coverage), run code and security review of the parsers and fix the findings, update the FAVORITES.md roadmap status, and commit. Verify: the review findings are resolved or recorded, and the commit contains implementation, tests, snapshots and docs together.
- [ ] 6.5 Archive the change once all tasks pass and run the archive-to-adr judgment. That covers untrusted-import policy, the append-only import transaction and the portable favorites file format, which likely warrant a new ADR that references the favorites-store ADR 8b amends. Verify: the archive commit exists and `proposal.md` has a Decision record or a "No ADR" stamp.
