import { describe, expect, it } from "vitest";
import type { CommandInfo } from "../generated/api";
import {
  CONTEXT_MENU_TEST_ID,
  CONTEXT_MENU_ROSTER,
  contextMenuItemTestId,
  contextMenuSeparatorTestId,
  formatContextMenuShortcut,
  projectContextMenu,
} from "./contextMenuModel";

function command(id: string, title: string, bindings: string[] = []): CommandInfo {
  return { id, title, bindings, category: "File", args_schema: {} };
}

const LIVE_REGISTRY: CommandInfo[] = [
  command("file.clipboard_copy", "Copy Files to Clipboard", ["Ctrl+C"]),
  command("file.clipboard_cut", "Cut Files to Clipboard", ["Ctrl+X"]),
  command("file.clipboard_paste", "Paste Files", ["Ctrl+V"]),
  command("file.trash", "Move to Trash", ["F8", "Delete"]),
  command("nav.enter", "Open", ["Enter"]),
  command("file.copy_path", "Copy Path", []),
  command("file.edit", "Edit", ["F4"]),
  command("view.open", "View", ["F3"]),
  command("file.copy", "Copy", ["F5"]),
  command("file.move", "Move", ["F6"]),
  command("file.rename", "Rename", ["Shift+F6"]),
  command("select.toggle_size", "Calculate Directory Size", ["Space"]),
  command("file.open_with", "Open With", []),
  command("file.copy_names", "Copy Names to Clipboard", []),
  command("file.properties", "Properties", []),
];

describe("context-menu registry projector", () => {
  it("uses the desktop roster order while keeping live titles and bindings", () => {
    const projected = projectContextMenu(LIVE_REGISTRY);
    expect(projected.map((entry) => (entry.kind === "command" ? entry.id : "separator"))).toEqual(
      CONTEXT_MENU_ROSTER.map((entry) => (entry.kind === "command" ? entry.id : "separator")),
    );
    expect(projected[0]).toMatchObject({
      kind: "command",
      id: "nav.enter",
      title: "Open",
      shortcut: "Enter",
    });
    expect(projected.find((entry) => entry.kind === "command" && entry.id === "file.trash"))
      .toMatchObject({ title: "Move to Trash", shortcut: "F8, Delete" });
  });

  it("omits missing commands and keeps unbound commands with an empty shortcut", () => {
    const projected = projectContextMenu([
      command("nav.enter", "Open", ["Enter"]),
      command("file.copy_path", "Copy Path"),
    ]);
    expect(projected).toEqual([
      {
        kind: "command",
        id: "nav.enter",
        title: "Open",
        shortcut: "Enter",
        testId: "context-menu-nav-enter",
      },
      { kind: "separator", testId: "context-menu-separator-1" },
      {
        kind: "command",
        id: "file.copy_path",
        title: "Copy Path",
        shortcut: "",
        testId: "context-menu-file-copy-path",
      },
    ]);
  });

  it("formats every live binding and never invents an unbound label", () => {
    expect(formatContextMenuShortcut(["F8", "Delete"])).toBe("F8, Delete");
    expect(formatContextMenuShortcut([])).toBe("");
  });

  it("derives stable item and separator test ids", () => {
    expect(CONTEXT_MENU_TEST_ID).toBe("context-menu");
    expect(contextMenuItemTestId("file.copy_path")).toBe("context-menu-file-copy-path");
    expect(contextMenuSeparatorTestId(2)).toBe("context-menu-separator-2");
  });

  it("keeps separators semantic and removes orphaned separators", () => {
    const separators = projectContextMenu(LIVE_REGISTRY).filter(
      (entry) => entry.kind === "separator",
    );
    expect(separators).toEqual([
      { kind: "separator", testId: "context-menu-separator-1" },
      { kind: "separator", testId: "context-menu-separator-2" },
      { kind: "separator", testId: "context-menu-separator-3" },
      { kind: "separator", testId: "context-menu-separator-4" },
    ]);
    expect(separators.every((entry) => !("id" in entry))).toBe(true);
    expect(projectContextMenu([command("file.copy", "Copy")])).toEqual([
      {
        kind: "command",
        id: "file.copy",
        title: "Copy",
        shortcut: "",
        testId: "context-menu-file-copy",
      },
    ]);
  });
});
