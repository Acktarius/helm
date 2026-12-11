## 0. Preconditions and decision record

- [x] 0.1 Confirm `archive-unpack-and-7z-pack` is archived (its `archive-unpack` capability, `.7z` pack, and `helm-cli unpack` / `archive-test` / `pack` exist). Rebase the MODIFIED pack requirement text on the archived spec if it changed. Verify: `openspec validate archive-formats-and-encryption --strict` passes against the synced specs.
  - The archived prerequisite supplies `helm-cli unpack`, `helm-cli archive-test`, and workspace `.7z` pack. The delta retains the synced `.7z` scenario. Task 5.1 verified standalone `pack` by creating an unencrypted `.7z` and extracting the original bytes with standalone `unpack`. Strict validation of the active change passed.
- [x] 0.2 Write the ADR (next free number) for direct `lzma-rust2` / `zstd` / `bzip2` use (versions already resolved through `zip` 8, so no new crate in `Cargo.lock`), the 7z crate's AES feature (list its transitive additions), the ISO choice (in-house versus `cdfs` / `hadris-iso` / `iso9660`, judged on licence, maintenance, Joliet, multi-extent and fuzz behaviour), and `zeroize` as a direct dependency. Update the `docs/tech-stack.md` archive row and `docs/adr/README.md`. Verify: `cargo tree -p helm-vfs -d` shows no new duplicate crate versions beyond those the ADR lists, and `cargo deny check` (if configured) passes.

## 1. Compressed tar browse and index (`helm-vfs`)

- [x] 1.1 Add `ArchiveKind::{TarXz, TarZstd, TarBzip2, Iso}` with extension and magic sniffing, keeping name-only classification on the listing path. Verify: `cargo test -p helm-vfs sniff` covers every new extension, wrong-magic refusals, and a counting-provider test showing zero content reads while listing a folder of archives.
- [x] 1.2 Implement the shared tar member index (streaming header pass, GNU long name / PAX, decompressed offsets, 64 KiB cancellation, lease-based abandonment, caps 1,000,000 members / 256 MiB with typed `ArchiveIndexLimit`, size+mtime revalidation, progress) and the forward read cursor. Move `.tar` / `.tar.gz` list/metadata/read onto it and leave their mutations unchanged. Verify: `cargo test -p helm-vfs tar` with `FakeVfs` counting parents asserts single decode per mount, linear in-order reads, prompt abandonment, no partial index, cap refusal with test-lowered caps, rebuild on change, and bounded peak buffer. The existing tar/tar.gz mutation tests must stay green.
- [x] 1.3 Add read-only tar-xz, tar-zstd and tar-bzip2 providers on the index, and register them in the workspace mount builder. Verify: `cargo test -p helm-vfs` round-trip list/read fixtures for each kind, `Unsupported` for every mutation, and `cargo test -p helm-core` enter/leave archive tests for one compressed kind.
- [x] 1.4 Add fuzz targets `tar_xz_list`, `tar_zst_list`, `tar_bz2_list` with seed corpora. Verify: each target replays its corpus locally without panic (`cargo fuzz run <target> -- -runs=0` on Linux, or the CI corpus replay job).

## 2. ISO provider (`helm-vfs`)

- [x] 2.1 Add the internal `ArchiveByteSource` port (OS file through `to_os_path`, bounded 128 MiB buffer otherwise, typed `ArchiveNeedsLocalFile`), with a counting fake for tests. Verify: `cargo test -p helm-vfs` asserts the local path never buffers the image and the non-local path refuses above the cap after reading only the sniff bytes.
- [x] 2.2 Implement the read-only ISO 9660 + Joliet provider (on-demand directory reads, `;1` stripping, multi-extent, hidden flag, recording time with offset, 65,536-record directory cap, UDF descriptor detection to `udf_present`). Verify: `cargo test -p helm-vfs iso` with generated fixtures (primary-only, Joliet, multi-extent, UDF bridge, hostile record length and self-loop) and sector-count assertions.
- [x] 2.3 Add the `iso_list` fuzz target with seed corpus. Verify: corpus replay without panic.

## 3. Encryption in providers (`helm-vfs`)

