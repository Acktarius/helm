/**
 * Pure logic for the Appearance section's theme picker (group 4 / F23).
 *
 * `ui.theme_cycle` has shipped registered since an earlier phase with no
 * default binding and no picker — no desktop window input could change the
 * theme at all. This is the picker: it reuses the exact wire path
 * `main.tsx`'s boot-time `loadAndApplyTheme` already established
 * (`Query::Settings` in, `Command::UpdateSettings` out, `applyTheme` for the
 * live `data-theme` attribute), rather than inventing a second one.
 */
import { query } from "../api";
import { dispatch } from "../coreCommandGateway";
import { applyTheme, EXPLICIT_THEMES } from "../theme";
import { SettingChoiceController } from "./setting-controls";
import type { QueryResult, ThemeChoice } from "../generated/api";

export interface ThemeOption {
  id: ThemeChoice;
  label: string;
}

/** Display label per explicit theme id — "system" is handled separately
 *  below since it is not in `theme.ts`'s `EXPLICIT_THEMES` set. */
const EXPLICIT_LABELS: Record<string, string> = {
  dark: "Dark",
  light: "Light",
  "night-helm": "Night Helm",
};

/**
 * The picker's option list: "System" first, then every theme `theme.ts`
 * recognizes as explicit — derived from `EXPLICIT_THEMES` (that set's
 * insertion order is preserved by `Set` iteration) so this can never name a
 * theme `themeAttribute` would not also recognize. `EXPLICIT_THEMES` is
 * typed `Set<ExplicitTheme>` (a subset of `ThemeChoice`), so `id` here needs
 * no `as ThemeChoice` cast — if core ever adds a theme, `theme.ts`'s own
 * exhaustiveness check fails to compile before this list could go stale.
 */
export const THEME_OPTIONS: readonly ThemeOption[] = [
  { id: "system", label: "System" },
  ...Array.from(EXPLICIT_THEMES, (id) => ({
    id,
    label: EXPLICIT_LABELS[id] ?? id,
  })),
];

/**
 * Read the persisted theme fresh from core.
 *
 * Called when the Appearance section mounts, so the picker shows the theme
 * actually on disk rather than a stale default (F23 / task 4.2) — a
 * settings change made through the CLI, a hand-edited `settings.toml`, or a
 * previous session must all show up here, not just the value this window's
 * signal happened to start with.
 */
export async function loadTheme(): Promise<ThemeChoice> {
  const result: QueryResult = await query("Settings");
  if (!("Settings" in result)) {
    // Same bridge-mismatch guard as `loadHotlist` / `loadLocations`.
    throw new Error(`expected a Settings result, got ${Object.keys(result)[0]}`);
  }
  return result.Settings.ui.theme;
}

/**
 * Persist a theme pick and apply it live.
 *
 * Re-queries after the write rather than trusting `theme` — the same "show
 * what the store actually holds" rule task 6's settings forms will follow —
 * so a value the store refused or coerced can never be displayed, or
 * applied, as the one the user clicked. `applyTheme` is the identical
 * DOM-touching call `main.tsx` makes after `ui.theme_cycle` executes, which
 * is what makes the new theme visible immediately with no restart; the
 * write goes through the same `Command::UpdateSettings` boot itself reads
 * back through `Query::Settings`, which is what makes it survive one.
 */
export async function selectTheme(theme: ThemeChoice): Promise<ThemeChoice> {
  await dispatch({ UpdateSettings: { theme } });
  const persisted = await loadTheme();
  applyTheme(persisted);
  return persisted;
}

/** Index of `theme` within `THEME_OPTIONS`, or `0` if absent/`null`
 *  (defensive — `theme` is `null` before the first `loadTheme()` resolves,
 *  and cannot otherwise be absent given `THEME_OPTIONS`'s own derivation
 *  from `EXPLICIT_THEMES`).
 *
 *  Used by tests, not by the shipped path: production resolves the highlight
 *  through `SettingChoiceController`, which is handed the option list and the
 *  stored value and does its own lookup. This exists so a test can say "the
 *  row for `night-helm`" without hardcoding a position that a reordered
 *  option list would silently invalidate — see `keymap.ts`'s
 *  `keymapPresetIndex`, its twin. */
export function themeOptionIndex(theme: ThemeChoice | null): number {
  const found = THEME_OPTIONS.findIndex((option) => option.id === theme);
  return found === -1 ? 0 : found;
}

/** Callbacks `ThemeListController` reports through — `AppearanceSection.tsx`
 *  wires these straight to its solid signals' setters; tests wire them to
 *  plain recorder variables. Kept as one small interface, not three loose
 *  parameters, so a call site can't accidentally transpose two of them. */
