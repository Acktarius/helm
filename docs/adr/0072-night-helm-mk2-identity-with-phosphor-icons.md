# 0072. Night Helm Mk II with Phosphor icons is Helm's visual identity

- **Status**: Accepted
- **Date**: 2026-08-13
- **Related**: openspec/changes/archive/2026-08-13-v2-d-identity-exploration/, openspec/changes/archive/2026-08-24-v2-d-implement-identity/, design/identity/DECISION.md, ADR-0049 (theme data attribute before first render)
- **Amended by**: ADR-0099 (palette, row-icon colour, density grid)

## Context

V2-d requires one visual identity across both frontends before the V2 release
cut. The MVP shipped Night Helm as a palette only — no icon language, no
density modes, no motion character, and no light counterpart. A timeboxed
contest (three full-identity candidates on a replica of the V2-b shell, all
pre-validated against the shipped contrast CI gate) ended in a user pick on
first viewing.

## Decision

Helm's identity is **Night Helm Mk II**: the navy + brass signature palette
with a first-class navy-tinted light variant ("day watch"), three density
modes (compact 18 px / default 22 px / comfortable 26 px rows), and the
"Steady Helm" motion language (the existing 80/160/200 ms budget and
`--ease-out`, chrome only). Icons are **Phosphor, regular weight, adopted in
full** (MIT) — entries, providers, and UI glyphs; the hand-drawn set retires.
Tokens stay role-named; the theme system extends, it does not fork.
`design/identity/DECISION.md` is the binding contract for the implementation
change.

## Alternatives considered

- **Signal Mk II** (near-black + loud teal, built out to a full identity) —
  rejected by pick; the loudest option, weakest continuity with the shipped
  signature.
- **Ember** (warm graphite + copper, the genuinely new direction) — rejected
  by pick.
- **Open icon sets Lucide / Tabler** — rejected: 2 px-stroke outline sets go
  muddy at Helm's real 14 px row size; Phosphor's fills stay legible and its
  six weights give density modes room.
- **Hybrid icons (open set + hand-drawn provider glyphs)** — rejected in
  favor of one coherent set.

## Consequences

### Positive
- Every palette variant already passes the shipped contrast gate's math
  (verified before the pick), so implementation cannot fail CI on color.
- 9000+ Phosphor glyphs remove the "every new surface needs drawing time"
  tax the hand-drawn set imposed.

### Negative
- Filled icons carry more visual mass per row than the current 1.3 px
  strokes; density work must respect that.
- Retiring the hand-drawn set gives up some hand-made character (it remains
  in git history and `design/signature-theme/`).

### Neutral
- R9 real-GPU verification plan rides along: Intel mini-PC purchased at
  V2-c completion; AMD/NVIDIA via a beta-tester matrix during the V2-d soak.

## References

- Archive (exploration): openspec/changes/archive/2026-08-13-v2-d-identity-exploration/
- Archive (implementation): openspec/changes/archive/2026-08-24-v2-d-implement-identity/
- Contract: design/identity/DECISION.md
- Promoted spec: openspec/specs/visual-identity/spec.md
- Candidates and generator: design/identity/ (`node design/identity/build.mjs`)
