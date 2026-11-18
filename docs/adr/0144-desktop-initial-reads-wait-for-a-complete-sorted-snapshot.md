# 0144. Desktop initial reads wait for a complete sorted snapshot

- **Status**: Accepted
- **Date**: 2026-11-18
- **Area**: Desktop presentation / listing API
- **Related**: ADR-0002; ADR-0143; `openspec/changes/archive/2026-11-18-stable-initial-folder-load/`

## Context

Windows can enumerate most files before a directory's subfolders. Incremental
directories-first sorting therefore moves visible rows as folders arrive. A
first read has no completed snapshot to preserve. The user chose a reading
message and count followed by one complete sorted desktop list, accepting the
delay in initial file interaction.

## Decision

Keep bounded partial results available in core and expose explicit initial-read
progress independently of filtering. Let the desktop hold content rows and
virtual scroll extent back until the initial enumeration reaches a terminal
state. Show a live count, retain slow/stalled explanations, and keep navigation
and cancellation usable. Do not allow file/selection actions to target hidden
rows. Reveal the completed sorted window, or retained partial rows with explicit
failure/cancellation state.

Preserve streaming behavior for CLI, TUI and Find. Keep ADR-0143's completed
cached refresh presentation. Qualify refresh cache eligibility: only a successful
complete snapshot, including one inherited by a later refresh, can back that
cache. Retrying an unfinished first read remains an initial read.

## Alternatives considered

- **Show folders progressively and hold files back**: supports earlier folder
  entry but still allows partial-list changes; the user chose complete reveal.
- **Hide partial rows in core**: changes headless streaming semantics and delays
  other consumers unnecessarily.
- **Infer initial state in the frontend**: completion alone cannot distinguish
  initial reading from a refresh backed by a complete cache.
- **Scan directories separately**: adds traversal work without a general
  guarantee that the filesystem can return the first directory immediately.

## Consequences

### Positive

- Folders lead the first visible desktop list without pushing visible files down.
- Progress, cancellation, errors and a way out remain explicit.
- Frontends still hold bounded windows; no second JavaScript listing is stored.

### Negative

- Desktop file interaction waits for an initial read to finish or be stopped.
- Consumers must distinguish initial progress from incomplete cached refreshes.

### Neutral

- The optional additive API field remains compatible with legacy wire windows.
- Directory-scan speed and provider enumeration order are unchanged.

## References

- Archive: `openspec/changes/archive/2026-11-18-stable-initial-folder-load/`
- Evidence: [initial folder loading](../reports/initial-folder-load-2026-11-18/README.md)
- Contracts: `openspec/specs/file-panel/`, `frontend-api/`, `listing-engine/`
