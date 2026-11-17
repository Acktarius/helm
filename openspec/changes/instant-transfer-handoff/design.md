## Context

See proposal.md and docs/reports/ux-audit-2026-11-17-handoff-phase2.md. Current confirmation repeats destination validation, clones/sorts paths, captures every marked Row before retaining only 4096, and encodes the durable request while holding the workspace lock. Execution planning is already deferred.

## Goals / Non-Goals

Targets on the audit host: F5 to usable Copy below 150 ms, valid Enter to dialog closed below 100 ms, and Preparing visible within 200 ms. Tests count work; only native evidence asserts timing. No transfer-engine throughput or journal-format redesign is included.

## Decisions

1. Transfer identity ignores listing generation only. Source identity, enumeration epoch, tab, selection revision and cursor token remain fenced. Surviving IDs remain stable under ADR-0140. Raw native names are frozen without constructing presentation Rows or full paths under the workspace lock; the off-lock worker expands paths when necessary. Retaining names is necessary to preserve exact captured intent if a later watch removes a source.
2. Shared-folder validation has a fast path only when mount ownership and source/destination geometry prove it safe. Nested overlays, exact targets, recorded paths and uncertain aliases retain conservative checks. Work-count regressions cover native projections rather than only metadata calls.
3. A successful preview retains a workspace-owned, revision-fenced prepared submission. Confirmation checks the same destination/alias, current scope and mount revision, then consumes the prepared result once. Headless callers that confirm without preview still perform the preflight. Destination changes cannot reuse an old result. Engine planning still checks live storage; preview grants no overwrite authority.
4. Encode the accepted request off-lock before confirmation. Confirmation still durably writes that encoded request before returning its job id; only plan creation and plan journaling run after acceptance. Replying before any durable intent exists would silently lose accepted jobs on a crash and is rejected. Keep the existing journal format/readers and exact native-name encoding.
5. Bound reconciliation work at its input, retaining its existing 4096-source contract. Avoid cloning or indexing the full marked set merely to retain a bounded subset.

## Risks / Trade-offs

- Cached observations can age while a dialog is open: selection/routing/alias fences remain, and live worker planning/execution enforce storage safety and report failures in the job.
- Request encoding is linear in chosen names: do it on the off-lock validation worker and measure the native target rather than claiming constant total work.
- Durable request sync still costs storage latency: retain the guarantee and measure the result.
- Cross-provider and recorded transfer paths retain extra checks where folder evidence alone cannot prove safety.

## Migration Plan

No public schema or journal-format migration. Run focused core/ops/CLI checks, build frontend and Windows release binary, run the isolated existing app driver and record e2e.json. Archive and record the architectural decision after verification.