- [x] 3.1 Add `ArchivePasswordSource`, `ArchiveKey`, the redacted zeroizing `ArchivePassword`, and the `VfsError::ArchivePasswordRequired` / `ArchivePasswordRejected` / `ArchiveEncryptionUnsupported` / `ArchiveIndexLimit` / `ArchiveNeedsLocalFile` variants. Update every exhaustive `VfsError` match in core, ops, CLI and frontends. Verify: `cargo test -p helm-vfs` Debug-redaction test, and `cargo clippy --workspace --all-targets -- -D warnings`.
- [x] 3.2 Zip: read ZipCrypto and AES-128/192/256 members with a password from the source, and map the zip crate's password errors to the new variants (listing stays password-free). Verify: `cargo test -p helm-vfs zip` with fixtures per method, wrong password, ZipCrypto false accept caught by CRC, and an encryption-unsupported fixture.
- [x] 3.3 7z: enable the selected crate's AES feature, and read encrypted members and encrypted headers with scope-correct refusals. Verify: `cargo test -p helm-vfs sevenz` with 7-Zip-created reference fixtures (members-only and header-encrypted, right and wrong password).
- [x] 3.4 Pack: stream tar-family encoders (tar → xz/zstd/bzip2/gzip → staged handle), add AES-256 zip, and add 7z AES (members plus optional headers) behind a round-trip gate against a 7-Zip reference. Refuse encryption with tar, `encrypt_names` with zip, and empty passwords. Verify: `cargo test -p helm-vfs pack` round-trips for each new destination and each encryption mode, plus refusal tests. If the 7z gate fails, encrypted 7z pack returns `ArchiveEncryptionUnsupported` and the gap is recorded in the ADR.

## 4. Core, engine and API

- [x] 4.1 Implement `ArchivePasswordStore` in `helm-core` (64-entry LRU, zeroize on removal, keying by path+size+mtime, `while_open` / `until_exit` behaviour tied to mount refcounts and job holds). Wire it as the mounts' password source. Add `archive.unlock` (eager verification) and `archive.forget_passwords`. Verify: `cargo test -p helm-core` covering unlock/retry, rejection not stored, forget, eviction, unmount forgetting, until-exit retention, and identity change.
- [x] 4.2 Add the `archive.remember_passwords` setting (store, typed query/update, example file, actionable invalid-value error, immediate forgetting on switch to `while_open`). Verify: `cargo test -p helm-core` settings tests and the settings round-trip test in `helm-cli`.
- [x] 4.3 `helm-ops`: add the `ArchivePassword` parked question (`Retry` / `SkipEncrypted` / `Cancel`, attempt counter, purpose `Read` / `Create`) for Unpack, TestArchive, Copy, Move and Pack. Keep job password holds and exclude secrets from journal records. Verify: `cargo test -p helm-ops` with `FakeVfs` and the fake password source, covering park/unlock/retry, skip-encrypted, wrong-password re-park, restart re-park (journal replay), and encrypted pack resumed after restart parking with `Create`.
- [x] 4.4 `helm-api`: add the error kinds, commands, `ArchiveIndexStatus` query, pack encryption arguments, write-only password fields and the parked-question variant, then update snapshots deliberately. Verify: `cargo test -p helm-api` and `cargo test -p helm-core` registry snapshots. Add a test that serializes every response/event schema and asserts that no password field is present.
- [x] 4.5 Secret-hygiene test: an end-to-end core test with a distinctive fixture password covering unlock, unpack, encrypted pack, session save, and trace-level `tracing` capture, which then scans session, settings, journal, events and logs. Verify: `cargo test -p helm-core secret_hygiene` (or the crate that hosts it) passes.

## 5. helm-cli (product loop, P2)

- [x] 5.1 Add `--password-stdin` to `unpack`, `archive-test` and `pack`, `--encrypt aes256` / `--encrypt-names` to `pack`, the workspace directives `exec archive.unlock` / `exec archive.forget_passwords` / `query archive-index <path>`, typed `--json` error kinds, and documented exit codes. Do not add any argv or environment password input. Verify: `cargo test -p helm-cli` integration tests.
- [x] 5.2 E2E via `helm-cli` asserting domain side effects:
  - enter and list `.tar.xz`, `.tar.zst`, `.tar.bz2` and `.iso` fixtures in a workspace session and read a member's bytes;
  - pack each compressed tar kind and re-list it;
  - unpack an AES zip with `--password-stdin` and compare bytes;
  - `archive-test` a header-encrypted 7z without a password (typed kind and exit code), then with one (all members verified);
  - pack an AES zip and read it back;
  - assert that no output contains the fixture password.

  Verified on Windows with `cargo test -p helm-cli --jobs 2 --test integration archive_formats_encryption_e2e:: -- --test-threads=2` (6 tests). The Forge group run also passed the 8 existing `unpack_cli` tests. `forge e2e run` passed using the current `e2e.json`, which requires at least one passing test.

