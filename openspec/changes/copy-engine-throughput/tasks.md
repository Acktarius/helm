## 1. Baseline and per-file durability cost

- [x] 1.1 Turn the throwaway `crates/helm-ops/tests/zz_throughput.rs` into a kept, `#[ignore]`d measurement (`tests/throughput_probe.rs`: engine with/without journal vs `std::fs::copy` ×1/×8, N and root from env) and record the Windows and Linux baseline numbers in the session's verify evidence; verify it runs with `cargo test --release -p helm-ops --test throughput_probe -- --ignored --nocapture`.
- [x] 1.2 Remove the data fsync before publish in `LocalProvider` streaming `publish` (`local_write.rs`) and in `segmented_std_copy` (`local_fast_copy.rs`), keeping flush-then-rename; verify the `vfs-write` conformance suite and `local-provider` tests pass and record provider-level and engine-level before/after numbers (KF3: provider streaming 1.58×, Windows fast copy 1.32×; engine-level gain within host noise — the remaining per-file engine cost is addressed by groups 2–5).
- [x] 1.3 Create the blake3 proof hasher in the streaming write handle only when the caller requests a proof, via `WriteOptions::require_proof`, requested by the runner wherever the streamed proof feeds undo (KF2); verify proofs are still produced where requested (existing undo-proof tests) and a test asserts no proof is computed when none is requested.

## 2. No-replace publish in the VFS

