import { describe, expect, it } from "vitest";

import type { CommandInfo } from "../generated/api";
import { TOOLBAR_MENU_COMMAND_IDS, toolbarMenuItems } from "./toolbarMenu";

function command(id: string, title: string, bindings: string[]): CommandInfo {
  return { id, title, bindings, category: "Ui", args_schema: {} };
}

/**
 * Group 1 red tests for the pure-model half of "relocated Find/menu access
 * with fn-bar hidden" (workspace-shell-redesign tasks.md 1.2, item 4). The
 * wiring half (Find reachable from the toolbar, the fn-bar no longer owning
 * the trigger) is a `main.tsx`/`FunctionKeyBar.tsx` source-level assertion
 * in `toolbarOverlayAccess.source.test.ts`, since the shell has no DOM
 * render harness.
 *
 * Registry titles below are deliberately distinct strings (not the ids
 * themselves) so an implementation that hardcodes the fn-bar menu's old
 * labels — "Settings", "Keyboard Help", "Themes" — instead of projecting
 * the live registry fails this file, not just a stub that returns nothing.
 */
const REGISTRY: CommandInfo[] = [
  command("ui.settings_open", "Open Settings", ["Ctrl+,"]),
  command("ui.help_open", "Show Keyboard Shortcuts", ["F1"]),
  command("ui.theme_cycle", "Switch Theme", []),
];

describe("toolbarMenuItems projector", () => {
  it("keeps the fn-bar menu's three ids and order, relocated to the toolbar's Settings control", () => {
    expect(TOOLBAR_MENU_COMMAND_IDS).toEqual(["ui.settings_open", "ui.help_open", "ui.theme_cycle"]);
  });

  it("derives every title from the live registry passed in, never a hardcoded label", () => {
    const items = toolbarMenuItems(REGISTRY);
    expect(items.map((item) => item.id)).toEqual([...TOOLBAR_MENU_COMMAND_IDS]);
    // Read expectations back off the fixture, not a literal — a projector
    // that hardcodes the old fn-bar labels would disagree with these.
    expect(items.map((item) => item.title)).toEqual(REGISTRY.map((c) => c.title));
  });

  it("falls back to the id when a menu command is absent from the registry", () => {
    const withoutThemeCycle = REGISTRY.filter((c) => c.id !== "ui.theme_cycle");
    const items = toolbarMenuItems(withoutThemeCycle);
    const themeItem = items.find((item) => item.id === "ui.theme_cycle");
    expect(themeItem).toBeDefined();
    expect(themeItem?.title).toBe("ui.theme_cycle");
  });
});
