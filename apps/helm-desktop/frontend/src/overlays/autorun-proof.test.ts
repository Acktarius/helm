import { describe, expect, it } from "vitest";

import type { LocationInfo, WorkspaceSnapshot } from "../generated/api";
import {
  activePanePath,
  locationsAutorunSucceeded,
  overlaysAutorunSucceeded,
  pickLocationDifferingFrom,
} from "./autorun-proof";

describe("overlaysAutorunSucceeded", () => {
  it("passes when the hotlist grew", () => {
    expect(overlaysAutorunSucceeded(0, 1)).toBe(true);
    expect(overlaysAutorunSucceeded(2, 3)).toBe(true);
  });

  it("fails when the count did not grow (dialog-only / no-op execute)", () => {
    expect(overlaysAutorunSucceeded(0, 0)).toBe(false);
    expect(overlaysAutorunSucceeded(1, 1)).toBe(false);
    expect(overlaysAutorunSucceeded(2, 1)).toBe(false);
  });
});

describe("pickLocationDifferingFrom", () => {
  // Discriminating fixture: losers share the current path; only one root
  // differs — a bug that returned the first entry would pick the loser.
  const fixture: LocationInfo[] = [
    { id: "stay", label: "Stay", kind: "Local", root: "/tmp/e2e/src" },
    { id: "sys-root", label: "Root", kind: "System", root: "/" },
    { id: "also-stay", label: "Also", kind: "Local", root: "/tmp/e2e/src" },
  ];

  it("returns the first location whose root differs from the current path", () => {
    const picked = pickLocationDifferingFrom(fixture, "/tmp/e2e/src");
    expect(picked).not.toBeNull();
    expect(picked!.id).toBe("sys-root");
    expect(picked!.root).toBe("/");
    expect(picked!.root).not.toBe("/tmp/e2e/src");
  });

  it("returns null when every location is already the current path", () => {
    expect(
      pickLocationDifferingFrom(
        [
          { id: "a", label: "A", kind: "Local", root: "/same" },
          { id: "b", label: "B", kind: "Local", root: "/same" },
        ],
        "/same",
      ),
    ).toBeNull();
  });
});

describe("locationsAutorunSucceeded", () => {
  it("passes when the pane path equals the chosen root and differs from before", () => {
    expect(locationsAutorunSucceeded("/tmp/e2e/src", "/", "/")).toBe(true);
  });

  it("fails when navigate was skipped (path unchanged) — dialog-only must not pass", () => {
    // Guard: openLocation never ran / locations.open was a no-op.
    expect(locationsAutorunSucceeded("/tmp/e2e/src", "/tmp/e2e/src", "/")).toBe(
      false,
    );
  });

  it("fails when the pane landed somewhere other than the chosen root", () => {
    expect(locationsAutorunSucceeded("/tmp/e2e/src", "/home", "/")).toBe(false);
  });
});

describe("activePanePath", () => {
  const workspace: WorkspaceSnapshot = {
    active_side: "left",
    left: {
      side: "left",
      active_tab: 1,
      tabs: [
        { tab: 0, path: "/wrong", sort_key: "Name", sort_direction: "Asc", total: 0 },
        { tab: 1, path: "/tmp/e2e/src", sort_key: "Name", sort_direction: "Asc", total: 3 },
      ],
    },
    right: {
      side: "right",
      active_tab: 0,
      tabs: [
        { tab: 0, path: "/other", sort_key: "Name", sort_direction: "Asc", total: 0 },
      ],
    },
  };

  it("reads the active tab path for the named pane", () => {
    expect(activePanePath(workspace, "left")).toBe("/tmp/e2e/src");
    expect(activePanePath(workspace, "right")).toBe("/other");
  });

  it("returns null when the active tab is missing", () => {
    expect(
      activePanePath(
        {
          ...workspace,
          left: { side: "left", active_tab: 99, tabs: workspace.left.tabs },
        },
        "left",
      ),
    ).toBeNull();
  });
});
