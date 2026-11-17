## Context

See proposal.md and docs/reports/ux-audit-2026-11-17-handoff-phase2.md. Current confirmation repeats destination validation, clones/sorts paths, captures every marked Row before retaining only 4096, and encodes the durable request while holding the workspace lock. Execution planning is already deferred.

## Goals / Non-Goals

Targets on the audit host: F5 to usable Copy below 150 ms, valid Enter to dialog closed below 100 ms, and Preparing visible within 200 ms. Tests count work; only native evidence asserts timing. No transfer-engine throughput work is included; persistence changes are limited to compact durable intent.

## Decisions

1. Transfer identity ignores listing generation only. Source identity, enumeration epoch, tab, selection revision and cursor token remain fenced. Surviving IDs remain stable under ADR-0140. Raw native names are frozen without constructing presentation Rows or full paths under the workspace lock; the off-lock worker expands paths when necessary. Retaining names is necessary to preserve exact captured intent if a later watch removes a source.
2. Shared-folder validation has a fast path only when mount ownership and source/destination geometry prove it safe. Nested overlays, exact targets, recorded paths and uncertain aliases retain conservative checks. Work-count regressions cover native projections rather than only metadata calls.
3. A successful preview retains a workspace-owned, revision-fenced immutable request intent. Confirmation reuses it only with a scoped source and proven shared-folder geometry; recorded paths can change kind without a scope fence, and exact targets, nested routing and unproven cross-provider geometry keep fresh confirmation checks. Reuse checks the same destination/alias, current scope and mount revision, then consumes the prepared result once. Headless callers that confirm without preview still perform the preflight. Destination changes cannot reuse an old result. Engine planning still checks live storage; preview grants no overwrite authority.
4. Keep a scoped directory capture as shared native names, listed facts and `(EntryId, stamp)` pairs beside one parent. Read each chosen slot's native name, flags, size and stamp together without presentation columns. The engine's internal `TransferChildren` request shares those names through admission. A borrowed serializer encodes the compact intent without constructing a second path/string tree. The off-lock confirmation worker encodes that intent; confirmation durably writes those bytes before returning its job id; full-path expansion, scanning and plan journaling run after acceptance. Replying before any durable intent exists would silently lose accepted jobs on a crash and is rejected. Keep existing journals readable and preserve exact native-name encoding.
5. Bound reconciliation work at its input, retaining its existing 4096-source contract. Copy builds retained mark records directly, sharing the destination prefix and avoiding per-path maps. Move builds only the bounded paths plus a moved cursor outside the mark cap. Avoid cloning, indexing or traversing full path pairs merely to retain a bounded subset.
6. Native names are immutable values backed by shared `OsStr` storage. Cloning a listing name or path component increments ownership rather than copying its native bytes. Preserve value equality, ordering, hashing and exact non-Unicode round-tripping. This removes the remaining per-name string allocations when freezing a large choice, without retaining a mutable listing table as operation intent.
7. Persist the same shared-parent/native-leaf intent as a compact `TransferChildren` request. Declare journal format 7 lazily before the first such request in the same durable write; older readers refuse at the version boundary instead of treating it as a torn tail. Read all existing formats unchanged, retain ordinary Copy/Move shapes, validate leaves on replay, and preserve exact native overlays and compaction/history counts.
8. Reserve the compact journal buffer from native component lengths before encoding. Keep captured fact/identity Vec buffers behind shared ownership rather than copying them into new Arc slices; compute byte totals and directory presence in the same fenced read. Names remain shared with the accepted request. This avoids buffer growth and redundant large-array passes on the opening path.
9. Retain the proven preview and bounded reconciliation but reserve/encode queue admission only on the off-lock confirmation worker. Native runs still measured 139-178 ms opening when encoding ran during preview; the release-library boundary measured 32-35 ms preparation. Keeping that work at confirmation balances both budgets without repeating provider validation or blocking navigation behind a combined API. Desktop and TUI use a blocking-work hint distinct from the provider-probe hint. Repeated previews reserve no queue ids.
10. Opening a request changes no workspace state. Skip the desktop's generic post-command workspace/pane refresh while Copy/Move has only opened its request; accepted jobs retain their existing event-driven refresh. A native CDP work-count regression failed first on one Workspace query during opening. Traces showed that query and subsequent pane/selection updates competing with the validation result, even after the core work was bounded. Observe the isolated session's debounced save before timing a settled choice.

The first native measurement of an implementation that prepared full paths before Enter was 1139 ms to usable Copy, 118 ms Enter-to-close and 191 ms Enter-to-Preparing. A release-library harness isolated roughly 100 ms capture, 725 ms preview work and 80 ms reconciliation. This falsified the assumption that moving full-path encoding into preview alone would meet readiness; it motivated the shared-name request and borrowed encoding above.

The compact request then measured 224–248 ms readiness, 66–76 ms close and
98–153 ms Preparing. The same boundary harness isolated 63–75 ms capture,
70–83 ms preview and 19–42 ms reconciliation. A storage-sharing assertion failed
on native-name clones, motivating decision 6 rather than moving more incomplete
preparation behind an enabled button.

Shared names reduced capture to 37–49 ms, but native readiness still measured
214–256 ms. Isolated encoding took 69–83 ms. A release-library experiment that
encoded the shared parent once took 17–18 ms for the same 12.9 MB source array,
motivating an initial shared-prefix optimization. It was later replaced by
the compact-intent representation in decision 7.

The byte-compatible shared-prefix implementation reduced the release-library boundary to 27-31 ms capture, 35-40 ms preview and 16-19 ms reconciliation, but settled native readiness was still 193 ms. Its expanded intent still wrote 12.9 MB. Compact shared-parent persistence removes repeated path structure from both encoding and durable acceptance.

A combined capture/preview API was implemented and passed functional checks, then rejected before commit: awaiting provider preflight through `CoreCommandGateway.capture` would retain the frontend command queue during a slow syscall. Keep its cache-only capture acknowledgment and separate off-lock validation. The driver now waits for the exact palette command and each navigation key instead of assuming asynchronous setup has landed after a fixed delay.

Compact format 7 and direct fact capture measured 158 ms readiness on first use,
then 138 ms on a repeat; close and Preparing passed at 52-58 ms and 105-128 ms.
The first-use readiness miss led to decision 8, retaining that failed receipt.

## Risks / Trade-offs

- Cached observations can age while a dialog is open: selection/routing/alias fences remain, and live worker planning/execution enforce storage safety and report failures in the job.
- Request encoding is linear in chosen names: do it on the off-lock validation worker and measure the native target rather than claiming constant total work.
- Durable request sync still costs storage latency: retain the guarantee and measure the result. A format-7 queue requires the updated engine; there is no downgrade writer.
- Cross-provider and recorded transfer paths retain extra checks where folder evidence alone cannot prove safety.

## Migration Plan

The public API is unchanged. Upgrade a queue lazily to format 7 when accepting a compact intent; older builds then refuse that queue safely. Run focused core/ops/CLI checks, build frontend and Windows release binary, run the isolated existing app driver and record e2e.json. Archive and record the architectural decision after verification.
