## Context

V2-d requires a timeboxed identity exploration before any implementation
(V2-PLAN §4, D7/D8). The precedent is `design/signature-theme/`: a `build.mjs`
generator rendering one shared shell template with per-variant palettes, plus an
`index.html` picker. That round compared palettes only and Night Helm won; it now
heads the shipped `tokens.css` night-helm block. V2-d widens the frame: each
candidate must also carry an icon language, density modes, and a motion language,
and the user is neutral on Night Helm — this is an open contest.

Current state that shapes the mockups:

- Desktop tokens are role-named OKLCH custom properties in
  `apps/helm-desktop/frontend/src/styles/tokens.css` (surface/border/text/entry/
  cursor/selection/accent/motion roles). Contrast is CI-gated per theme by
  `frontend/scripts/check-contrast.mjs` (≥4.5:1 body, ≥3:1 large/non-text).
- Motion budget: `--motion-fast/med/slow` = 80/160/200 ms, chrome only; the
  no-motion-on-rows gate (`check-row-motion.mjs`) is untouchable.
- Icons today: ~15 hand-drawn 16×16 inline SVGs (stroke 1.0–1.3), rows render them
  at `--row-icon: 14px`. The user leans toward adopting an open set.
- Density today: none; `--row-height: 22px` duplicated as a JS constant.
- The V2-b shell has grown chrome the signature-theme shell never showed: fn-bar,
  breadcrumb path bar, location strip, quick-filter bar, sortable column headers,
  queue strip, tabs.

## Goals / Non-Goals

**Goals:**

- Three full-identity candidates a user can compare side by side in a browser and
  pick from with confidence: palette (dark + light), icon set, three density modes,
  motion language — each demonstrated on a faithful replica of the *current* V2-b
  shell, not the 2026-08-02 one.
- An icon-set comparison (Lucide, Phosphor, Tabler, hybrid) rendered at the real
  sizes (14 px rows, 16 px chrome) so the "muddy at small sizes" question is
  answered by looking, not guessing.
- Every candidate palette machine-checked against the shipped contrast thresholds
  before it is presented — no candidate can win and then fail CI.
- A written decision record (identity pick, icon-set pick, R9 hardware plan) that
  the follow-up `v2-d-implement-identity` change treats as its input contract.

**Non-Goals:**

- No production code: nothing under `apps/` or `crates/` changes; no tokens.css or
  theme.rs edits; no icon vendoring into the app; no TUI mockups (terminal
  constraints are an implementation concern; candidates note their terminal
  fallback intent in prose only).
- No final density pixel values — the mockups demonstrate three plausible grids;
  exact values are decided during implementation against the virtualizer.
- No motion beyond the shipped budget; no row motion anywhere, including mockups.

## Decisions

**D1 — New `design/identity/` folder; `design/signature-theme/` stays frozen.**
signature-theme is the historical record of a completed pick (tokens.css cites it).
Mutating it would break that provenance. The new generator starts from its code but
lives separately. *Alternative rejected:* extending signature-theme in place.

**D2 — One generator, data-driven candidates.** `design/identity/build.mjs` renders
a single shared shell template (replicating today's chrome: tabs, breadcrumb bar,
location strip, column headers, quick filter, rows, fn-bar, status bar, queue
strip) from per-candidate data: a role-token map (dark + light), an icon-set
choice, density values, and motion parameters. Per candidate it emits a main shell
page, a density triptych, and a motion demo page; `index.html` is the picker.
*Alternative rejected:* hand-authored HTML per candidate — nine-plus pages that
drift apart and make the comparison unfair.

**D3 — Candidates: Night Helm evolved, Signal evolved, one new direction.** Two
strongest identities from the last round, each built out to a full identity, plus
one genuinely fresh palette family (not navy, not near-black-teal) so the contest
tests the space rather than reshuffling it. Exactly three (timebox, R7).

**D4 — Icon comparison is one global decision, made inside the shell.** The icon
set is orthogonal to the palette: a comparison page renders the same shell region
(rows + fn-bar + provider chips) in Lucide, Phosphor, Tabler, and a hybrid (open
set + the existing hand-drawn provider glyphs), at real sizes, in each candidate's
palette. The pick is recorded once, not per candidate. Icon SVGs are copied into
`design/identity/icons/<set>/` for the mockups only, with licenses recorded
(all three are MIT/ISC-family). *Alternative rejected:* per-candidate icon sets —
multiplies the decision and forks the eventual implementation.

**D5 — Contrast validation reuses the shipped math.** A small
`design/identity/check-candidates.mjs` adapts the OKLCH → WCAG pipeline from
`frontend/scripts/check-contrast.mjs` to the candidate token maps (same
thresholds, both dark and light variants). Run by `build.mjs`; a failing candidate
does not build. *Alternative rejected:* eyeballing — the last thing this slice
needs is a winner that can't merge.

**D6 — Motion demos stay inside the shipped budget.** Each candidate's motion page
demonstrates chrome-entrance, overlay open/close, and hover/focus transitions using
only the 80/160/200 ms tokens and `--ease-out`, with a `prefers-reduced-motion`
note. Candidates differentiate through easing character and what they choose to
animate, not through longer or row-level motion.

**D7 — Decision record lands in two places.** `design/identity/DECISION.md`
captures the pick (identity, icon set, rationale, R9 hardware plan: mini-PC for
Intel iGPU/X11/Wayland + beta-tester matrix for AMD/NVIDIA during soak) at pick
time; the ADR follows at archive per `docs/decisions.md` conventions. The follow-up
implementation change references DECISION.md as its contract.

## Risks / Trade-offs

- [Mockup shell drifts from the real app, making the pick misleading] → the shell
  template is built by copying the current `tokens.css` role names and the real
  chrome structure; row/icon/spacing values come from the shipped tokens.
- [Exploration swallows the slice (no designer, infinite taste loop)] → hard scope:
  three candidates, one comparison page, one revision round after first viewing;
  anything more requires a decision-log entry (R7 contract).
- [Open icon sets look muddy at 14 px] → the comparison page renders at exact real
  sizes and includes the hybrid option; if all three sets fail by eye, the recorded
  decision may be "keep hand-drawn, grow the set", which is a valid outcome.
- [Winning palette passes mockup contrast but fails the real CI gate] → D5 uses the
  same math and thresholds against the same role names, run on every build.
- [R9 hardware plan slips because no hardware exists yet] → the plan (not the
  hardware) is a required field of DECISION.md, with a purchase trigger tied to
  V2-c completion.

## Open Questions

- Which specific mini-PC / GPU coverage for R9 — recorded in DECISION.md at pick
  time; does not block the mockups.
- Exact compact/comfortable row heights — demonstrated as candidates (e.g. 18/22/26
  px) but finalized during implementation against the virtualizer.
