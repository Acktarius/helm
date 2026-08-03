## Context

CI Format (`cargo fmt --check`) and Frontend tests (`npm test`) are red on
the merge-base / this branch for independent reasons:

1. **F26** — `keys/chord.test.ts` scans every non-test `.ts` file under
   `keys/` and forbids command-namespace string literals (`"cursor."`,
   `"select."`, …). `keys/refreshClass.ts` is not a keymap: it classifies
   already-executed command ids so `main.tsx` can skip a full Workspace
   reload. Placing it under `keys/` makes the purity guard fail.
2. **F28** — eight Rust files differ from `rustfmt` output; none of the
   hunks are intentional style experiments.

Brainstorm locked: move the helper out of `keys/`; run `cargo fmt`; do not
soften the guard or invent a core API.

## Goals / Non-Goals

**Goals:**

- Frontend `npm test` green with the chord purity guard unchanged.
- `cargo fmt --check` green at repo root.
- Spec delta: refresh classification is part of the shell refresh path, not
  the key-forwarding module.
- Resolve Forge findings F26 and F28 with evidence.

**Non-Goals:**

- Broader CI audit; Config UI; 2B-ii; core-owned command classification;
  changing refresh semantics; reformatting unrelated to F28.

## Decisions

1. **Destination path:** `apps/helm-desktop/frontend/src/refreshClass.ts`
   (+ colocated `refreshClass.test.ts`). Same level as `main.tsx`, which is
   the only production caller. Not under `panel/` (not a panel component)
   and not under `keys/` (not chord resolution).
2. **Keep the chord guard as-is** — the false positive is location, not an
   over-strict test.
3. **F28 = `cargo fmt` only** — no Clippy or logic edits in those files.
4. **Spine / e2e:** `notApplicable` — hygiene; no new product capability.

## Risks / Trade-offs

- [Risk] Future shell helpers that mention command namespaces land back under
  `keys/` → Mitigation: ADDED desktop-shell requirement + this move as the
  pattern; chord test remains the tripwire.
- [Risk] Import path miss leaves a stale `keys/refreshClass.ts` → Mitigation:
  delete the old files in the same task; `npm test` fails if duplicate or
  wrong import.
- [Trade-off] Core-owned classification deferred — correct long-term, out of
  scope for this slice.
