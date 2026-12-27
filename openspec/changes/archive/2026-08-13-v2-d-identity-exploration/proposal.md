## Why

V2-d ([V2-PLAN §4](../../../../docs/V2-PLAN.md)) opens with a timeboxed visual-identity
exploration: full-identity candidates, user pick, then implementation on both
frontends. The last exploration (`design/signature-theme/`) compared palettes only;
V2-d requires each candidate to also carry an icon language, density modes, and a
motion language (D7). Running the exploration now — as pure `design/` mockups and
decision docs — lets it proceed alongside the remaining V2-c work without touching
production code, so the implementation change can start the moment V2-c closes.

## What Changes

- New `design/identity/` exploration: a shared mockup generator (extending the
  `design/signature-theme/build.mjs` approach) that renders the current desktop shell
  with three **full-identity candidates**:
  - **Night Helm evolved** — the shipped signature palette, given the icon language,
    density behavior, and motion feel it never had (D8: it competes, it is not the
    incumbent).
  - **Signal evolved** — the near-black + loud-teal runner-up from the signature-theme
    round, built out to a full identity.
  - **One new direction** — a genuinely fresh third candidate, not a remix of the
    other two.
- Each candidate mockup demonstrates: palette (all role tokens, dark + light
  variants), icon-set rendering, **three density modes** (compact / default /
  comfortable row grids), and a **motion language demo** (chrome-only, within the
  existing 80/160/200 ms budget; rows never move).
- Open icon-set comparison rendered inside the mockups at the real 14 px row-icon
  size: **Lucide vs. Phosphor vs. Tabler**, including a "hybrid" option (open set +
  a few hand-drawn signature glyphs for providers). Licensing checked and recorded.
- A contrast check for every candidate palette reusing the same OKLCH → WCAG math as
  `apps/helm-desktop/frontend/scripts/check-contrast.mjs`, so no candidate that can't
  pass the shipped CI gate reaches the pick.
- **User pick + decision record**: the chosen identity, the chosen icon set, and the
  R9 real-GPU hardware plan (mini-PC purchase + beta-tester matrix) written down as
  the input contract for the follow-up `v2-d-implement-identity` change.
- **No production code.** Nothing under `apps/` or `crates/` changes. Mockups, a
  generator script under `design/`, and docs only.

## Capabilities

### New Capabilities

- `visual-identity`: the V2-d identity decision and its artifacts — candidate
  mockups, the comparison method (icon size, density, motion, contrast), and the
  recorded pick that downstream implementation changes must honor.

### Modified Capabilities

<!-- none — no production requirement changes; desktop-theming, helm-tui, etc. are
     only touched by the later v2-d-implement-identity change -->

## Impact

- **Added:** `design/identity/` (generator + candidate HTML mockups + index picker),
  a decision record (ADR per `docs/decisions.md` conventions once the pick lands).
- **Untouched:** all production code (`apps/`, `crates/`), CI gates, existing themes.
  `design/signature-theme/` stays as historical precedent.
- **Dependencies:** none at runtime; icon sets are compared from their published SVGs
  (MIT/ISC licenses recorded in the exploration).
- **Sequencing:** runs alongside V2-c; the follow-up implementation change is blocked
  on both this pick and V2-c completion.

## Decision record

This change is recorded as ADR-0072 (docs/adr/0072-night-helm-mk2-identity-with-phosphor-icons.md).
