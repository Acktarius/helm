## Context

See proposal.md for the measured failures. Native Windows baseline: 135,311 files / 725,668,381 bytes; CLI copy 205.596 s, Skip All 109.028 s, fresh single-thread robocopy 192.393 s. These are diagnostic single passes; acceptance uses contemporaneous alternating runs and reports minimum, median and range. Existing write-ahead starting tags, publication checks, recovery and ordered Undo remain mandatory.

## Goals / Non-Goals

Expose job-wide measurements without changing current-file truth; remove bounded per-item overhead while preserving recovery. No new runtime dependency, infrastructure, provider identity cache, conflict redesign, or Undo policy change.

## Decisions

1. Keep a bounded, time-spaced job sample ring (32 samples, at least 100ms apart, maximum age five seconds). Accumulate actual stream bytes across ordinary file boundaries; count settled streamed files separately for files/second. Never derive throughput from rename estimates or skipped bytes. Use a provider-owned process-local routing fingerprint, including nested route revisions, to fence measurement scopes; it never authorizes mutations. Reset the measurement interval after pause/conflict/process recovery or a changed scope, retain elapsed execution time, and expire stale readings on queries. Time spacing prevents rapid small files from evicting a whole qualifying interval.
2. Keep transferred bytes separate from resolved skipped work. Add an optional skipped-byte fact to progress, recover it from retained plans and skip records, and represent unavailable legacy retired facts as unknown. Present processed work using both only when known; actual throughput remains measured transfer only.
3. Batch only non-mutating confirmed skips, with fresh collision checks and bounded batches. Missing or unsuitable targets return to ordinary execution; cancellation and pause stop dispatch. Persist existing per-item finished records together before exposing the settled batch. A torn tail can at worst repeat a non-mutating collision check. Never coalesce Starting across an unbounded job or delay a load-bearing publication fence.
4. Buffer plan records in approximately 64KiB writes and flush before the existing plan commit/sync. Keep completed mutation checkpoints and their fences intact. Reuse job-owned workers across the existing 64-item batches and drain each batch before barriers. Small-copy byte tails settle with item completion, avoiding duplicate queue updates; pack retains its read/finalization boundary. Bind provider identity only when an actual Undo effect requires it, preserving every existing fence for proved mutations; irreversible outcomes retain their exact refusal reasons without repeated identity work.
5. Keep presentation in existing queue components. Small files show file counts unless a meaningful partial-byte reading exists; bytes/second, files/second and ETA come from engine facts. Skipped-only terminal outcomes are neutral and list skipped counts. TransferChildren reports its explicit parent; other source summaries remain bounded and are computed outside hot polling when common-parent scanning is needed.
6. Add a named CLI small-file benchmark using the existing fixture/benchmark infrastructure. Document the native reference and VM calibration; no timing assertions in unit tests. Unit regressions assert algorithmic work, bounded state, exact bytes and recovery.

## Risks / Trade-offs

- Batched skips can race with destination changes: recheck each candidate at execution and send uncertain/absent cases through the existing runner; never mutate in the shortcut.
- Buffering can hide journal errors: every existing durability boundary flushes and syncs before acknowledgement; errors stop execution.
- Optional legacy facts complicate totals: preserve unknown explicitly and use file counts when byte work cannot be reconstructed.
- Shared VM timings vary: alternate binaries/reference in the same session and report spread; do not calibrate to defective behavior.

## Migration Plan

Additive API fields require deliberate schema/binding updates and all CLI/desktop/TUI consumers. Existing journal records remain readable; skipped work is reconstructed only where evidence exists. Rollback uses the unchanged journal format and ignores additive presentation data.
