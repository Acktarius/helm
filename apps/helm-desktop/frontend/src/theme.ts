/**
 * Persisted theme → the `data-theme` attribute the shell sets on `<html>`.
 *
 * `"system"` (and anything the settings schema does not recognize) maps to
 * `null` — no attribute — which is what lets `tokens.css`'s
 * `@media (prefers-color-scheme: …)` block keep driving the theme from the
 * OS. An explicit `"dark" | "light" | "night-helm"` passes through and
 * `tokens.css` gives the `[data-theme="…"]` selectors higher specificity
 * than the media query, so an explicit theme wins regardless of what the OS
 * reports.
 *
 * Kept as a pure mapping (no DOM access) so it is unit-testable without a
 * browser environment — see `../vite.config.ts`'s `test.environment: "node"`
 * comment. `applyTheme` below is the thin DOM-touching wrapper; it is not
 * itself unit-tested for the same reason.
 */
import type { DensityChoice, ThemeChoice } from "./generated/api";

/** Every theme id besides `"system"` — the wire union minus the one value
 *  that means "no explicit theme", derived so this can never drift from
 *  `ThemeChoice` by hand. */
export type ExplicitTheme = Exclude<ThemeChoice, "system">;

/**
 * Source of truth for which non-`"system"` themes exist, keyed so a theme
 * core adds to `ThemeChoice` (the generated wire union) is a **compile
 * error here** rather than a picker that silently omits it: `Record` demands
 * exactly one key per `ExplicitTheme` variant, so a 4th theme with no entry
 * below fails to typecheck.
 */
const EXPLICIT_THEME_MEMBERSHIP: Record<ExplicitTheme, true> = {
  dark: true,
  light: true,
  "night-helm": true,
};

/** Exported so the Appearance section's picker (`overlays/appearance.ts`)
 *  derives its option list from this set rather than retyping it — and, now
 *  that it is typed as `Set<ExplicitTheme>` rather than `Set<string>`, does
 *  so without an `as ThemeChoice` cast. Iteration order matches
 *  `EXPLICIT_THEME_MEMBERSHIP`'s key order above (string keys preserve
 *  insertion order). */
export const EXPLICIT_THEMES: Set<ExplicitTheme> = new Set(
  Object.keys(EXPLICIT_THEME_MEMBERSHIP) as ExplicitTheme[],
);

/** The attribute value to set, or `null` to remove it (system mode). Derived
 *  from `ExplicitTheme` rather than hand-typed, so a theme added to
 *  `ThemeChoice` cannot silently drift out of sync with this union too —
 *  the same derivation `EXPLICIT_THEMES` above already applies. */
export type ThemeAttribute = ExplicitTheme | null;

/**
 * Map a theme string as it arrives from `Query::Settings` /
 * `Command::UpdateSettings` to the `data-theme` attribute value.
 */
export function themeAttribute(theme: string): ThemeAttribute {
  if (theme === "system") {
    return null;
  }
  // Widen to `ReadonlySet<string>` for the lookup only — `theme` here is an
  // arbitrary string (from the wire or a hand-edited settings.toml), not
  // already known to be an `ExplicitTheme`; that's exactly the case this
  // membership check exists to test.
  if ((EXPLICIT_THEMES as ReadonlySet<string>).has(theme)) {
    return theme as ThemeAttribute;
  }
  // A theme string outside the schema's set should never reach the shell —
  // core validates `ui.theme` on write (`settings.rs`) — but a bridge or
  // future-schema mismatch must degrade to system rather than throw and
  // block the app from mounting.
  console.warn(`helm: unrecognized theme "${theme}", falling back to system`);
  return null;
}

/**
 * Set (or clear) `data-theme` on the root element for the given persisted
 * theme. Called once at boot (before first render) and again whenever a
 * settings command changes `ui.theme` while the shell is running.
 */
export function applyTheme(theme: string): void {
  const attr = themeAttribute(theme);
  if (attr === null) {
    document.documentElement.removeAttribute("data-theme");
  } else {
    document.documentElement.setAttribute("data-theme", attr);
  }
}

/** Every density id besides `"default"` — the wire union minus the value
 *  that means "no explicit density", derived so this can never drift from
 *  `DensityChoice` by hand (same pattern as `ExplicitTheme` above). */
export type ExplicitDensity = Exclude<DensityChoice, "default">;

/**
 * Source of truth for which non-`"default"` densities exist — a density core
 * adds to `DensityChoice` is a compile error here rather than a picker that
 * silently omits it, exactly like `EXPLICIT_THEME_MEMBERSHIP`.
 */
const EXPLICIT_DENSITY_MEMBERSHIP: Record<ExplicitDensity, true> = {
  compact: true,
  comfortable: true,
};

/** Exported for the Appearance section's density picker, like
 *  `EXPLICIT_THEMES` above. */
export const EXPLICIT_DENSITIES: Set<ExplicitDensity> = new Set(
  Object.keys(EXPLICIT_DENSITY_MEMBERSHIP) as ExplicitDensity[],
);

/** The `data-density` attribute value to set, or `null` to remove it
 *  (default density — the shipped 22px grid needs no attribute). */
export type DensityAttribute = ExplicitDensity | null;

/**
 * Map a density string as it arrives from `Query::Settings` /
 * `Command::UpdateSettings` to the `data-density` attribute value.
 */
export function densityAttribute(density: string): DensityAttribute {
  if (density === "default") {
    return null;
  }
  if ((EXPLICIT_DENSITIES as ReadonlySet<string>).has(density)) {
    return density as DensityAttribute;
  }
  // Same degradation rule as `themeAttribute`: an out-of-schema value must
  // fall back to the default grid rather than throw before mount.
  console.warn(`helm: unrecognized density "${density}", falling back to default`);
  return null;
}

/**
 * Set (or clear) `data-density` on the root element. `tokens.css` re-picks
 * `--row-height`/`--row-icon` per density; the virtualized panel re-reads the
 * token when this attribute changes. Called at boot next to `applyTheme` and
 * whenever a settings command changes `ui.density` while running.
 */
export function applyDensity(density: string): void {
  const attr = densityAttribute(density);
  if (attr === null) {
    document.documentElement.removeAttribute("data-density");
  } else {
    document.documentElement.setAttribute("data-density", attr);
  }
}

/**
 * Did `HELM_UI_AUTORUN=theme-cycle` actually flip the resolved theme?
 *
 * F23 / route 2 (Part B): the autorun reads `data-theme` before dispatching
 * `execute("ui.theme_cycle")`, re-applies the persisted theme (a real
 * `Query::Settings` round trip, same call a bound key's handler makes), reads
 * `data-theme` again, and hands both raw strings here. `!==` is deliberately
 * the whole rule — this function does not know or assert core's cycle order
 * (system → dark → light → night-helm → system, `settings.rs`); duplicating
 * that here would drift the moment the cycle changes. What it must catch is
 * the no-op case: a dispatch that silently failed, or a re-apply that never
 * ran, both leave `before === after`, which reads as failure here exactly as
 * it would against a stubbed handler.
 */
export function themeCycleAutorunSucceeded(
  before: string | null,
  after: string | null,
): boolean {
  return before !== after;
}
