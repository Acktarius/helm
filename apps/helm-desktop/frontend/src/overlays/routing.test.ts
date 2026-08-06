import { describe, expect, it } from "vitest";

import { shellOverlayForCommand, shouldExecuteFromPalette } from "./routing";

describe("shellOverlayForCommand", () => {
  it("opens the palette after palette.open", () => {
    expect(shellOverlayForCommand("palette.open")).toBe("palette");
  });

  it("opens history after nav.history_list", () => {
    expect(shellOverlayForCommand("nav.history_list")).toBe("history");
  });

  it("opens the hotlist picker for hotlist.go", () => {
    expect(shellOverlayForCommand("hotlist.go")).toBe("hotlist");
  });

  it("opens locations after panel.drive_menu", () => {
    expect(shellOverlayForCommand("panel.drive_menu")).toBe("locations");
  });

  it("opens settings after ui.settings_open", () => {
    expect(shellOverlayForCommand("ui.settings_open")).toBe("settings");
  });

  it("returns null for ordinary workspace commands", () => {
    expect(shellOverlayForCommand("nav.parent")).toBeNull();
    // ui.theme_cycle is a UI entry-point no-op too, but it re-applies the
    // theme directly (main.tsx) rather than opening an overlay.
    expect(shellOverlayForCommand("ui.theme_cycle")).toBeNull();
    // Discriminating loser: drive-menu opens locations; parent must not.
    expect(shellOverlayForCommand("nav.parent")).not.toBe("locations");
    // Discriminating loser: settings opens "settings"; drive-menu must not,
    // and settings must not resolve to "locations" either.
    expect(shellOverlayForCommand("panel.drive_menu")).not.toBe("settings");
    expect(shellOverlayForCommand("ui.settings_open")).not.toBe("locations");
  });
});

describe("shouldExecuteFromPalette", () => {
  it("skips execute for hotlist.go so the picker can collect a name", () => {
    expect(shouldExecuteFromPalette("hotlist.go")).toBe(false);
  });

  it("still executes UI entry-point no-ops and ordinary commands", () => {
    expect(shouldExecuteFromPalette("palette.open")).toBe(true);
    expect(shouldExecuteFromPalette("nav.history_list")).toBe(true);
    expect(shouldExecuteFromPalette("nav.parent")).toBe(true);
    expect(shouldExecuteFromPalette("ui.settings_open")).toBe(true);
  });
});
