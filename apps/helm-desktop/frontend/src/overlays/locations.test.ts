import { beforeEach, describe, expect, it, vi } from "vitest";

import type { LocationInfo } from "../generated/api";

const queryMock = vi.fn();
const executeMock = vi.fn();
vi.mock("../api", () => ({
  query: (...args: unknown[]) => queryMock(...args),
}));
vi.mock("../coreCommandGateway", () => ({
  execute: (...args: unknown[]) => executeMock(...args),
}));

const {
  clampLocationsIndex,
  loadLocations,
  openLocation,
} = await import("./locations");

beforeEach(() => {
  queryMock.mockReset();
  executeMock.mockReset();
  executeMock.mockResolvedValue(undefined);
});

describe("loadLocations", () => {
  it("returns entries from Query::Locations", async () => {
    const fixture: LocationInfo[] = [
      {
        id: "sys-home",
        label: "Home",
        kind: "System",
        root: "/home/user",
        availability: "Available",
      },
      {
        id: "local-data",
        label: "Data",
        kind: "Local",
        root: "/mnt/data",
        availability: "Available",
      },
    ];
    queryMock.mockResolvedValueOnce({ Locations: fixture });

    const loaded = await loadLocations();

    expect(queryMock).toHaveBeenCalledWith("Locations");
    expect(loaded).toEqual(fixture);
    // Discriminating: ids differ so a bug that duplicated the first entry
    // would fail the length/equality checks derived from the fixture.
    expect(loaded).toHaveLength(fixture.length);
    expect(loaded[0]!.id).not.toBe(loaded[1]!.id);
  });

  it("rejects when the bridge answers a different query", async () => {
    queryMock.mockResolvedValueOnce({ Hotlist: [] });

    await expect(loadLocations()).rejects.toThrow(/expected a Locations result/);
  });
});

describe("openLocation", () => {
  it("executes locations.open with id and target pane", async () => {
    await openLocation("sys-home", "right");

    expect(executeMock).toHaveBeenCalledWith("locations.open", {
      id: "sys-home",
      pane: "right",
    });
  });

  it("passes left pane distinctly from right", async () => {
    await openLocation("local-data", "left");

    expect(executeMock).toHaveBeenCalledWith("locations.open", {
      id: "local-data",
      pane: "left",
    });
    expect(executeMock).not.toHaveBeenCalledWith("locations.open", {
      id: "local-data",
      pane: "right",
    });
  });
});

describe("clampLocationsIndex", () => {
  it("clamps against the fixture length", () => {
    const count = [
      { id: "a", label: "A", kind: "Local" as const, root: "/a" },
      { id: "b", label: "B", kind: "Local" as const, root: "/b" },
    ].length;
    expect(clampLocationsIndex(99, count)).toBe(count - 1);
    expect(clampLocationsIndex(-1, count)).toBe(0);
    expect(clampLocationsIndex(0, 0)).toBe(0);
  });
});
