## Context

See proposal.md (Why). The current code knows nothing about recents. `crates/helm-core/src/workspace/hotlist.rs` keys favorites by name. `hotlist_store.rs` is a v1 TOML store that reloads before its temp-file-plus-rename writes, with no cross-process lock. `helm-core`'s `Clock` exposes only a monotonic `Instant`, with no wall-clock day.

`helm-platform::drives::DriveEntry` has `kind: System | Local | Network` and a cached access state, but no removable flag. The Windows probe already calls `GetDriveTypeW` through hand-written FFI and folds removable and optical drives into `Local`. The settings store is `settings.toml` v1 with additive optional fields and a checked `settings.toml.example`. The desktop Config diagnostics enumerate store IDs in `overlays/diagnostics.ts` (`CONFIG_STORE_IDS`). `name_filter.rs` already has a `*`/`?` glob matcher. helm-cli has standalone `settings` and `connections` subcommands, and a stdin-driven `workspace` that takes injectable `--hotlist-store`, `--settings-store` and `--session-store` paths.

This change builds on requirements that 8b (`workspace-favorites-navigation`) introduces and that are not yet in the main specs:

- the combined folder query (sources, sections, paging, typed-target deduplication, stable result IDs);
- the successful-visit accounting behind 200 session recents and `navigation.record_recent_folders`;
- captured activation modes and pick-only resolution (8b task 5.6);
- the lossless local-path encoding;
- the cooperating-process store lock.

F5 therefore adds requirements and never modifies 8b's. Order 9 supplies the terminal picker and Settings views that F5 extends. Implementation starts only after 8b and order 9 have completed and synced.

## Goals / Non-Goals

**Goals:**

- Durable, decayed "Suggested" local folders that keep no visit log.
- Hard privacy guardrails: exclusions, Forget and Clear, and deletion on turn-off.
- Zero I/O on the query and navigation paths.
- Crash-proof and corruption-tolerant storage that is safe across processes.
- A pre-registered, reproducible measurement gate that decides the default, enforced by a test.
- One shared implementation across CLI, desktop and TUI.

**Non-Goals:**

- Remote or virtual suggestions and file suggestions.
- Rename following.
- Sync or export.
- Telemetry of any kind.
- Changing 8b's recent accounting, its 200-entry list or its tie-breaks when suggestions are off.
- F2's quick-menu layout, which only consumes the Suggested window.

## Decisions

### 1. A separate soft-data TOML store with its own failure policy

`data_dir()/folder-suggestions.toml` can be overridden by `HELM_FOLDER_SUGGESTIONS_FILE` (desktop and TUI resolution beside `hotlist_file.rs`) or by `--suggestions-store` (CLI). A sketch of the schema, also shipped as `crates/helm-core/folder-suggestions.toml.example`:

```toml
version = 1
instance = "fs-7f3c9a1e"   # opaque, generated when the file is created (8b's opaque-ID generator)
epoch = 3                  # incremented by Forget / Clear / exclusion purge
[[folder]]
path = "/home/me/Projects/helm"   # 8b lossless local-path encoding
visits = 12.43                    # decayed count, written with 2 decimals
last_visit = 2026-09-29           # TOML local date, UTC day
```

TOML keeps the data inspectable, which matters when the privacy promise is "you can see exactly what is kept". 500 typical records are about 60 KB and parse in well under 10 ms. The limits are 500 records, a 4 MiB file (checked on metadata length before reading) and a 4,096-byte encoded path; longer paths are simply never recorded.

The failure policy deliberately differs from favorites. Favorites are user-authored and must fail loudly without being overwritten. Suggestions are soft, regenerable data, so a corrupt file is moved to one retained backup, `folder-suggestions.corrupt.toml`, and the store starts empty (Decision 8).

*Alternatives:*

- A section in `session.toml` or a v3 `hotlist.toml`. Rejected by Decision 4 (its own file, never shared with favorites), and because it couples lifetimes: disabling must delete only this data.
- SQLite or a binary format. Rejected as a new dependency with opaque content.

### 2. The decayed visit count is an exact exponential sum

