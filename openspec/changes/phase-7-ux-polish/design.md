# Design: phase-7-ux-polish

## Context

The desktop shell shipped Phase 2B-i with role-indirected design tokens and a
provisional palette; a committed OKLCH token system (dark default + light) has
since landed on this branch. What does not exist anywhere is a settings store:
the only persisted TOML is `connections.toml` (`crates/helm-core/src/connections.rs`)
and the embedded keymaps. `helm-platform` owns the `data_dir()` convention
(`crates/helm-platform/src/paths.rs`). The keymap and command registry are
already fully queryable over `helm-api` (`Query::Commands` returns
`CommandInfo { id, title, category, bindings }`), so the first-run intro needs
no new backend data.

Constraints that shape every decision below:

- **P2** — anything user-facing must be drivable via `helm-cli` headless.
- **P1** — the virtualized panel's scroll budget forbids animation on `.row`.
- **Snapshot gate** — `helm-api` enum changes are insta-guarded and must be
  regenerated deliberately in the same change.
- **Config contract** (AGENTS.md) — structured settings in typed data files
  owned by core; fail fast on malformed input; schema next to the loader.

## Goals / Non-Goals

**Goals:**

- A minimal, versioned, typed settings store in `helm-core` that later Phase-7
  config work extends additively.
- Theme selection (`system | dark | light | night-helm`) persisted in that
  store, applied before first render, switchable headless.
- The Night Helm signature theme shipped as a third `tokens.css` theme.
- A chrome-only motion pass with a written zero-row-motion rule.
- Designed empty states that distinguish empty / loading / failed.
- A first-run keymap intro rendered from live registry data, with persisted
  dismissal.

**Non-Goals:**

- Theme picker UI, keymap overlay files, editor/viewer settings (config-UI
  change).
- Reopening the intro (needs the command palette).
- Soak, packaging, docs, budget hardening (separate Phase-7 changes).
- Syncing settings across running instances (the desktop is the only client;
  it applies its own writes).

## Decisions

### D1 — Settings live in core, not the webview

A `settings.toml` at `data_dir()` written by `helm-core`, versus
`localStorage` in the webview. localStorage is cheaper today but fails P2
(not drivable headless), splits config into two homes, and the config-UI
phase would have to migrate it. The `connections.rs` pattern (typed TOML,
injectable path, atomic save) makes the core route nearly as cheap.

### D2 — One `UpdateSettings` command with optional fields

Versus per-field commands (`SetTheme`, `DismissFirstRun`, …) or a stringly
`SetSetting { key, value }`. One typed command with `Option` fields is
additive when the config UI lands (new field = new optional member, no new
variant), stays fully typed, and adds exactly one snapshot variant. The
stringly form was rejected: it smuggles the schema past the type system and
the snapshot gate.

### D3 — Version field + defaults-for-missing-fields load semantics

`version = 1` at the top level; unknown version or malformed TOML fails fast
with an actionable error; a *missing* file means defaults (first run is not
an error); *missing fields* take defaults so v2 fields are additive. This is
the config contract in AGENTS.md applied literally, and it is what makes the
later config UI a non-migration.

### D4 — `[data-theme]` attribute, applied before first render

`tokens.css` keeps `:root` dark as the default and the
`prefers-color-scheme: light` block for `system`; explicit choices map to
`:root[data-theme="dark" | "light" | "night-helm"]`. `main.tsx` queries
settings before mounting the app and sets the attribute on `<html>`;
`system` additionally subscribes to `matchMedia` changes. Explicit choice
beats media query because the attribute selector outranks the media-query
block in source order. Applying pre-render trades a negligible startup query
for zero theme flash.

### D5 — Night Helm palette from the approved mockup, contrast-verified

The mockup values in `design/signature-theme/build.mjs` (variant A) are the
starting point; every text/background pair is checked ≥4.5:1 (body) / ≥3:1
(large, non-text indicators) before landing in `tokens.css`. The mockup
directory stays in the repo as the record of the choice.

### D6 — Motion budget: chrome yes, rows never

Transitions (≤200ms, ease-out-expo) on: tab strip, queue strip
expand/collapse, conflict card and name-prompt entrance, progress-bar width,
empty-state entrance. Zero transitions/animations on `.row` or anything
inside the virtualized window — restated as a comment rule in `tokens.css`.
Everything degrades to instant under `prefers-reduced-motion`. The R9
acceptance run (`HELM_UI_AUTORUN=1`) is the verification instrument, not
wall-clock assertions in unit tests.

### D7 — Empty states as a CSS pattern, not a component framework

One class trio (`empty-state`, `empty-state__icon`, `empty-state__title` +
hint) reused by five surfaces. A shared Solid component was considered and
rejected: the five call sites have different data (one needs
`WindowResult.complete`, one is an ErrorBoundary fallback), and a
one-prop-per-site component is an abstraction looking for a single use.
Empty vs loading in the panel is decided by `complete && rows.isEmpty` —
the panel's own long-standing "indistinguishable" comment is resolved by
this, using data the wire already carries.

### D8 — Intro overlay: native `<dialog>`, live data, one dismissal path

`<dialog>` escapes the panel's stacking contexts for free and gives Esc
handling and focus semantics natively. Content is grouped `Query::Commands`
output — real bindings, so the intro can never drift from the keymap.
Dismissal (Esc, Enter, or the button) is the single path that sets
`first_run_seen`, via `UpdateSettings`.

## Risks / Trade-offs

- [Settings query adds a round trip to startup] → Bounded one-time query
  before mount; the workspace query already happens there, so the added
  latency is one local IPC call.
- [`data-theme` + media query interaction gets subtle (source order,
  `color-scheme` per theme)] → Covered by vitest cases for the
  attribute-mapping logic and by screenshot verification of all three themes.
- [Night Helm contrast drifts from mockup to real tokens] → D5's explicit
  contrast verification before landing; light theme is the reference for how
  a re-picked palette is checked in.
- [Motion regressions on the scroll path] → The rule is structural (no
  selectors targeting `.row` get transitions), and the acceptance run is
  re-executed in verify.
- [A second running Helm instance won't see settings changes] → Accepted:
  single-instance desktop today; noted as a deferred consideration for the
  config-UI change.

## Open Questions

None blocking. (Whether `ui.theme_cycle` gets a default binding is deferred
to the config-UI change, when a picker exists to advertise it.)
