# 0149. Listing rows mark computed directory sizes

- **Status**: Accepted
- **Date**: 2026-11-20
- **Area**: helm-api / helm-core / helm-desktop / helm-tui
- **Related**: docs/ux-remediation-plan-2026-11-20.md (UX-04), openspec/specs/frontend-api, openspec/specs/selection-model

## Context

`Space` (`select.toggle_size`) selects a folder and computes its recursive
size. Core stored the total on the listing row and already knew it was a real
total (`ListingTable` keeps a per-entry `size_cached` flag that the selection
summary uses to count unknown sizes). The wire `Row` did not carry that flag,
so a directory's `size` could be either the provider's raw metadata (4096 on
ext4, an allocation size elsewhere) or a computed total. The desktop therefore
rendered every folder as `—`, and the TUI as `<DIR>`, even after the user asked
for the size.

## Decision

- `helm_api::Row` gains `dir_size_computed: bool` (`#[serde(default)]`). It is
  `true` only for a directory row whose `size` is a recursive total computed by
  `select.toggle_size`; `false` for files, the parent entry and uncomputed
  directories.
- Core derives it from the existing `size_cached` column; no new state.
- Frontends render a directory's size only when the flag is set: desktop
  `formatSize`, TUI `format_size`. `helm-cli` already prints the raw `size`
  field and gains the flag in its JSON output.
- Additive to API v2 / crate 0.2.0. An older core omits the field, which reads
  `false` — the same "unknown" the frontends showed before.

## Alternatives considered

- **`size: Option<u64>`** — rejected: a breaking change to every consumer of a
  field that is correct for every file row.
- **A three-state `DirSizeState` enum** — rejected: no consumer needs to tell
  "never computed" from "reverted"; a bool states the one fact frontends need.
- **Frontend heuristics (treat 4096 as an inode size)** — rejected: the
  frontend would invent a semantic the API declined to provide.

## Consequences

### Positive

- The Size column shows a computed folder size in the desktop and the TUI, and
  agrees with the footer's known-bytes total.

### Negative

- A computed total is still not permanent: a watch `Created`/`Modified` for
  the entry re-stats it and clears the flag (documented on `Row::size`).
  A `Modified` whose re-stat changes nothing the listing shows (same object,
  flags and mtime) keeps the total: on Windows the size walk itself makes the
  parent watcher report the folder as modified (UX-04 native check,
  2026-11-21).