## 6. Desktop (`apps/helm-desktop`)

- [x] 6.1 Regenerate API types. Add:
  - the masked password dialog (archive name, in-memory note, inline rejection, Cancel, and Skip encrypted files for parked jobs), dispatching `archive.unlock` and then re-dispatching the original request;
  - pack dialog encryption fields (confirmation match, "Also hide file names" for `.7z` only, the Explorer AES note);
  - the "Indexing archive… N%" pane loading text driven by `ArchiveIndexStatus`;
  - the UDF notice for `udf_present`;
  - Settings → Archives "Remember archive passwords" (While the archive is open / Until Helm closes), with its explanation sentence, search synonyms (password, archive, zip, 7z) and Reset to default.

  Verify: Vitest component tests for each flow, the contrast gate, and `vite build`.

  Forge verified the same frontend regression command against the old and updated desktop implementations. The focused suites, contrast, row motion, API type generation, TypeScript and Vite production build passed. Quick View unlock, retry and cancellation were tested with mocked core responses.

- [x] 6.2 Desktop product check over CDP on Windows: enter an AES zip, answer the prompt, view a member, and run an encrypted unpack. Verify: a recorded run with the parked-job prompt resolved. Report Linux/macOS as not covered unless they were run.

  The Windows WebView2 drive reproduced the missing AES member on the pre-change binary. On the updated binary, the masked F3 prompt showed an inline rejection, then retried the same member successfully. Unpack parked and completed with all 35 fixture bytes matching. Separate jobs settled through Skip and Cancel. Forge recorded both runs and saved four captures. Native coverage was Windows only.

## 7. TUI (`apps/helm-tui`)

- [x] 7.1 Add the masked password prompt, the pack encryption fields, indexing progress text, the UDF notice, and the setting in the Settings screen, through the same core commands. Verify: `cargo test -p helm-tui` render/interaction tests, including masked input and inline rejection.

## 8. Docs

- [x] 8.1 Update:
  - `docs/user-guide.md`: new formats, first-open indexing cost and cancellation, the O(offset) read note with Unpack recommended for bulk, ISO limits (UDF, Rock Ridge, non-local cap), password prompt and memory modes, AES zip and Explorer, never saved to disk;
  - `docs/tc-migration.md`: pack dialog encryption versus TC's "Encrypt", password prompt behaviour, formats TC reads through plugins;
  - `docs/running-helm.md`: CLI flags, directives, exit codes, `--json` kinds;
  - `docs/agent-settings-guide.md`: `archive.remember_passwords` row, plus the rule that agents never type archive passwords for the person and that `--password-stdin` input comes from the person;
  - `docs/settings-ux.md` quick check if the Archives section is new;
  - `docs/roadmap.md` change status.

  Verify: doc examples executed against the built `helm-cli` where they are commands, and `cargo fmt --check` plus `cargo clippy --workspace --all-targets -- -D warnings` clean.
- [x] 8.2 Final verification: `cargo test --workspace --exclude helm-cli`, then `cargo test -p helm-cli --lib` plus the archive e2e target (`--jobs 2`, `--test-threads=2`). Verify: green, with pre-existing failures listed separately from regressions.
  On native Windows the complete non-soak CLI run passed 248 library tests and 696 integration tests, with one existing ignore. The archive product loop verified extracted bytes and typed refusals. Workspace formatting and strict all-target Clippy passed. The full desktop package passed 5,112 tests, and Windows WebView2 exercised AES unlock, F3, Unpack, Retry, Skip and Cancel.

  The unfiltered non-CLI workspace run recorded 7,166 passes and eight failures. Six archive-related failures passed their follow-up checks after corrections. Two failures also reproduced before the change: the operations pause/failure identity assertion and the terminal ignored-file colour preview expecting the old Git marker. Network-share ownership, recovered-job cleanup, nested external mounts and while-open password retention passed their regression tests. Linux and macOS UI runs and live fuzzing were not performed; the checked-in archive corpus was replayed on Windows.

  On the final Windows tree, the non-CLI workspace run recorded 7,173 passes, 36 ignored and one failure, with the two baseline exceptions excluded. The folder-tree regressions passed. The desktop remote-recovery event assertion failed once and passed the exact Forge replay on the same sources. It also passed the preceding workspace run.