- [x] 2.1 Add `no_replace` to `WriteOptions` and to fast-copy options (default `false`, today's replacing publish) returning the existing `VfsError::AlreadyExists` when no-replace was requested and the destination is occupied; implement no-replace publish in FakeVfs and the archive writers; add conformance cases (occupant created mid-write is reported and untouched, staged artefact removed, default publish still replaces atomically); verify the conformance suite passes for every registered provider.
- [x] 2.2 Implement no-replace rename in `LocalProvider` — Windows `MoveFileExW` without `MOVEFILE_REPLACE_EXISTING`, Linux `renameat2(RENAME_NOREPLACE)` with `link`+`unlink` fallback, macOS `renamex_np(RENAME_EXCL)` — for streaming and fast-copy publish; verify the conformance cases pass on the local provider (including hostile names and long Windows paths).
- [x] 2.3 Implement the same outcome in `SftpProvider` (exclusive rename where the server supports it, otherwise check-then-rename with the window documented) and register the cases in its conformance harness; verify the SFTP fixture tests pass.
- [x] 2.4 Audit every write/fast-copy caller (runner overwrite path, undo restore/backup paths, multi-rename, create-file, archive rewrites, CLI, mount layer) and confirm each keeps the replacing default deliberately or opts into `no_replace`; verify `cargo test -p helm-vfs -p helm-ops -p helm-core` shows no new failures versus the recorded Windows-baseline failure list.

## 3. Windows native copy and publish-time collisions

- [x] 3.1 Replace the Windows fast-copy stub with `CopyFileExW` into the staged artefact (`windows` crate added to `helm-vfs` for `cfg(windows)`), progress routine forwarding bytes to the segment callback and returning cancel when it answers false; verify on Windows that a cancelled copy returns `Interrupted` and leaves no staging file, that the mechanism is reported, and that the probe shows the Windows engine path improved over task 1.2.
- [x] 3.2 In the runner, skip the pre-copy occupant check for copy items whose plan records no collision and copy with `no_replace: true`; on `AlreadyExists` at publish read the occupant's metadata and apply the conflict policy (Fail → failure naming the collision, Skip → skipped, Ask → park and re-run on resolution, Overwrite → re-run with `no_replace: false`); items with a scan-known collision keep today's path; verify with tests per policy where the destination is created after planning.
- [x] 3.3 Record the group 1–3 throughput on Windows and Linux with the probe in verify evidence and confirm the large-file soak ratio does not regress versus master on the same host (`cargo run --release -p helm-cli --features dev-fixtures -- soak copy-tree --profile smoke --check`; Windows never met the 0.95 budget — master 0.35-0.44, now 0.79-0.99, finding F6; the Linux gate runs at verify).

## 4. Journal group commit

- [x] 4.1 Add the `StartedBatch { items: [(index, target, tag)] }` record (one `append`) and switch replay to index-keyed state: in-flight map, finished set above the cursor, cursor = lowest unfinished index; verify with a golden older-journal test (identical reconstruction), an out-of-order completion test (5 and 7 done, 6 not → resume runs 6 then 8) and a batch round-trip test.
- [x] 4.2 Make recovered jobs skip finished indices and make engine open discard every in-flight tag of a batch; verify with engine-level tests that no finished item is re-executed and every in-flight staging artefact is removed.
- [x] 4.3 Amend ADR-0021 (staging-tag durability per batch, index-keyed checkpoints) and update `docs/adr` index / decisions doc; verify the ADR links resolve.

## 5. Parallel batch executor

- [x] 5.1 Add `VfsProvider::parallel_items` (default 1), `LocalProvider` 8, `MountedProvider` minimum of the mounts involved, FakeVfs configurable (default 1); add the concurrent-writes-to-one-directory conformance case; verify it passes for providers reporting width > 1.
- [x] 5.2 Add the batch step to `run_job`: maximal run of eligible items (copy ≤ 16 MiB with no scan-known collision and parent not created inside the batch; file delete), capped at 64 and the provider width, one `StartedBatch`, scoped workers, per-completion checkpoint (counters, index-addressed file-outcome rows, undo facts tagged with index, `Finished`); verify a parallel copy of a tree equals the width-1 result (tree, totals, outcomes, receipt) and directory-create / directory-remove barriers hold.
- [x] 5.3 Implement the stop rules mid-batch — pause, cancel, park on conflict, Stop-policy failure halt dispatch and let running items settle; a parked item re-runs serially after resolution; verify with one test per rule.
- [x] 5.4 Sort undo effects by item index when the receipt is armed and keep observation truthful (`current_item` = most recently started; timing samples bounded); verify undo of a parallel tree copy reverses leaf-first and all existing observation tests pass with width 1.

## 6. Source-side event throttle

- [x] 6.1 Throttle job events per job to at most one per 50 ms of the engine clock, coalescing dirty state, emitting state changes and terminal outcomes immediately and flushing a dirty job at its next checkpoint or settle; verify with the stepped test clock that emission is reproducible at width 1, that hundreds of completions in one interval yield one notification, and that the last emitted progress equals the final counts.

## 6b. Windows publish path (F9 profile)

- [x] 6b.1 Windows local publish stats only on the error path (R1): no pre-copy `metadata`/directory checks in `fast_copy_local` / `publish_staged` / `StagedFile::publish` / `write` when the no-replace rename and `CopyFileExW`/open already refuse those cases — stat afterwards only to type the error; keep the replacing-publish (overwrite) checks; verify the vfs-write conformance and local no-replace/fault tests still pass and the F9 provider probe (`local_publish_steps`) shows the stat cost gone.
- [x] 6b.2 Small local files use the streaming read+write path instead of `CopyFileExW` on Windows (R2), size cut-over chosen by measurement with the F9 probe and recorded in a named constant; `CopyFileExW` stays for large files and network paths; verify with a test that a small file takes the streaming path and a large one the native path, and record the engine throughput (throughput probe) before/after.
- [x] 6b.3 Re-measure `LOCAL_PARALLEL_ITEMS` on Windows after 6b.1–6b.2 with the F9 probe (widths 2/4/8) and set the best value (per-platform constant if Linux differs; R4); verify the local-provider width test still asserts > 1 and record the numbers.

## 7. Crash safety, gates and records

- [ ] 7.1 Extend `crates/helm-ops/tests/crash.rs` with kill points inside a parallel batch (after `StartedBatch`; after k of n completions) asserting no orphan, no completed item redone, none skipped, and the uninterrupted final state; verify the crash suite passes.
- [ ] 7.2 Gate `copy-tree-whole-forest-throughput-ratio` at `AtLeast 0.8` in `soak copy-tree`, update report output and `docs/soak.md` budgets; verify the gate-logic unit tests (below budget fails naming the ratio, at budget passes) and a smoke run on Windows and Linux.
- [ ] 7.3 Add a `windows-latest` leg to `.github/workflows/soak.yml` running the smoke profile and uploading its own report; verify the workflow file parses (`actionlint` or the repo's workflow check) and names both legs.
- [ ] 7.4 Write the ADR "no per-file data fsync; atomic publish is the guarantee" and file findings for cross-platform timestamp preservation and the follow-up changes (batched trash, recursive no-undo delete, compact submission); verify `forge finding list` shows them.

## 8. Product loop

- [ ] 8.1 Wiring check: confirm the desktop, CLI and TUI engines are built over providers whose `parallel_items` resolves above one for local-to-local copies (mounted provider path) and that no entry point constructs a width-1 wrapper by accident; verify with an integration test through the `helm-core` workspace dispatch (`file.copy` of a local tree) that the job runs batches.
- [ ] 8.2 Product-loop acceptance: write `scripts/e2e/copy_engine_loop.py` with modes `copy` (generate N small files, `helm-cli copy --queue --wait`, assert membership + hash sample, print files/s), `control` (pause, resume, cancel mid-run via `helm-cli queue`, assert latency and no orphans), `kill-recover` (kill the CLI mid-batch, `queue recover --resume`, assert no orphan / none redone / none missing) and `delete` (`helm-cli delete --recursive --yes`, assert nothing remains); verify with a green `forge e2e run` on Windows and Linux, then delete the throwaway probe remnants.
