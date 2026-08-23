import { beforeEach, describe, expect, it, vi } from "vitest";

import type { CommandInfo } from "../generated/api";

const queryMock = vi.fn();
const executeMock = vi.fn();
vi.mock("../api", () => ({
  query: (...args: unknown[]) => queryMock(...args),
}));
vi.mock("../coreCommandGateway", () => ({
  execute: (...args: unknown[]) => executeMock(...args),
}));

const { clampPaletteIndex, executePaletteCommand, formatPaletteBindings, loadPaletteCommands } =
  await import("./palette");

function command(partial: Partial<CommandInfo> & Pick<CommandInfo, "id" | "title">): CommandInfo {
  return {
    category: "Navigation",
    bindings: [],
    args_schema: {},
    ...partial,
  };
}

beforeEach(() => {
  queryMock.mockReset();
  executeMock.mockReset();
  executeMock.mockResolvedValue(undefined);
});

describe("loadPaletteCommands", () => {
  it("queries the full registry when the filter is empty or whitespace", async () => {
    const fixture = [
      command({ id: "nav.parent", title: "Parent" }),
      command({ id: "ui.theme_cycle", title: "Cycle Theme" }),
    ];
    queryMock.mockResolvedValueOnce({ Commands: fixture });

    const loaded = await loadPaletteCommands("   ");

    expect(queryMock).toHaveBeenCalledWith({ Commands: { query: null } });
    expect(loaded).toEqual(fixture);
  });

  it("passes the typed filter to Query::Commands for core fuzzy match", async () => {
    const fixture = [command({ id: "ui.theme_cycle", title: "Cycle Theme" })];
    queryMock.mockResolvedValueOnce({ Commands: fixture });

    const loaded = await loadPaletteCommands("theme");

    expect(queryMock).toHaveBeenCalledWith({ Commands: { query: "theme" } });
    expect(loaded).toEqual(fixture);
  });

  it("rejects when the bridge answers a different query", async () => {
    queryMock.mockResolvedValueOnce({ Workspace: {} });

    await expect(loadPaletteCommands("")).rejects.toThrow(/expected a Commands result/);
  });
});

describe("executePaletteCommand", () => {
  it("executes the selected command id through the normal execute path", async () => {
    await executePaletteCommand("ui.theme_cycle");

    expect(executeMock).toHaveBeenCalledWith("ui.theme_cycle");
  });

  it("is not used for hotlist.go — palette must open the picker instead", async () => {
    // Regression: confirming hotlist.go in the palette must not call
    // execute without a name (see shouldExecuteFromPalette / shell routing).
    const { shouldExecuteFromPalette } = await import("./routing");
    expect(shouldExecuteFromPalette("hotlist.go")).toBe(false);
    expect(executeMock).not.toHaveBeenCalled();
  });
});

describe("clampPaletteIndex", () => {
  it("stays at 0 for an empty list", () => {
    expect(clampPaletteIndex(3, 0)).toBe(0);
  });

  it("clamps to the last index of a non-empty list", () => {
    // Fixture length 3 → last valid index is 2 (derived, not hard-coded from a brief).
    const count = ["a", "b", "c"].length;
    expect(clampPaletteIndex(99, count)).toBe(count - 1);
    expect(clampPaletteIndex(-1, count)).toBe(0);
    expect(clampPaletteIndex(1, count)).toBe(1);
  });
});

describe("formatPaletteBindings", () => {
  it("joins multiple bindings and labels unbound commands", () => {
    expect(formatPaletteBindings(["Ctrl+P", "F1"])).toBe("Ctrl+P, F1");
    expect(formatPaletteBindings([])).toBe("unbound");
  });
});
