import { describe, expect, it } from "vitest";

import { inactiveSide, paneShowsQuickView } from "./quickview";

describe("quick-view pane arithmetic", () => {
  it("renders in the inactive pane only while enabled", () => {
    expect(paneShowsQuickView(true, "right", "left")).toBe(true);
    expect(paneShowsQuickView(true, "left", "left")).toBe(false);
    expect(paneShowsQuickView(false, "right", "left")).toBe(false);
    expect(paneShowsQuickView(true, "left", "right")).toBe(true);
  });

  it("inactiveSide flips the active side", () => {
    expect(inactiveSide("left")).toBe("right");
    expect(inactiveSide("right")).toBe("left");
  });
});