`score = v · 2^(−age/H)`, and on each visit `v ← min(10000, v · 2^(−age/H) + 1)`, with `H = 14` days, `age = max(0, today − last_visit)` and today taken as the UTC day number. By induction, `score(t) = Σ over visits 2^(−(t − dᵢ)/H)`. So two numbers per folder reproduce a full exponentially decayed history exactly, which is what makes "count + last day, no visit log" sufficient.

`v` is stored as a float rounded to 0.01. An integer count loses too much. With rounding, daily visits saturate at 11 instead of the true 20.7, and a count of 1 never decays below 1.

The UTC day comes from a new injectable wall-day source (`SystemTime` to days since the epoch). Dates are formatted with a civil-from-days routine, so no chrono or time crate is needed. A future `last_visit` (clock skew) clamps age to 0. At 14 days, a folder used several times over the last two weeks beats a folder used heavily two months ago. The measurement sweep (Decision 12) may select 7 or 30 instead; if it does, the specs' constants and scenarios are amended in this change before archive.

*Alternatives:*

- zoxide-style global aging plus coarse recency buckets. Rejected: it needs sub-day timestamps to form the buckets, and it ages every entry on each write.
- A pure visit count. Rejected: stale heavy use dominates forever.
- Pure recency. Rejected: that is the baseline the feature must beat.

### 3. Deterministic decay pruning within about 500 records

Each write and load drops records scoring below 0.05. A single visit therefore expires after 61 days; 10 decayed visits expire after about 107 days. The cap is 500, and when inserting would exceed it, the lowest-ranked record is evicted, with the candidate included in that comparison.

The rank order is:

1. score, descending;
2. `last_visit`, newer first;
3. `v`, larger first;
4. lossless path bytes, ascending.

The last key makes pruning and display total and deterministic. A saturated store keeps folders used more than once in about two weeks and does not churn them for one-off visits; session recents still show those one-offs.

*Alternatives:*

- LRU eviction. Rejected: it is recency again, and it defeats the point.
- Always admit the newcomer. Rejected: it evicts a folder used three times today in favor of a single visit.

### 4. One visit hook and a cheap, I/O-free eligibility pipeline

F5 subscribes to the same successful-visit event that 8b emits for session recents. That event fires once per successful navigation generation, including empty folders, and not for failure, cancellation, highlights, pick-only resolution, enumeration batches, passive tab activation or session restore. F5 adds no second definition of a visit; task 1.1 reconciles the final event with 8b.

Eligibility is checked cheapest first:

1. The route kind must be a local File folder. Remote, network-catalogue, server, archive and virtual routes are rejected.
2. The encoded path must be within the 4,096-byte bound.
3. The path must not fall under an exclusion root. These roots are computed once at workspace open:
   - temp: `std::env::temp_dir()`, `TMPDIR`/`TMP`/`TEMP`, `/tmp`, `/var/tmp`, `/private/tmp`, `/private/var/folders`, `%SystemRoot%\Temp` and `%LOCALAPPDATA%\Temp`;
   - trash: `$Recycle.Bin` at any volume root, XDG `Trash` and `.Trash-<uid>`, `~/.Trash` and `/.Trashes`;
   - Helm's data directory.
4. A longest-prefix match of the path against the cached `DriveSnapshot` mount roots (no probing) must find a volume. If there is none, including before the first snapshot is hydrated, the visit is skipped. UNC paths count as network.
5. The volume's kind and media must be allowed: network is skipped unless `suggest_network_folders` is on, and removable unless `suggest_removable_folders` is on.
6. The path must not match a compiled user exclusion pattern.

Root and pattern comparisons fold case on Windows and macOS, so they err toward excluding. Stored identity stays lossless per 8b.

Recording updates an in-memory map (at most 500 entries plus at most 500 pending deltas) and marks the store dirty. No filesystem, metadata, drive or network I/O happens on this path.

*Alternatives:*

- `stat` or realpath at visit time. Rejected: it is I/O on navigation, it can hang on dead network mounts, and it breaks P1.
- Record everything and filter at display. Rejected: the sensitive paths would already be on disk.

### 5. A removable classification lives in helm-platform

