import { beforeEach, describe, expect, it, vi } from "vitest";

import type { HotlistEntry } from "../generated/api";

const queryMock = vi.fn();
const executeMock = vi.fn();
vi.mock("../api", () => ({
  query: (...args: unknown[]) => queryMock(...args),
}));
vi.mock("../coreCommandGateway", () => ({
  execute: (...args: unknown[]) => executeMock(...args),
}));

const {
  addCurrentToHotlist,
  clampHotlistIndex,
  goToHotlistEntry,
  loadHotlist,
} = await import("./hotlist");

beforeEach(() => {
  queryMock.mockReset();
  executeMock.mockReset();
  executeMock.mockResolvedValue(undefined);
});

describe("loadHotlist", () => {
  it("returns entries from Query::Hotlist", async () => {
    const fixture: HotlistEntry[] = [
      { name: "docs", path: "/home/docs" },
      { name: "src", path: "/home/src" },
    ];
    queryMock.mockResolvedValueOnce({ Hotlist: fixture });

    const loaded = await loadHotlist();

    expect(queryMock).toHaveBeenCalledWith("Hotlist");
    expect(loaded).toEqual(fixture);
  });

  it("rejects when the bridge answers a different query", async () => {
    queryMock.mockResolvedValueOnce({ Commands: [] });

    await expect(loadHotlist()).rejects.toThrow(/expected a Hotlist result/);
  });
});

describe("addCurrentToHotlist", () => {
  it("executes hotlist.add then refreshes the list", async () => {
    const afterAdd: HotlistEntry[] = [{ name: "here", path: "/tmp/here" }];
    executeMock.mockResolvedValueOnce(undefined);
    queryMock.mockResolvedValueOnce({ Hotlist: afterAdd });

    const refreshed = await addCurrentToHotlist();

    expect(executeMock).toHaveBeenCalledWith("hotlist.add");
    expect(queryMock).toHaveBeenCalledWith("Hotlist");
    expect(refreshed).toEqual(afterAdd);
  });
});

describe("goToHotlistEntry", () => {
  it("executes hotlist.go with the entry name", async () => {
    await goToHotlistEntry("docs");

    expect(executeMock).toHaveBeenCalledWith("hotlist.go", { name: "docs" });
  });
});

describe("clampHotlistIndex", () => {
  it("clamps against the fixture length", () => {
    const count = [
      { name: "a", path: "/a" },
      { name: "b", path: "/b" },
    ].length;
    expect(clampHotlistIndex(99, count)).toBe(count - 1);
    expect(clampHotlistIndex(-1, count)).toBe(0);
    expect(clampHotlistIndex(0, 0)).toBe(0);
  });
});

describe("requiresHotlistPicker", () => {
  it("claims hotlist.go and nothing else from a discriminating fixture", async () => {
    const { requiresHotlistPicker } = await import("./hotlist");
    expect(requiresHotlistPicker("hotlist.go")).toBe(true);
    // Losers must differ from the winner — a always-true gate would still
    // pass a lone positive assertion.
    expect(requiresHotlistPicker("hotlist.add")).toBe(false);
    expect(requiresHotlistPicker("file.mkdir")).toBe(false);
    expect(requiresHotlistPicker("palette.open")).toBe(false);
  });
});
