import { describe, expect, it } from "vitest";

import type { CommandInfo } from "../generated/api";
import {
  SHORTCUT_COMPACT_TITLES,
  SHORTCUT_ROSTER_COMMAND_IDS,
  shortcutRosterButtons,
  trashKeyCap,
} from "./shortcutRoster";

function command(id: string, title: string, bindings: string[]): CommandInfo {
  return { id, title, bindings, category: "File", args_schema: {} };
}

/**
 * Group 1 red tests for "compact labels + live binding caps after rebind"
 * (workspace-shell-redesign tasks.md 1.2, item 2).
 *
 * Registry titles below are deliberately different strings from the typed
 * compact map (e.g. "Open in Viewer" vs "View") so a projector that
 * conflates the two sources — or hardcodes a label instead of reading the
 * map/registry — fails this test, not just a stub that returns nothing.
 */
const REGISTRY: CommandInfo[] = [
  command("view.open", "Open in Viewer", ["F3"]),
  command("file.edit", "Open in Editor", ["F4"]),
  command("file.copy", "Duplicate selection", ["F5"]),
  command("file.move", "Relocate selection", ["F6"]),
  command("file.mkdir", "Create a directory", ["F7"]),
  command("file.trash", "Send to Trash", ["F8"]),
  command("shell.open_terminal", "Open a shell here", ["F9"]),
  command("find.start", "Search files", ["Alt+F7"]),
  command("palette.open", "Open the command palette", ["Ctrl+P"]),
];

describe("shortcutRosterButtons projector", () => {
  it("projects compact titles from the typed map, full titles and caps from the live registry, over the eight-id roster with find.start dropped", () => {
    expect(SHORTCUT_ROSTER_COMMAND_IDS).not.toContain("find.start");
    expect(SHORTCUT_ROSTER_COMMAND_IDS.length).toBe(8);

    const buttons = shortcutRosterButtons(REGISTRY);
    expect(buttons.map((b) => b.id)).toEqual([...SHORTCUT_ROSTER_COMMAND_IDS]);
    expect(buttons.some((b) => b.id === "find.start")).toBe(false);

    const copy = buttons.find((b) => b.id === "file.copy");
    expect(copy?.compactTitle).toBe(SHORTCUT_COMPACT_TITLES["file.copy"]);
    expect(copy?.compactTitle).toBe("Copy");
    // The full title comes from the registry, not the compact map — the two
    // must stay distinct sources.
    expect(copy?.fullTitle).toBe("Duplicate selection");
    expect(copy?.fullTitle).not.toBe(copy?.compactTitle);
    expect(copy?.keyCap).toBe("F5");
  });

  it("moves the key-cap after a rebind, with the compact title unchanged (no code change)", () => {
    const rebound = REGISTRY.map((c) =>
      c.id === "file.copy" ? command(c.id, c.title, ["Ctrl+C"]) : c,
    );
    const before = shortcutRosterButtons(REGISTRY).find((b) => b.id === "file.copy");
    const after = shortcutRosterButtons(rebound).find((b) => b.id === "file.copy");

    expect(before?.keyCap).toBe("F5");
    expect(after?.keyCap).toBe("Ctrl+C");
    expect(after?.compactTitle).toBe(before?.compactTitle);
  });

  it("renders an unbound command with an empty cap", () => {
    const unbound = REGISTRY.map((c) =>
      c.id === "shell.open_terminal" ? command(c.id, c.title, []) : c,
    );
    const button = shortcutRosterButtons(unbound).find((b) => b.id === "shell.open_terminal");
    expect(button?.keyCap).toBe("");
  });

  it("uses a multi-binding non-trash command's first binding, not an arbitrary one", () => {
    // Only file.trash gets alias preference (trashKeyCap). Every other id's
    // cap is unpinned outside this test — pin it here by reading the
    // fixture's own bindings back, never a literal.
    const multiBound = REGISTRY.map((c) =>
      c.id === "file.copy" ? command(c.id, c.title, ["F5", "Ctrl+C"]) : c,
    );
    const fixtureBindings = multiBound.find((c) => c.id === "file.copy")!.bindings;
    const button = shortcutRosterButtons(multiBound).find((b) => b.id === "file.copy");
    expect(button?.keyCap).toBe(fixtureBindings[0]);
  });

  it("falls back to the roster id for a command absent from the registry, with an empty cap", () => {
    // fnBar.ts's existing projector falls back to the id when a roster
    // command has no registry entry (fnBar.ts:92); the new projector must
    // not silently drop the button or crash instead.
    const withoutPalette = REGISTRY.filter((c) => c.id !== "palette.open");
    const button = shortcutRosterButtons(withoutPalette).find((b) => b.id === "palette.open");
    expect(button).toBeDefined();
    expect(button?.fullTitle).toBe("palette.open");
    expect(button?.keyCap).toBe("");
    // The compact title still comes from the typed map regardless of
    // whether the registry knows the command — it is not sourced from the
    // (absent) registry entry.
    expect(button?.compactTitle).toBe(SHORTCUT_COMPACT_TITLES["palette.open"]);
  });
});

/**
 * Group 1 red tests binding the Delete-alias rule (`trashKeyCap`) to the
 * thing that actually renders the roster (`shortcutRosterButtons`) —
 * workspace-shell-redesign tasks.md 1.2, item 3.
 *
 * `trashAlias.test.ts` already pins `trashKeyCap` in isolation. That alone
 * does not prove the roster projector *calls* it: the default keymap binds
 * `file.trash` to both F8 and Delete, and `CommandInfo.bindings` arrives
 * sorted lexicographically, so a projector that just copies `bindings[0]`
 * (ignoring `trashKeyCap` entirely) would already show "Delete" under the
 * default keymap by accident. These fixtures deliberately put a
 * lexicographically-first binding that is NOT Delete, so a
 * `bindings[0]`-only implementation disagrees with `trashKeyCap` and fails
 * here. Every expected cap is read back from calling `trashKeyCap` on the
 * same fixture — never a literal.
 */
describe("shortcutRosterButtons — file.trash uses trashKeyCap, not bindings[0]", () => {
  it("shows Delete when Delete is bound alongside a lexicographically-earlier binding", () => {
    const bindings = ["Backspace", "Delete"];
    expect(bindings[0]).not.toBe("Delete"); // sanity: the two sources would disagree here
    const registry = REGISTRY.map((c) => (c.id === "file.trash" ? command(c.id, c.title, bindings) : c));
    const expectedCap = trashKeyCap(registry);
    const button = shortcutRosterButtons(registry).find((b) => b.id === "file.trash");
    expect(button?.keyCap).toBe(expectedCap);
    expect(button?.keyCap).not.toBe(bindings[0]);
  });

  it("falls back to the real binding when Delete is not bound", () => {
    const bindings = ["F8"];
    const registry = REGISTRY.map((c) => (c.id === "file.trash" ? command(c.id, c.title, bindings) : c));
    const expectedCap = trashKeyCap(registry);
    const button = shortcutRosterButtons(registry).find((b) => b.id === "file.trash");
    expect(button?.keyCap).toBe(expectedCap);
    expect(button?.keyCap).toBe(bindings[0]);
  });

  it("shows an empty cap when file.trash is unbound", () => {
    const registry = REGISTRY.map((c) => (c.id === "file.trash" ? command(c.id, c.title, []) : c));
    const expectedCap = trashKeyCap(registry);
    const button = shortcutRosterButtons(registry).find((b) => b.id === "file.trash");
    expect(button?.keyCap).toBe(expectedCap);
    expect(button?.keyCap).toBe("");
  });
});