`DriveEntry` gains `media: Fixed | Removable | Unknown`, computed inside the existing cached probe, so readers do no I/O.

- **Windows:** `DRIVE_REMOVABLE` and `DRIVE_CDROM` are `Removable`. For `DRIVE_FIXED`, an `IOCTL_STORAGE_QUERY_PROPERTY` bus-type query marks USB, SD and MMC buses `Removable`. It uses the same hand-written FFI style as `GetDriveTypeW`, with no windows-sys dependency. If the query fails, the drive stays `Fixed`.
- **Linux:** resolve the mount source to `/sys/class/block/<dev>` and read `removable` for the device or its parent disk, plus a USB check on the sysfs device path. Mounts under `/media/` and `/run/media/` are `Removable`.
- **macOS:** non-boot `/Volumes/*` local mounts are `Removable`. This is a conservative heuristic without DiskArbitration: it over-classifies secondary internal volumes, which only excludes them.

Pure classifiers take fixture rows, so every OS is tested in CI, and `helm-cli drives` prints the media value. Suggestions exclude `Removable` only. `Unknown` media on a local or system volume is allowed; volume kind still decides network exclusion.

*Alternatives:*

- Core path heuristics alone. Rejected: they miss Windows letters entirely.
- The `sysinfo` crate. Rejected: a new dependency for one flag.

### 6. Two settings with an explicit hierarchy

These live in 8b's `[navigation]` section:

- `record_recent_folders` (8b, the master switch);
- `folder_suggestions` (default equal to the gate constant);
- `suggest_network_folders` and `suggest_removable_folders` (both default false);
- `suggestion_exclusions` (at most 64 patterns of at most 512 bytes).

Suggestions are effective only when `record_recent_folders && folder_suggestions`. So turning off all folder history also deletes durable learning, and a user can still keep session recents without a durable file. The UI nests the suggestion controls under the recent-folders switch and disables them when it is off.

One core "suggestion settings transition" routine applies the side effects: delete on effective on-to-off, purge on newly added exclusions, and start empty on off-to-on. It is used both by workspace dispatch (desktop, TUI, CLI `workspace`) and by the standalone `helm-cli settings set` path, which gains `--suggestions-store`, so the effects are identical without a workspace.

The include toggles exist because Decision 4 says "excluded **by default**". A user whose daily work is on a mapped NAS drive needs a way in, and the default remains private.

*Alternatives:*

- One setting governing both. Rejected: it forces a choice between "no history" and "a durable file".
- Replacing 8b's boolean with `history = off | session | durable`. Rejected: it modifies an 8b contract and needs a settings migration.

### 7. Debounced, lock-protected writes with incarnation checks

A write is scheduled 5 s after the last change and forced within 30 s of the first unwritten one. It reuses the workspace's existing debounce scheduling pattern with its own timer. Close and explicit flush write immediately. The state is copied under the workspace lock, and file work happens outside it.

A write:

1. takes 8b's cooperating-process lock, with a bounded wait of 2 s;
2. re-reads the effective setting from `settings.toml`;
3. reloads the file;
4. merges pending deltas only if the file's `(instance, epoch)` equals the incarnation this process last loaded, or if the process last saw no file and the file has `epoch = 0`; otherwise it drops the deltas and adopts the file;
5. prunes, writes a uniquely named temporary sibling and renames it over the target.

Destructive operations (Forget, Clear, purge) run the same transaction and increment `epoch`. That is why process B's pending visits cannot resurrect folders that A just forgot.

A background re-check every 30 s (setting plus file incarnation, off the query path) makes idle processes drop cleared or disabled data. On a busy lock or an I/O failure, deltas are kept up to 500 folders (the lowest pending are dropped beyond that), and the write is retried.

*Alternatives:*

- Write-through on every visit. Rejected: one file write per navigation causes lock churn across processes.
- Unlocked writes. Rejected: lost updates, and resurrected forgotten folders.

### 8. Corruption and newer-version handling

A load that fails for any reason triggers recovery under the lock. The reasons are:

