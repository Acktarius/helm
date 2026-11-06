## 1. Reconcile foundations and freeze contracts

- [x] 1.1 Confirm `workspace-favorites-navigation` (8b) and `workspace-tui-redesign` (9) are complete and synced. Reconcile their final target encoding, invocation context, pick-only and activation types, store transaction and version code, and API version mechanism, and record deltas in design.md. Verify by linking the synced specs and the code locations used.
- [x] 1.2 Freeze the dynamic-target schema version with `favorite-places` (v4 if its v3 has landed, else v3), the `template` and `remote_template` encodings, the resolve query name, the `hotlist.create_missing_folder` ID and argument schemas, and the typed error set. Verify with catalog and schema snapshot drafts reviewed before any frontend wiring.
- [x] 1.3 Decide the local-date source: reuse 8a's local-zone seam if it exists, otherwise use Decision 8's `libc`/`windows` path. Confirm no new crate is needed, and record the `windows` feature addition in docs/tech-stack.md if one is used. Verify with `cargo tree -p helm-platform` showing no new third-party crate.
- [x] 1.4 Add failing regressions first: a GUID literal favorite stays literal, a template favorite opens its resolved folder, picker search performs zero resolution, and a failed resolution leaves panes unchanged. Verify that they fail against the 8b baseline for the expected reason.

## 2. Grammar, validation and store

- [x] 2.1 Test then implement the template parser and validator in `helm-core`: every token, placement rule, escape, lowercase case-sensitivity with suggestions, byte offsets, the 4,096-byte, 32-token, 128-byte-name and 255-byte-pattern bounds, and literal `.`/`..` and relative rejection. Verify with table tests plus a proptest that valid templates round-trip through canonical text.
- [x] 2.2 Test then implement native-variable input conversion (`%NAME%` on Windows; `$NAME` and `${NAME}` on POSIX), the explicit literal choice, and undefined-variable warnings that do not block saving. Verify with per-platform `cfg` tests and the canonical-output assertions from the specs.
- [x] 2.3 Test then implement the `template` and `remote_template` store variants, local-only token rejection on remote targets, load-time validation errors naming the record and offset, and the cached parsed form. Verify round-trip, hand-edited `{month}` failure with preserved live data, and literal-versus-template Add current identity.
- [x] 2.4 Implement the version gate: publish the lowest needed version, create an exclusive backup on the first raise, abort on backup failure, lower the version when the last dynamic target is removed, and reject dynamic variants under an earlier declared version. Verify with fresh-handle tests and a fixture in which an older-version reader reports the unsupported version without rewriting the file.
- [x] 2.5 Update `crates/helm-core/hotlist.toml.example` with every dynamic form, the token table, escapes, bounds and the version rule. Verify with the example-parses test.

## 3. Platform seams

