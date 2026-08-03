# Proposal: mvp-ci-hygiene

## Why

Two CI steps that are supposed to be hard gates have been red on master:
frontend `npm test` (finding F26) and `cargo fmt --check` (finding F28).
While they stay red, contrast/row-motion checks never run (npm is a `&&`
chain) and format drift is invisible. Closing MVP requires honest CI before
Phase 2B-ii and the rest of the ship work.

## What Changes

- Move the desktop shell's post-execute refresh classifier
  (`isCursorOrSelectionOnly`) out of `frontend/src/keys/` into
  `frontend/src/` so the key-layer purity guard no longer false-fails on a
  non-keymap helper that names `cursor.` / `select.` prefixes.
- Update the single import in `main.tsx`; keep the chord "contains no
  command ids" test unchanged.
- Run `cargo fmt` on the eight already-unformatted Rust files so
  `cargo fmt --check` is green (no behavior change).

## Capabilities

### New Capabilities

_(none)_

### Modified Capabilities

- `desktop-shell`: clarify that cursor/selection-only refresh classification
  belongs to the shell refresh path and MUST NOT live in the key-forwarding
  module (so the key-layer purity guard stays meaningful).

## Impact

- `apps/helm-desktop/frontend/src/keys/refreshClass.ts` (+ test) →
  `apps/helm-desktop/frontend/src/refreshClass.ts` (+ test)
- `apps/helm-desktop/frontend/src/main.tsx` import path
- Formatting-only touch of the eight Rust files listed in finding F28
- No `helm-api` / core / CLI contract changes
- Forge findings F26 and F28 resolved after green evidence

No ADR — non-architectural change
