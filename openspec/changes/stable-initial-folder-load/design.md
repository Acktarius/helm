## Context

See proposal.md for the symptom and user-selected behavior. Local directory enumeration order is not directories-first; the core sorts each landed batch. Manual refresh already retains its table until a replacement snapshot completes (ADR-0143). Frontends must continue to hold bounded windows and Find must continue streaming.

## Goals / Non-Goals

Make initial desktop presentation stable without buffering a second full listing in JavaScript or delaying backend streaming. Do not add a directory pre-scan or change provider enumeration order.

## Decisions

- Add optional `WindowResult.initial_read_count`. A number means a directory's first uncached enumeration is active; it counts landed entries before filtering/hidden-file rules. Omit it for terminal reads, cached complete refreshes, bare tables and Find. Older producers remain compatible.
- Reuse the existing spinner, centered state layout, theme tokens and polite status region. Show “Reading folder…” and a formatted count while holding content rows and virtual scroll height back. Keep the scroller mounted, and expose Cancel during initial reading. Reveal retained rows on failure/cancellation with their existing explicit state.
- Only a successfully completed listing (or an inherited completed cache) can back a cached refresh. Refreshing an unfinished initial read restarts initial reading instead of revealing its formerly hidden partial rows.
- Preserve CLI/TUI streaming rows. A frontend-only timer or inference from `total`, tab identity or `complete` would misidentify cached refreshes and filtered reads.

## Risks / Trade-offs

- Large initial reads delay file interaction until completion, the user's chosen trade-off for stable ordering. Back, pane switching and Cancel remain available.
- Failed/cancelled reads retain partial results with explicit terminal copy; they must not appear as empty success.
- The extra API fact must be snapshot-guarded and inherited through both session window paths. No per-entry frontend storage or extra directory scan is introduced.

## Migration Plan

This is an additive optional wire field. Regenerate the desktop API bindings from the schema snapshot. Existing consumers can ignore the field; desktop falls back to its existing behavior when absent.
