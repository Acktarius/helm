## Context

See proposal.md and docs/reports/ux-audit-2026-11-17-handoff-phase2.md. Current confirmation repeats destination validation, clones/sorts paths, captures every marked Row before retaining only 4096, and encodes the durable request while holding the workspace lock. Execution planning is already deferred.

## Goals / Non-Goals

Targets on the audit host: F5 to usable Copy below 150 ms, valid Enter to dialog closed below 100 ms, and Preparing visible within 200 ms. Tests count work; only native evidence asserts timing. No transfer-engine throughput or journal-format redesign is included.

## Decisions

1. Transfer identity ignores listing generation only. Source identity, enumeration epoch, tab, selection revision and cursor token remain fenced. Surviving IDs remain stable under ADR-0140. Raw native names are frozen without constructing presentation Rows or full paths under the workspace lock; the off-lock worker expands paths when necessary. Retaining names is necessary to preserve exact captured intent if a later watch removes a source.
2. Shared-folder validation has a fast path only when mount ownership and source/destination geometry prove it safe. Nested overlays, exact targets, recorded paths and uncertain aliases retain conservative checks. Work-count regressions cover native projections rather than only metadata calls.
3. A successful preview retains a workspace-owned, revision-fenced prepared submission. Confirmation reuses it only with a scoped source and proven shared-folder geometry; recorded paths can change kind without a scope fence, and exact targets, nested routing and unproven cross-provider geometry keep fresh confirmation checks. Reuse checks the same destination/alias, current scope and mount revision, then consumes the prepared result once. Headless callers that confirm without preview still perform the preflight. Destination changes cannot reuse an old result. Engine planning still checks live storage; preview grants no overwrite authority.
4. Keep a scoped directory capture as shared native names, listed facts and `(EntryId, stamp)` pairs beside one parent. The engine's internal `TransferChildren` request shares those names through admission. A borrowed serializer encodes exactly the existing Copy/Move journal representation without constructing a second path/string tree. Confirmation durably writes those bytes before returning its job id; full-path expansion, scanning and plan journaling run after acceptance. Replying before any durable intent exists would silently lose accepted jobs on a crash and is rejected. Keep the existing journal format/readers and exact native-name encoding.
5. Bound reconciliation work at its input, retaining its existing 4096-source contract. Build paths and Rows only for those retained identities, plus a moved cursor outside the mark cap. Avoid cloning, indexing or traversing full path pairs merely to retain a bounded subset.
6. Native names are immutable values backed by shared `OsStr` storage. Cloning a listing name or path component increments ownership rather than copying its native bytes. Preserve value equality, ordering, hashing and exact non-Unicode round-tripping. This removes the remaining per-name string allocations when freezing a large choice, without retaining a mutable listing table as operation intent.
7. For Unicode source children, encode the shared JSON parent prefix once and reuse it for every escaped leaf. Serde still encodes all value text, the destination and policies; native overlays retain the general borrowed encoder. Byte-for-byte comparisons guard the existing record shape, including root parents, quotes, control characters and Unicode. Gather the unordered chosen IDs in slot order to reduce scattered reads of the columnar listing.

The first native measurement of an implementation that prepared full paths before Enter was 1139 ms to usable Copy, 118 ms Enter-to-close and 191 ms Enter-to-Preparing. A release-library harness isolated roughly 100 ms capture, 725 ms preview work and 80 ms reconciliation. This falsified the assumption that moving full-path encoding into preview alone would meet readiness; it motivated the shared-name request and borrowed encoding above.

The compact request then measured 224–248 ms readiness, 66–76 ms close and
98–153 ms Preparing. The same boundary harness isolated 63–75 ms capture,
70–83 ms preview and 19–42 ms reconciliation. A storage-sharing assertion failed
on native-name clones, motivating decision 6 rather than moving more incomplete
preparation behind an enabled button.

Shared names reduced capture to 37–49 ms, but native readiness still measured
214–256 ms. Isolated encoding took 69–83 ms. A release-library experiment that
encoded the shared parent once took 17–18 ms for the same 12.9 MB source array,
motivating decision 7 without a journal-format migration.

## Risks / Trade-offs

- Cached observations can age while a dialog is open: selection/routing/alias fences remain, and live worker planning/execution enforce storage safety and report failures in the job.
- Request encoding is linear in chosen names: do it on the off-lock validation worker and measure the native target rather than claiming constant total work.
- Durable request sync still costs storage latency: retain the guarantee and measure the result.
- Cross-provider and recorded transfer paths retain extra checks where folder evidence alone cannot prove safety.

## Migration Plan

No public schema or journal-format migration. Run focused core/ops/CLI checks, build frontend and Windows release binary, run the isolated existing app driver and record e2e.json. Archive and record the architectural decision after verification.
