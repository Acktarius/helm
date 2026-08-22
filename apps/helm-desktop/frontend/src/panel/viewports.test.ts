import { describe, expect, it } from "vitest";

import { registerPageScroller, scrollPageViewport } from "./viewports";

describe("the page-scroller registry", () => {
  it("applies a page step to the registered side only", () => {
    const calls: Array<[number, 1 | -1]> = [];
    const unregister = registerPageScroller("left", (rows, direction) => {
      calls.push([rows, direction]);
    });

    expect(scrollPageViewport("left", 10, 1)).toBe(true);
    expect(scrollPageViewport("right", 10, 1)).toBe(false);
    expect(calls).toEqual([[10, 1]]);

    unregister();
    expect(scrollPageViewport("left", 10, -1)).toBe(false);
    expect(calls).toEqual([[10, 1]]);
  });

  it("rejects degenerate page sizes instead of scrolling by them", () => {
    let applied: number | null = null;
    const unregister = registerPageScroller("right", (rows) => {
      applied = rows;
    });

    expect(scrollPageViewport("right", 0, 1)).toBe(false);
    expect(scrollPageViewport("right", -3, 1)).toBe(false);
    expect(scrollPageViewport("right", Number.NaN, 1)).toBe(false);
    expect(applied).toBeNull();

    expect(scrollPageViewport("right", 7, -1)).toBe(true);
    expect(applied).toBe(7);
    unregister();
  });
});