- read error, or a size over 4 MiB;
- TOML parse failure, or unknown fields;
- more than 500 records, or a duplicate path;
- a `visits` value that is not finite or is outside (0, 10000];
- an invalid date, or a path that does not decode as local.

Recovery renames the file to `folder-suggestions.corrupt.toml`, replacing any previous backup so disk use is bounded to one. The store starts empty with a new `instance`, and the problem is reported through the new `suggestions` entry in the Config diagnostics. If the rename fails, the original is left alone and suggestions stay inactive for the process (nothing is recorded or written), so a transient permission problem cannot overwrite data.

`version > 1` means a newer Helm wrote the file. It is left untouched and suggestions stay inactive with a diagnostic. This mirrors 8b's "older builds reject newer stores" without the fail-loud cost. Nothing on these paths panics, and workspace open always proceeds.

*Alternatives:*

- Fail loudly as favorites do. Rejected: the feature would be stuck until manual repair, for data with no user authorship.
- Discard silently. Rejected: it loses evidence, and the brief requires a backup.

### 9. Turning off deletes, completely and truthfully

On an effective on-to-off transition, the lock is taken and the following are deleted: the target, the temp siblings matching its naming pattern, and `folder-suggestions.corrupt.toml`. Directories are never removed. The live list is cleared and recording stops. At workspace open with suggestions effectively off, any leftovers are deleted again.

If a delete fails, the setting is still saved off, nothing is shown or recorded, and a diagnostic names each remaining path; deletion is retried at the next open. Re-enabling creates a fresh store with a new `instance`. A downgrade to a pre-F5 build leaves the file on disk unused, and the docs say to turn suggestions off before downgrading.

*Alternative:* keep the file and just stop reading it. Rejected: it contradicts Decision 4.

### 10. Suggested as a folder-query source

The query computes today once per call and scores the at most 500 in-memory records: O(500) floating-point work, with no I/O.

- **Empty All view:** favorites in saved order, then Suggested (at most 5, rank order, excluding favorite targets and the captured invoking folder), then 8b recents (at most 5, excluding rows already shown). The Suggested section adds at most 5 rows.
- **Suggested filter:** pages every record with 8b's windows (50 default, 200 maximum).
- **Search:** match class, then favorite status (favorites in saved order), then among non-favorites, records with a suggestion rank ahead of those without, then 8b's recent visit sequence, then the stable result ID.

When suggestions are disabled, inactive or empty, the code path produces exactly 8b's results, and a regression test compares both outputs. Deduplication uses 8b's typed target identity and adds a Suggested badge. Result IDs derive from typed target identity as 8b's recents do, and are stable for the process lifetime. A caller-bounded Suggested window is the seam F2's quick menu consumes. F1 may show Suggested through pick-only resolution, which never records a visit.

*Alternatives:*

- Blend suggestions into the Recent section. Rejected: it conflates session and durable data and makes Forget ambiguous.
- Let usage boost favorites. Rejected by Decision 4.

### 11. Forget, Never suggest and Clear

`Forget(path, exclude)` removes the record and also removes the folder from this workspace's session recents, so it disappears everywhere at once, then increments `epoch`. With `exclude`, it appends the exact folder as a pattern (with `\` normalized to `/` for matching), validated against the 64-pattern limit, and saves it through the settings transition. `Clear` removes all records and increments `epoch`, and the UI confirms with a count first.

The proposed command IDs are `hotlist.forget_suggestion` (`{ path, exclude? }`) and `hotlist.clear_suggestions`, titled "Forget Suggested Folder" and "Clear Folder Suggestions". They are unbound and discoverable under suggested, frequent, recent, history and forget. The final prefix and category follow whatever 8b freezes for its recent-clear command (task 1.3).

In the picker, the row action menu (pointer, Menu key or Shift+F10) offers Forget, Never suggest and Add to favorites. Add to favorites uses 8b's `hotlist.add` with an explicit target.

*Alternative:* Chrome's Shift+Delete to remove a suggestion. Rejected: in Total Commander, Shift+Del is permanent delete, and a focus slip must never turn "forget a suggestion" into deleting files.

### 12. A pre-registered measurement gate bound to the default

