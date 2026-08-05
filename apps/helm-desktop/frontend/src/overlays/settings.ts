/**
 * Pure helpers for the Config UI overlay's section list.
 *
 * This task (group 3) builds only the empty shell: the four named sections
 * below are placeholders their own tasks fill in (groups 4-7 — Appearance,
 * Keymap, Tools, General respectively). Nothing here queries or dispatches
 * anything yet.
 */

export type SettingsSectionId = "appearance" | "keymap" | "tools" | "general";

export interface SettingsSection {
  id: SettingsSectionId;
  label: string;
}

/** The four sections this shell reserves, in the order they render in the
 *  left nav (brief: "Appearance, Keymap, Tools, General"). */
export const SETTINGS_SECTIONS: readonly SettingsSection[] = [
  { id: "appearance", label: "Appearance" },
  { id: "keymap", label: "Keymap" },
  { id: "tools", label: "Tools" },
  { id: "general", label: "General" },
];

/** The section shown when the overlay first opens. */
export function defaultSettingsSection(): SettingsSectionId {
  return SETTINGS_SECTIONS[0]!.id;
}

/** Index of `defaultSettingsSection()` within `SETTINGS_SECTIONS` — what
 *  `SettingsOverlay.tsx` seeds its keyboard-nav index signal with, derived
 *  rather than assumed to be `0` so the two can never silently disagree. */
export function defaultSettingsIndex(): number {
  const index = SETTINGS_SECTIONS.findIndex(
    (section) => section.id === defaultSettingsSection(),
  );
  return clampSettingsIndex(index, SETTINGS_SECTIONS.length);
}

/** Keep the highlighted index inside `[0, count)` (or `0` when empty) — same
 *  clamp shape as `clampPaletteIndex`/`clampLocationsIndex`, so ArrowUp/
 *  ArrowDown on the section nav can never point past either end of the
 *  fixed list. */
export function clampSettingsIndex(index: number, count: number): number {
  if (count <= 0) return 0;
  if (index < 0) return 0;
  if (index >= count) return count - 1;
  return index;
}

/** Label for a section id — the pure id→label lookup `SettingsOverlay.tsx`
 *  used to do inline (as `activeLabel()`), moved here so it is unit-tested
 *  rather than hiding in a `.tsx` vitest's node environment cannot exercise.
 *  Falls back to the raw id defensively; `SettingsSectionId` is exhaustive
 *  over `SETTINGS_SECTIONS` so every well-typed caller always finds a match. */
export function settingsSectionLabel(id: SettingsSectionId): string {
  return SETTINGS_SECTIONS.find((section) => section.id === id)?.label ?? id;
}
