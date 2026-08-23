import { describe, expect, it } from "vitest";

import type { Category, CommandInfo } from "../generated/api";
import {
  helpCommandRowTestId,
  helpCommandsQuery,
  projectHelpCommands,
} from "./help";

function command(
  id: string,
  title: string,
  category: Category,
  bindings: string[],
): CommandInfo {
  return { id, title, category, bindings, args_schema: {} };
}

const REGISTRY: CommandInfo[] = [
  command("nav.parent", "Parent directory", "Navigation", ["Backspace", "Ctrl+PgUp"]),
  command("file.copy", "Copy", "File", ["F5"]),
  command("ui.settings_open", "Settings", "Ui", []),
  command("panel.swap", "Swap panes", "Panel", ["Ctrl+U"]),
  command("file.move", "Move", "File", ["F6"]),
  command("cursor.down", "Cursor down", "Cursor", ["Down"]),
];

function ids(query = ""): string[] {
  return projectHelpCommands(REGISTRY, query).flatMap((group) =>
    group.rows.map((row) => row.id),
  );
}

describe("projectHelpCommands", () => {
  it("matches title, stable id, category, primary binding, and alternate binding", () => {
    expect(ids("parent")).toEqual(["nav.parent"]);
    expect(ids("settings_open")).toEqual(["ui.settings_open"]);
    expect(ids("navigation")).toEqual(["nav.parent"]);
    expect(ids("f5")).toEqual(["file.copy"]);
    expect(ids("ctrl+pgup")).toEqual(["nav.parent"]);
  });

  it("trims and lowercases tokens and requires every token to match a displayed field", () => {
    expect(ids("  NAV.PARENT   ctrl+PGUP ")).toEqual(["nav.parent"]);
    expect(ids("file f5")).toEqual(["file.copy"]);
    expect(ids("file backspace")).toEqual([]);
    expect(ids("missing")).toEqual([]);
  });

  it("shows all commands in stable category groups and registry order within each group", () => {
    const groups = projectHelpCommands(REGISTRY, "");
    expect(groups.map((group) => [group.category, group.label])).toEqual([
      ["Panel", "Panel"],
      ["Navigation", "Navigation"],
      ["File", "File"],
      ["Cursor", "Cursor"],
      ["Ui", "Ui"],
    ]);
    expect(groups.flatMap((group) => group.rows.map((row) => row.id))).toEqual([
      "panel.swap",
      "nav.parent",
      "file.copy",
      "file.move",
      "cursor.down",
      "ui.settings_open",
    ]);
    expect(new Set(groups.flatMap((group) => group.rows.map((row) => row.id)))).toEqual(
      new Set(REGISTRY.map((item) => item.id)),
    );
  });

  it("preserves every live binding and gives unbound rows an explicit cap", () => {
    const rows = projectHelpCommands(REGISTRY, "").flatMap((group) => group.rows);
    expect(rows.find((row) => row.id === "nav.parent")).toMatchObject({
      bindings: ["Backspace", "Ctrl+PgUp"],
      bindingCaps: ["Backspace", "Ctrl+PgUp"],
      unbound: false,
    });
    expect(rows.find((row) => row.id === "ui.settings_open")).toMatchObject({
      bindings: [],
      bindingCaps: ["Unbound"],
      unbound: true,
    });
  });
});

describe("Help query and test hooks", () => {
  it("creates a fresh unfiltered Commands query for each open", () => {
    const first = helpCommandsQuery();
    const second = helpCommandsQuery();
    expect(first).toEqual({ Commands: { query: null } });
    expect(second).toEqual(first);
    expect(second).not.toBe(first);
    expect((second as { Commands: object }).Commands).not.toBe(
      (first as { Commands: object }).Commands,
    );
  });

  it("derives stable command-row ids from command ids", () => {
    expect(helpCommandRowTestId("ui.settings_open")).toBe(
      "help-command-ui-settings-open",
    );
  });
});