**Evaluator.** `helm-core` gains a replay evaluator driven by `helm-cli suggestions evaluate`. It feeds visit events through the production eligibility, store (in memory), pruning, section and search code, under two policies:

- **Candidate (F):** the spec as written.
- **Baseline (R), plain recency:** identical data, sections and slot counts, but with Suggested ordered by the most recent visit and non-favorite search ties by recency only.

8b as shipped (session-only recents) is reported for context and does not gate.

**Tasks and cost.** A task is a `jump`-origin visit to a destination seen before in the trace, which is not a favorite and not the tab's previous folder. The cost of a task is the smallest of:

- `i`, the destination's 1-based row in the empty All view (i − 1 Down presses plus Enter; favorites come first);
- over prefixes of the destination's last segment of 1 to 16 characters, `k + (r − 1) + 1`, where `r` is the destination's rank for that prefix within the first page of 50;
- the full display path length plus 1.

Hit@5 in Suggested and MRR are reported but do not gate. The primary metric is the macro mean of cost across families (scripted) or over tasks (trace).

**Scripted corpus.** It lives in `helm-testkit` and is seeded (seed `20260929`), generating 60 simulated days per family. Every family has about 30 jump tasks per day, 4 favorites, and a 30% chance that a jump is preceded by an adjacent walk through ancestors, which models traversal pollution. The families are:

1. `steady-working-set`: 8 projects with Zipf(1.1) popularity and 20% one-off noise.
2. `context-switch`: working set A for days 1–30 and a disjoint set B for days 31–60.
3. `periodic`: 5 daily folders, plus a weekly folder (3 visits every 7th day) and a monthly folder.
4. `exploration-bursts`: 6 steady folders, plus 40 one-off folders on each of 4 burst days.
5. `duplicate-names`: 6 projects, each with `src`, `docs` and `build`, with tasks that target them by name.
6. `favorites-overlap`: 50% of the popularity is on the 4 favorites.
7. `many-sessions`: 10 sessions per day, so session recents reset constantly.

The families, parameters and seed are frozen in task 1.4, before any ranking code exists.

**Real trace.** Traces use the JSONL format below, from at least one opt-in user, with at least 14 distinct days and at least 300 tasks. The comparison uses paired per-task differences with a 2,000-resample percentile bootstrap and a recorded seed.

**Thresholds.**

- Scripted: F ≤ 0.90 × R overall, and no family's F > 1.05 × R.
- Trace: F ≤ 0.95 × R, and the upper bound of the 95% interval of mean(F − R) is below 0.

`H ∈ {7, 14, 30}` is chosen on the scripted corpus only, then the trace is evaluated with that value.

**Binding to the default.** The gate record is `crates/helm-core/folder-suggestions-gate.toml`. It holds the verdict (`pending | pass | fail`), the evaluator version, the constants (H, floor, cap, section size), the corpus seed and hash, the scripted metrics, and the trace aggregates (days, tasks, means, interval), with no paths. Two tests enforce it:

- a core test asserts `DEFAULT_FOLDER_SUGGESTIONS == (verdict == pass)` and that the constants match the compiled ones;
- a CLI test re-runs the scripted corpus and asserts that the recorded scripted metrics reproduce within 1e-3.

Any ranking change that moves the metrics therefore fails CI until the gate is re-run. The evidence README under `design/workspace-refresh/evidence/folder-suggestions/` explains the record.

**If the gate fails,** the default stays false and the feature ships opt-in. The results go back to the user; nothing flips silently.

*Alternatives:*

- Telemetry-based A/B testing. Rejected: Helm has no telemetry, and adding it contradicts the privacy stance.
- Hit@k alone. Rejected: it ignores the typing path, where most jumps actually happen.
- A hand-written corpus. Rejected: it is easy to bias. A seeded generator with pre-registered parameters is used instead.

### 13. An opt-in trace for real-use evidence

`HELM_SUGGESTIONS_TRACE=<file>` is read once at process start. It is a feature toggle, per AGENTS.md's env-var guidance, and is documented in the desktop and TUI `.env.example`. When set, eligible visits (post-exclusion only) append JSONL lines of the form:

