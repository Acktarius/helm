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
const EXPLICIT_THEMES = new Set(["dark", "light", "night-helm"]);

/** The attribute value to set, or `null` to remove it (system mode). */
export type ThemeAttribute = "dark" | "light" | "night-helm" | null;

/**
 * Map a theme string as it arrives from `Query::Settings` /
 * `Command::UpdateSettings` to the `data-theme` attribute value.
 */
export function themeAttribute(theme: string): ThemeAttribute {
  if (theme === "system") {
    return null;
  }
  if (EXPLICIT_THEMES.has(theme)) {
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
