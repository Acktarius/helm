import { describe, expect, it } from "vitest";

import { shouldSuppressChords, type OverlayChordState } from "./suppress";

function closed(): OverlayChordState {
  return {
    introOpen: false,
    namePromptOpen: false,
    paletteOpen: false,
    hotlistOpen: false,
    historyOpen: false,
    locationsOpen: false,
    settingsOpen: false,
  };
}

describe("shouldSuppressChords", () => {
  it("lets chords through when nothing owns focus", () => {
    expect(shouldSuppressChords(closed())).toBe(false);
  });

  it.each([
    ["intro", { introOpen: true }],
    ["name prompt", { namePromptOpen: true }],
    ["palette", { paletteOpen: true }],
    ["hotlist", { hotlistOpen: true }],
    ["history", { historyOpen: true }],
    ["locations", { locationsOpen: true }],
    ["settings", { settingsOpen: true }],
  ] as const)("suppresses chords while the %s owns focus", (_label, patch) => {
    expect(shouldSuppressChords({ ...closed(), ...patch })).toBe(true);
  });

  /**
   * Discriminating fixture: only one flag is true at a time in the cases
   * above; this one proves any single open overlay is enough — a regression
   * that ORs only intro+name-prompt would still pass those rows.
   */
  it("suppresses when only the palette is open among overlays", () => {
    const state = closed();
    state.paletteOpen = true;
    expect(shouldSuppressChords(state)).toBe(true);
    expect(
      state.introOpen ||
        state.namePromptOpen ||
        state.hotlistOpen ||
        state.historyOpen ||
        state.locationsOpen ||
        state.settingsOpen,
    ).toBe(false);
  });

  it("suppresses when only the locations overlay is open", () => {
    const state = closed();
    state.locationsOpen = true;
    expect(shouldSuppressChords(state)).toBe(true);
    expect(
      state.introOpen ||
        state.namePromptOpen ||
        state.paletteOpen ||
        state.hotlistOpen ||
        state.historyOpen ||
        state.settingsOpen,
    ).toBe(false);
  });

  /** Config UI overlay (group 3) — same discriminating shape as the
   *  locations case above: proves settingsOpen alone is sufficient, not
   *  merely along for the ride with some other flag. */
  it("suppresses when only the settings overlay is open", () => {
    const state = closed();
    state.settingsOpen = true;
    expect(shouldSuppressChords(state)).toBe(true);
    expect(
      state.introOpen ||
        state.namePromptOpen ||
        state.paletteOpen ||
        state.hotlistOpen ||
        state.historyOpen ||
        state.locationsOpen,
    ).toBe(false);
  });
});