```json
{"v":1,"seq":N,"day":"YYYY-MM-DD","session":S,"tab":T,"origin":"jump|adjacent|history","favorite":bool,"path":"…"}
```

The origin comes from the originating intent: child and parent steps are `adjacent`, `history.back` and `history.forward` are `history`, and everything else is `jump`. Recording stops at 200,000 lines or 64 MiB, with a final marker line. The product never reads the trace, the evaluator prints aggregates only, and traces are never committed.

This trace is a measurement instrument, not product storage. Decision 4's "no visit log" governs the suggestions store, and the trace is off unless explicitly set.

### 14. API, CLI and frontends

**API.** `Query::FolderSuggestions { offset, len }` returns records, total, more, epoch and status (`Enabled | DisabledBySetting | InactiveNewerVersion | InactiveBackupFailed | RecoveredFromCorruption{backup}`). The folder-result source metadata gains `Suggested`. There are typed outcomes and errors for Forget, Clear and the settings transition. Settings query and update gain the four fields, and `DriveEntry` gains `media`. Schema snapshots, generated TypeScript, CLI output and exhaustive TUI matches are updated together, under the version narrative 8b reconciles.

**CLI.**

- `helm-cli suggestions list|forget <PATH> [--exclude]|clear|evaluate [--scenarios builtin|DIR] [--trace FILE] [--half-life D] [--json]`, all with `--store`.
- `helm-cli settings --suggestions-store`.
- `workspace --suggestions-store`, with `--today YYYY-MM-DD` in dev-fixture builds only.
- The workspace directive `query folder-suggestions`.

**Desktop.**

- Store resolution beside `hotlist_file.rs`, with a trace toggle.
- Picker section, filter, glyph, badge and row menu (Decisions 10 and 11).
- A Settings group beside 8b's recent-folders control.
- A `suggestions` entry in `CONFIG_STORE_IDS`.

**TUI.** The same core data is exposed through order 9's picker row-action surface and Settings view.

## Risks / Trade-offs

- [Risk] Traversal pollution: ancestors reached on the way to a destination accumulate visits and crowd Suggested. → 8b's accounting is kept as the brief requires. The corpus models walks (30%), so the gate exposes the problem if it matters. Pass-through damping is an open question, used only if the gate fails.
- [Risk] The gate never passes, or no real trace is contributed. → The default stays false by test, the feature ships opt-in, and the user decides with the recorded evidence.
- [Risk] The corpus is biased toward frecency. → Families, parameters and seed are frozen before implementation. `context-switch` and `exploration-bursts` favor recency. A real trace is also required.
- [Risk] Default-on learning surprises users. → Local-only data with only a path, a count and a date; built-in exclusions; a "Why suggested?" link; Forget, Clear and a turn-off that deletes; and privacy docs.
- [Risk] Removable misclassification (Windows USB hard drives, macOS internal volumes). → The bus-type query on Windows, the conservative macOS heuristic, user patterns, and documented limits.
- [Risk] Resurrection in a narrow window: B last saw no file, and A disables and re-enables within one flush window. → Incarnation checks, setting re-reads at write, and the 30 s re-check bound it to at most 30 s of B's visits; this is documented.
- [Risk] Deleting a user-chosen override path on disable. → Only the configured file, its own temp-sibling pattern and its `.corrupt.toml` backup are deleted, never directories; this is documented at the variable.
- [Risk] Picker latency and row growth. → At most 5 extra rows and O(500) scoring. 8b's 100 ms open and 50 ms warm-search p95 goals are measured with 1,000 favorites, 500 suggestions and 200 recents.
- [Risk] The trace leaks paths if shared. → It is env-only, stops at its bound, the evaluator output has no paths, and the docs warn against sharing it.
- [Risk] Float differences across platforms flip the scripted replay. → Metrics are rounded to 4 decimals, compared within 1e-3, and ties are broken deterministically by path bytes.
- [Trade-off] Case-variant spellings of one Windows folder can form two records. → This follows 8b's lossless identity; both decay independently.

## Migration Plan

