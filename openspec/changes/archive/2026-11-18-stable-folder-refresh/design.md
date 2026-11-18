## Context

The CLI reproduces the symptom, excluding a renderer-only delay. Native enumeration places folders at indices 127384-127389 and 135317. Manual `nav.refresh` currently creates a new empty listing; sorting can only place folders first after they arrive.

## Decisions

1. Keep the existing new-session refresh boundary: stale source identities, marks, cursor and prior-copy restore remain invalidated as before. Do not turn refresh into ordinary watch rescan or change its safety contracts.
2. After the existing route/local-directory preflight succeeds, cancel the superseded listing and move its table into the new session. Apply the same fresh view defaults as ordinary navigation. Moving avoids an O(n) table clone under the workspace lock.
3. Use the existing cancellable/deadline-aware enumeration pump. A refresh accumulates incoming batches in core without changing the visible table, reports read progress through the existing state, then reconciles one completed snapshot. Failed or incomplete reads keep the cached rows and expose their error.
4. Hold new-session watch application until the replacement read has settled, then consume the existing queued stream, including overflow rescan behavior. Normal navigation and all wire contracts remain unchanged.

## Risks

A replacement read temporarily holds cached and incoming data in core, as existing watch rescan does. Queries still return bounded windows. Cancellation must discard unpublished replacement data; a stale worker must never replace a newer session. Source identity must change even when cached numeric row ids survive. Missing-directory preflight must leave the previous session untouched.

## Verification

A gated FakeVfs listing makes folder disappearance deterministic before the fix. Cover replacement contents, failed reads, cancellation/repeated refresh, context invalidation and navigation defaults. Run scoped core/CLI checks and a read-only CLI product loop on all 135318 audited entries. Record native VM timing without wall-clock unit assertions; never modify the source or existing copy fixtures.
