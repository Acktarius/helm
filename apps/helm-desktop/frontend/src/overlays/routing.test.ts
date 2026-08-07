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

  it("opens the viewer after view.open", () => {
    expect(shellOverlayForCommand("view.open")).toBe("viewer");
  });

  it("opens the find panel after find.start", () => {
    expect(shellOverlayForCommand("find.start")).toBe("find");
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
    // Discriminating loser: view.open opens "viewer"; parent / settings /
    // view.close must not. view.close is a dismiss command, not an open target.
    expect(shellOverlayForCommand("nav.parent")).not.toBe("viewer");
    expect(shellOverlayForCommand("ui.settings_open")).not.toBe("viewer");
    expect(shellOverlayForCommand("view.close")).toBeNull();
    expect(shellOverlayForCommand("view.close")).not.toBe("viewer");
    // Ctrl+Q quick-view is a pane content swap (task 3.2), not a shell overlay.
    expect(shellOverlayForCommand("view.quick_toggle")).toBeNull();
    expect(shellOverlayForCommand("view.quick_toggle")).not.toBe("viewer");
    // Discriminating loser: find.start opens "find"; cancel / jump / viewer
    // must not. find.cancel is a dismiss command, not an open target.
    expect(shellOverlayForCommand("nav.parent")).not.toBe("find");
    expect(shellOverlayForCommand("view.open")).not.toBe("find");
    expect(shellOverlayForCommand("find.cancel")).toBeNull();
    expect(shellOverlayForCommand("find.cancel")).not.toBe("find");
    expect(shellOverlayForCommand("find.jump")).toBeNull();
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
