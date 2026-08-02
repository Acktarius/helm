## Context

`ListingSession` streams batches on a worker and `query_window` does not wait on I/O, but `open`/`open_with_watch` call `provider.list` on the caller thread before spawn. Hung network mounts block there. No slow/first-batch/hard-abort policy exists. FakeVfs can delay ops via injected clock for writes; list-hang coverage may need extension.

## Goals / Non-Goals

**Goals:** Non-blocking open; slow signal; first-batch and hard deadlines; typed timeout; clock-based tests; partial rows kept on mid-stream abort.

**Non-Goals:** SFTP/SMB; wall-clock CI gates; UI chrome.

## Decisions

1. **Deadlines in ListingSession** — provider-agnostic; applies to Local network mounts and future remotes.
2. **Initial `list` off the open caller** — spawn worker first (or with a handshake) so `open` returns after spawn; `list` + stream pull happen on the worker under the same policy. Immediate NotFound still surfaces as session Failed (or open returns error if handshake fails fast — prefer: open always returns Ok quickly; errors land async as Failed phase, unless list fails before any wait and we choose sync fail for NotFound — **prefer async Failed for hangability**, with optional fast-path sync for instant errors if cheap without blocking).
   - Practical split: worker calls `list`; if Err before any sleep, record error and complete Failed; open returns Ok with session handle immediately after spawn.
3. **Policy defaults:** `slow_after ≈ 50ms`, `first_batch_by ≈ 200ms`, `hard_deadline` longer (e.g. 30s) — configurable; CI uses TestClock.
4. **Partial rows on hard abort** — keep landed rows; phase Failed.
5. **Prove with TestClock + FakeVfs delay/hang** — never assert host wall-clock in unit/CI.

## Risks / Trade-offs

- [Risk] Async open changes “open returns Err on NotFound” sync contract → Mitigation: document Failed phase / error log; or handshake with short try — hang must never block open.
- [Risk] Breaking callers that wait on open Err → Mitigation: audit call sites; update tests.
- [Risk] Timer granularity vs batching → Mitigation: check clock at wait boundaries.

## Migration Plan

- Behavioral change for open error timing; update core/CLI tests in same change.

## Open Questions

None for this slice.