- [x] 3.1 Add `helm_platform::known_folders`: Windows `SHGetKnownFolderPath` with `KF_FLAG_DONT_VERIFY`; Linux `$HOME` plus a 64 KiB-capped `user-dirs.dirs` parse with fallbacks; macOS `$HOME` subfolders. Verify with unit tests for parsed, quoted `$HOME`, absolute, missing and oversized files, a Windows test that finds the profile folder, and coverage staying at or above 80%.
- [x] 3.2 Add the local calendar date (or adopt 8a's seam) with a typed failure and no UTC fallback. Verify with a Unix `TZ` test showing local-versus-UTC day differences, and a Windows test asserting a valid date.
- [x] 3.3 Add `EnvLookup`, `KnownFolders` and `LocalCalendar` injection in core with native defaults, and counting fakes in `helm-testkit`. Verify that core tests run without touching the host environment or clock.

## 4. Resolution service

- [x] 4.1 Test then implement no-I/O resolution: one date snapshot, known folders, environment values joined as OS strings (lossless non-UTF-8 on Unix), the shared explicit-path parse, and invalid-resolved-path errors naming the token that caused them. Verify with a midnight-boundary test, the shell-syntax-is-inert test and zero provider calls.
- [x] 4.2 Test then implement `{newest:PATTERN}` as a streaming reducer: folders only, the dot and hidden rule, ties by greatest name, counting of entries without modification time, `TooManyEntries` above 100,000, no match, and local providers only. Verify with FakeVfs counters asserting exactly one `list` and zero `metadata`, and O(1) retained candidates.
- [x] 4.3 Test then implement `{repo}`: logical walk, `.git` folder or file, stop at the provider root or 64 levels, and the no-repository, unsupported-location and no-current-folder errors. Verify with FakeVfs metadata-call counts (exactly four in the spec scenario) and remote and archive routes making zero remote calls.
- [x] 4.4 Run file-system resolution off the workspace lock with a context snapshot, generations, the listing-deadline indicator, cancellation, and one in-flight request per invocation. Verify with a hanging FakeVfs fixture: workspace commands proceed while it hangs, a superseded result is discarded, and cancel releases it.
- [x] 4.5 Integrate activation: re-resolve, compare with `expected` and return ResolutionChanged, hand off to 8b's activation for every mode, record the concrete recent, and leave state unchanged with no extra tab on failure. Verify with core tests for each mode, stale capture, and no dedupe by resolved path.
- [x] 4.6 Integrate pick-only: return the concrete destination for the no-I/O class, NeedsResolution for the file-system class unless `allow_filesystem` is set, and resolve remote date templates without connecting. Verify that panes, tabs, selections, history, recents and the connection coordinator are unchanged, and that the connection-attempt counter stays zero.
- [x] 4.7 Implement the missing-folder plan (at most 8 ancestor probes, segment provenance, creatability) and `hotlist.create_missing_folder`: ConfirmationRequired, sequenced `Mkdir` jobs on completion events, chain failure reporting and captured open. Verify with ops-engine tests at worker counts 1 and 4 (order preserved, N jobs with Undo) and with base-folder and newest results never creatable.

## 5. API, commands and helm-cli

- [x] 5.1 Add the resolve query, dynamic record fields in folder and favorites observations, activation `expected`, and the create-missing outcomes in `helm-api`. Bump the API version narrative and update schema snapshots deliberately. Verify with `cargo test -p helm-api` and a reviewed `insta` diff.
- [x] 5.2 Register the extended add, edit and go schemas, the native-variable choice, `hotlist.create_missing_folder` availability and discoverability wording, and the picker-scoped Show target metadata, with no new global binding. Verify with catalog and keymap snapshots and the no-new-global-chord audit.
- [x] 5.3 Extend `helm-cli` grammar and output for dynamic records, resolve results and creation outcomes, and add the dev-fixture `--fixed-local-date`. Verify with CLI unit tests and the `--help` snapshot.
- [x] 5.4 Build the product loop in `apps/helm-cli/tests/` with isolated `HOME`, `XDG_CONFIG_HOME`, `LOCALAPPDATA`, test variables and a fixed date. It covers: add each template kind; restart and `query-api` resolve; `hotlist.go` asserting `query path`; ResolutionChanged after adding a newer folder; undefined-variable, no-match and no-repository errors with unchanged panes; create-missing with and without confirmation, asserting folders on disk and Undo; a remote date pick-only with zero connection attempts; and an older-version reader rejecting the store. Verify that the domain state assertions pass.

## 6. Desktop

- [x] 6.1 Wire gateway calls and generated TypeScript, and show dynamic rows (template tokens, Dynamic marker) with no resolution on open or search. Verify with frontend unit tests that count gateway resolve calls at picker open (zero).
- [x] 6.2 Implement the picker detail: automatic no-I/O preview for the highlighted row, Show target for the file-system class, cancellable slow and stalled states, `expected` on Enter, ResolutionChanged handling, typed error actions, and Copy resolved path versus Copy template. Verify with DOM tests for each state and stale-reply ordering.
- [x] 6.3 Implement the New folder create-missing form (full path, parent and segments; Confirm and Cancel) dispatching the confirmed command, with progress and Undo through normal operation surfaces. Verify with DOM tests showing that Cancel creates nothing and no chord carries confirmation.
- [x] 6.4 Add the manager's Folder/Dynamic type: token help, native conversion with keep-literal, live preview, positional errors, the undefined warning and the remote local-only rejection. Verify with editor DOM tests, including draft protection.
- [x] 6.5 Extend native desktop acceptance: open a date-template favorite from the picker and assert the destination listing, Show target and open a newest-child favorite, create-missing confirm and cancel, and an error that keeps the query and pane. Capture the new states in Daylight/Night at 1280×800 and 1024×768 for visual acceptance before any goldens.

## 7. TUI

- [ ] 7.1 Update the order-9 terminal picker and manager to consume the dynamic fields, no-I/O detail, explicit show-target, typed errors, ResolutionChanged, and create-missing through the name-prompt and y/n path, with the Dynamic editor type and no local parsing. Verify with TUI state tests and the real-binary loop for resolved-path display and a `n` answer that creates nothing.

## 8. Docs, verification and finish

- [ ] 8.1 Update `docs/user-guide.md` (dynamic favorites, token table, local date and zone, known folders per platform, environment variables and native input, newest and repo rules, bounds, errors, creation, remote limits, rollback), `docs/running-helm.md` (CLI loop), `docs/tc-migration.md` (`%VAR%` hotlist paths map to `{env:NAME}`), Keyboard Help and command text. Verify with doc link checks and a review against the specs.
- [ ] 8.2 Run the scoped tests: `cargo test -p helm-core`, `-p helm-platform`, `-p helm-api`, `-p helm-tui`, `cargo test -p helm-cli --lib` plus the new non-soak CLI target, `cargo clippy` with `-D warnings` for the touched crates, `cargo fmt --check`, and the desktop frontend checks. Account for pre-existing failures separately.
- [ ] 8.3 Record a `helm-cli bench` measurement of `{newest:*}` over the 100k-entry fixture and a warm picker open and search with 1,000 dynamic favorites on recorded reference hardware, against 8b's 100/50 ms goals and the 150 ms enumerate budget, without adding CI gates. Verify with the numbers stored in evidence.
- [ ] 8.4 Store CLI transcripts, native captures and bench output under `design/workspace-refresh/evidence/favorite-dynamic-targets/` with platform coverage and limits stated, and update the FAVORITES.md roadmap status. Verify that the evidence README links every artifact.
- [ ] 8.5 Review, fix findings and commit. Archive only when every task passes, then run the archive-to-adr judgment (dynamic target grammar, resolution timing and store version gate are likely ADR-worthy) and commit the archive.
