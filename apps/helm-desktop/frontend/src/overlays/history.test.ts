import { beforeEach, describe, expect, it, vi } from "vitest";

import type { TabHistory } from "../generated/api";

const queryMock = vi.fn();
const dispatchMock = vi.fn();
vi.mock("../api", () => ({
  query: (...args: unknown[]) => queryMock(...args),
}));
vi.mock("../coreCommandGateway", () => ({
  dispatch: (...args: unknown[]) => dispatchMock(...args),
}));

const {
  flattenHistoryRows,
  loadTabHistory,
  navigateToHistoryPath,
} = await import("./history");

beforeEach(() => {
  queryMock.mockReset();
  dispatchMock.mockReset();
  dispatchMock.mockResolvedValue(null);
});

describe("loadTabHistory", () => {
  it("returns back and forward stacks from Query::TabHistory", async () => {
    const fixture: TabHistory = {
      back: ["/a", "/b"],
      forward: ["/c"],
    };
    queryMock.mockResolvedValueOnce({ TabHistory: fixture });

    const loaded = await loadTabHistory();

    expect(queryMock).toHaveBeenCalledWith("TabHistory");
    expect(loaded).toEqual(fixture);
    // Derived from fixture: back length and forward length stay distinct.
    expect(loaded.back).toHaveLength(fixture.back.length);
    expect(loaded.forward).toHaveLength(fixture.forward.length);
  });

  it("rejects when the bridge answers a different query", async () => {
    queryMock.mockResolvedValueOnce({ Hotlist: [] });

    await expect(loadTabHistory()).rejects.toThrow(/expected a TabHistory result/);
  });
});

describe("flattenHistoryRows", () => {
  it("labels back and forward sections from the stacks", () => {
    const fixture: TabHistory = {
      back: ["/old", "/older"],
      forward: ["/next"],
    };
    const rows = flattenHistoryRows(fixture);

    expect(rows).toEqual([
      { section: "back", path: "/old" },
      { section: "back", path: "/older" },
      { section: "forward", path: "/next" },
    ]);
    // Discriminating: first back path ≠ last forward path, so a bug that
    // duplicated one stack into both sections would fail this equality.
    expect(rows[0]!.path).not.toBe(rows[rows.length - 1]!.path);
    expect(rows.filter((r) => r.section === "back")).toHaveLength(fixture.back.length);
    expect(rows.filter((r) => r.section === "forward")).toHaveLength(fixture.forward.length);
  });

  it("returns an empty list when both stacks are empty", () => {
    expect(flattenHistoryRows({ back: [], forward: [] })).toEqual([]);
  });
});

describe("navigateToHistoryPath", () => {
  it("dispatches Command::Navigate with the chosen path", async () => {
    await navigateToHistoryPath("/chosen");

    expect(dispatchMock).toHaveBeenCalledWith({ Navigate: { path: "/chosen" } });
  });
});