export interface ThemeListCallbacks {
  /** The local, synchronous roving highlight moved — this is what the list's
   *  `aria-activedescendant`/`--active` row binds to, never `onThemeApplied`
   *  (see `ThemeListController`'s header comment for why). */
  onHighlightChange: (index: number) => void;
  /** `selectTheme`'s round trip settled — reports what the store actually
   *  holds now, per `selectTheme`'s own "never verbatim" rule above. */
  onThemeApplied: (theme: ThemeChoice) => void;
  /** `null` clears a previously-shown error, mirroring the old inline
   *  `setError(null)` at the start of every pick. */
  onError: (message: string | null) => void;
}

/**
 * Keyboard/click state machine behind the Appearance section's theme list —
 * moved out of `AppearanceSection.tsx` (group 4 / F23) so the responsiveness
 * fix below is unit-testable without solid-js or a DOM.
 *
 * The bug this replaces: the previous `AppearanceSection.tsx` computed the
 * "current" index for ArrowDown/ArrowUp/Enter from the *applied* theme
 * signal — which only updates once `selectTheme`'s dispatch → re-query round
 * trip resolves. Two, or three, key presses fired before that round trip
 * settles all read the *same* stale "current" index, so intermediate presses
 * are silently overwritten rather than accumulating — a reviewer measured
 * three ArrowDown presses from `system` landing on `light` (index 2) instead
 * of `night-helm` (index 3), and a second reviewer found Enter fired right
 * after ArrowDown can revert to the *previous* theme for the same reason.
 *
 * The fix: the highlight is a private field the controller alone advances,
 * synchronously, on every `move`/`select` call — never derived from
 * `onThemeApplied`'s (async) value. `confirmHighlighted` (Enter) re-affirms
 * it for the same reason, so it can never read back a value older than the
 * arrow press that just moved it.
 *
 * # The second defect, fixed in task 6.1
 *
 * `select` used to leave the highlight on a theme `selectTheme` *refused*:
 * an error line appeared, but the refused row kept its `--active` class and
 * `aria-selected={true}`, so the picker showed a value the program had not
 * accepted. Every settings control in this shell now settles its displayed
 * value onto what the store actually holds — the shared rule and its
 * write-generation guard live in `./setting-controls.ts`, and this class is
 * now a thin adapter over `SettingChoiceController` so the theme list, the
 * keymap preset list and the Tools/General controls cannot drift apart.
 */
export class ThemeListController {
  readonly #choice: SettingChoiceController<ThemeChoice>;

  constructor(callbacks: ThemeListCallbacks) {
    // Assigned here rather than as a field initializer: with native class
    // fields the initializers run before the constructor body, so a field
    // initializer referencing `callbacks` would read it before it is set.
    this.#choice = new SettingChoiceController<ThemeChoice>(THEME_OPTIONS, selectTheme, {
      onHighlightChange: (index) => callbacks.onHighlightChange(index),
      onApplied: (theme) => callbacks.onThemeApplied(theme),
      onError: (message) => callbacks.onError(message),
    });
  }

  /** Seed the local highlight from the persisted theme — called once, after
   *  `loadTheme()` resolves (mirrors `AppearanceSection.tsx`'s `onMount`).
   *  Also records it as the value a refusal reverts to. */
  initialize(theme: ThemeChoice): void {
    this.#choice.initialize(theme);
  }

  /** The local highlight's current index — synchronous, always up to date
   *  the instant `move`/`select` returns, regardless of any in-flight
   *  `selectTheme` round trip. */
  highlightIndex(): number {
    return this.#choice.highlightIndex();
  }

  /** ArrowDown (`delta = 1`) / ArrowUp (`delta = -1`). */
  move(delta: number): void {
    this.#choice.move(delta);
  }

  /** A specific row was clicked, or (via `confirmHighlighted`) Enter
   *  re-affirmed the current highlight. Mirrors the sibling overlays'
   *  "arrow keys apply immediately, same as a click" idiom (see
   *  `AppearanceSection.tsx`'s header comment) — there is no separate
   *  highlight-then-confirm state, just a highlight that is always also the
   *  one being persisted. The returned promise settles once the round trip
   *  has, which is what tests await; call sites fire and forget. */
  select(index: number): Promise<void> {
    return this.#choice.select(index);
  }

  /** Enter: re-affirm whatever is currently highlighted — no index change,
   *  same "reaffirm rather than ignore" idiom as `SettingsOverlay.tsx`'s
   *  section nav. */
  confirmHighlighted(): Promise<void> {
    return this.#choice.confirmHighlighted();
  }
}