1. After 8b and order 9 sync, reconcile the visit event, lock, path encoding, `[navigation]` settings, command prefix and API version policy. Freeze the constants, IDs and gate corpus. Land failing regressions.
2. Ship the store, eligibility, platform media, query integration, API, CLI, desktop and TUI with the compiled default false and the gate verdict `pending`. No migration is needed: the file is new, the settings fields are additive, and older builds ignore both.
3. Run the scripted gate and select H. Collect at least one opt-in trace of at least 14 days (the maintainer's own use) and evaluate it once. Record the verdict. On a pass, flip the default together with the gate file in one commit, so both tests pass.
4. Rollback: set `folder_suggestions = false` (deletes data) or revert the default commit. Older binaries ignore the file, and the docs advise turning suggestions off before downgrading.

**Resolved (user, 2026-11-03; superseded 2026-11-04 by "Gate result and amendments": the scripted gate failed, the verdict is `fail` and no default-on follow-up is created):** this change ships with the gate verdict `pending` and the compiled default false. It builds and verifies everything else, including the scripted gate and the H sweep, and makes the trace step runnable. Step 3's real-trace collection, its evaluation and the default flip move to a follow-up change, `folder-suggestions-default-on`, run after at least 14 days of tracing. The gate requirement itself is unchanged: the default can only become true through a recorded pass.

## Reconciliation with 8b and order 9 (task 1.1, coordinator rulings 2026-11-03)

Task 1.1 recorded the real contracts in `design/workspace-refresh/evidence/folder-suggestions/README.md`. Where they differ from the text above, these rulings bind:

1. **Context is historical.** 8b's recents, id-keyed favorites (`favorite_store.rs`, with `hotlist_store.rs` as a shim) and the wall clock exist. 8b's requirements are in the main specs.
2. **The visit.** There is no separate event. A successful visit is the `EnumerationPhase::Complete` promotion branch of `Workspace::record_successful_folder_visits` (queued by `note_folder_navigation`). Session restore and passive tab switches never queue one. F5 records durable visits from that same branch, gated by `visits.enabled` exactly like session recents. Promotion is lazy, so every durable flush path (debounced write, close and explicit flush) calls `record_successful_folder_visits` first; otherwise the last visit before exit would be lost.
3. **The lock.** The cooperating-process lock is extracted from `favorite_store.rs` into a shared helper that both stores call; favorites keep their lock file and 500 ms wait unchanged. Suggestions use their own sibling, `folder-suggestions.toml.lock`, with Decision 7's 2 s bounded wait.
4. **Path identity.** The stored identity is 8b's `FavoriteTarget::Local` path (segments that are `Text` or `Native`), serialized exactly as the favorites store serializes it. The `path = "…"` string in Decision 1's sketch is illustrative only; the example file follows the real encoding.
5. **Command IDs.** The IDs are `folders.forget_suggestion` (`{ path, exclude? }`) and `folders.clear_suggestions`, in category Hotlist, following 8b's `folders.recent_clear`. They replace the `hotlist.*` IDs proposed in Decision 11.
6. **API version.** The API version is additive v2: `helm-api` 0.2.0 plus the schema snapshot. There is no separate version constant to bump.
7. **TUI.** The picker is `FavoritesPicker`. Order 9's "Record recent folders" Settings row is display-only. F5's own Settings rows (suggestion switch, include switches, exclusions, Clear) must be operable per the helm-tui delta. Whether the recent-folders row becomes operable is out of scope.
8. **Settings.** `[navigation]` rejects unknown fields, so the four keys are added to that struct in 6.1. Until then, older builds reject a `settings.toml` that contains them; this is consistent with Decision 6's additive-field policy.

## Gate result and amendments (user decision, 2026-11-04)


**Trace append amendment (task 12.4).** Trace writes append whole JSONL batches under an exclusive file lock and never truncate. At open and again under the append lock, the writer may inspect byte length, count newline bytes and compare only the last line with the exact limit marker. This read exists solely to enforce the file-wide 200,000-line / 64 MiB bounds and the single terminal marker; it never parses or uses visit records. A file at a bound or ending in the marker receives no further bytes. Sessions use Helm's opaque time/sequence/pid identity without reading trace records; the evaluator treats session numbers as keys and does not require numeric start order.

The scripted sweep (task 7.3; evaluator `folder-suggestions-replay-v1`, corpus `fnv1a64:64860e398ed0131a`, seed 20260929) gave these macro mean costs in keystrokes:

| H | F (decayed) | R (durable recency) | 8b (session-only) |
| --- | --- | --- | --- |
| 7 | 4.5258 | 4.8650 | 17.3694 |
| 14 | 4.5896 | 4.8650 | 17.3694 |
| 30 | 4.6584 | 4.8650 | 17.3694 |

- **H = 7 days is adopted**, by the pre-registered rule: lowest scripted F wins. It replaces 14 in Decision 2 and in the specs. A single visit now expires after 31 days (`7·log₂20 ≈ 30.25`), not 61. Ten decayed visits expire after about 54 days, not 107. Decision 3's "about two weeks" saturation note becomes about one week.
- **The scripted gate fails at every H.**
  - The overall ratio is F/R = 0.930 against the required 0.90.
  - At H = 14 and H = 30, `context-switch` also exceeds 1.05.
  - At H = 7 no family is worse than R.
- The overall verdict needs both the scripted and the trace gates to pass, so it is recorded as **`fail`**. The compiled default stays false, and suggestions ship opt-in.
- The `folder-suggestions-default-on` follow-up planned on 2026-11-03 is dropped, since a real trace cannot overturn a scripted fail. The trace tooling stays as a diagnostic.
- **Recorded for later** as a Forge finding, not part of this change. Durable memory, not frequency weighting, carries most of the gain: both durable policies are about 3.5× better than 8b's session-only recents. Two candidates for a future, separately reviewed change:
  - damping pass-through visits (the Open Question below);
  - shipping durable plain recency.

## Gate parameters settled before ranking code (coordinator, 2026-11-03)

Decisions 12 and 13 left six values unstated. They are fixed here, before any ranking code exists, and recorded in `folder-suggestions-gate.toml`. The choices reuse parameters already stated elsewhere, so they favour neither policy:

- `context-switch`: sets A and B have 8 folders each, the same size as steady-working-set, with the same Zipf 1.1 popularity and 20% one-off noise.
- `periodic`: the monthly folder is visited 3 times (as the weekly one is) on day 15 of each 30-day block, so on days 15 and 45.
- `exploration-bursts`: the 4 burst days are 12, 27, 41 and 55, roughly evenly spread with none on the first or last days.
- Trace final marker line: `{"v":1,"end":"limit"}`.

## Open Questions

- If the gate fails mainly because of traversal pollution, should suggestions (not session recents) discount pass-through visits, meaning a folder left for its own child within the same tab? This is deferred because it matters only in the failure branch, and it would be a separately reviewed amendment.
- Should macOS adopt DiskArbitration for exact removable detection later? This is deferrable: the heuristic only over-excludes.

## Verification

- **Core unit tests.** The decay identity (exponential sum), rounding, clock skew, the prune floor and 500 cap with the tie order, eligibility for each exclusion class, patterns (globstar, ancestor, case, linear-time adversarial input), and a zero-I/O guarantee (a counting FakeVfs or drive probe records no calls on visit or query).
- **Store tests.** Round trip, limits, corrupt and oversize input with backup, a newer version left untouched, a failed backup, and stale temp files. Interleaved two-handle writes, incarnation discard after Clear, Forget and disable, a busy lock, and deletion failure.
- **Query tests.** Section order and bounds, favorite deduplication, invoking-folder omission, filter paging, search ties, disabled mode identical to 8b's output, and Forget removing session recents.
- **CLI product loops.** These assert file contents and query state across fresh processes with `--today`, covering exclusion fixtures (drives fixture with network and removable roots), Forget, Clear, disable-delete, corruption, and two concurrent workspaces.
- **Gate.** The reproducibility test and the default-tie test.
- **Desktop.** Native acceptance of the section, filter, row menu, Settings, confirmation and diagnostics.
- **TUI.** A PTY loop with persisted-file assertions.
- **Performance.** Measured picker and search latency with 1,000 favorites, 500 suggestions and 200 recents against 8b's goals.
