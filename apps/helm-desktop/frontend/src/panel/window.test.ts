import { describe, expect, it } from "vitest";

import {
  needsRefetch,
  OVERSCAN_ROWS,
  pageRowCount,
  placeRows,
  scrollTopToRevealCursor,
  visibleRowCount,
  windowFor,
} from "./window";

const ROW = 22;

function viewport(heightPx: number, scrollTopPx = 0) {
  return { heightPx, scrollTopPx, rowHeightPx: ROW };
}

describe("what crosses the IPC boundary", () => {
  /**
   * ADR-0002's whole point, as an executable assertion: a 100,000-entry
   * directory and a 10-entry one cost the frontend the same.
   *
   * This is the test the `file-panel` capability names, and it is the one
   * that would fail if someone "simplified" the panel by fetching the
   * directory once and virtualizing only the DOM — which looks identical on
   * screen and is exactly the regression worth catching.
   */
  it("requests the same number of rows regardless of directory size", () => {
    const view = viewport(800);
    const small = windowFor(view, 10);
    const huge = windowFor(view, 100_000);

    expect(small.len).toBe(huge.len);
    expect(huge.len).toBeLessThan(200);
  });

  /** …and it scales with the viewport, which is the only thing it may depend on. */
  it("requests more rows for a taller viewport and fewer for a shorter one", () => {
    const short = windowFor(viewport(400), 100_000).len;
    const tall = windowFor(viewport(1600), 100_000).len;
    expect(tall).toBeGreaterThan(short);
  });

  it("covers a viewport whose height is not a whole number of rows", () => {
    // 800 / 22 = 36.36 rows: 37 are partly visible, so 38 must be fetched to
    // fill both clipped edges.
    expect(visibleRowCount(viewport(800))).toBe(38);
  });

  /**
   * The page PgUp/PgDn move by is the count of FULLY visible rows — not
   * `visibleRowCount`, which deliberately overshoots to cover clipped edge
   * rows; paging by it would skip rows the user never saw.
   */
  it("pages by the fully visible row count, never less than one", () => {
    expect(pageRowCount(viewport(800))).toBe(36);
    expect(pageRowCount(viewport(ROW * 3))).toBe(3);
    expect(pageRowCount(viewport(ROW - 1))).toBe(1);
    expect(pageRowCount({ heightPx: 800, scrollTopPx: 0, rowHeightPx: 0 })).toBe(1);
  });

  it("keeps the offset within the listing", () => {
    const total = 1_000;
    const atTop = windowFor(viewport(800, 0), total);
    expect(atTop.offset).toBe(0);

    // Scrolled far past the end: the offset stops where a full window still
    // fits, so the last screen is not served a short window.
    const atEnd = windowFor(viewport(800, 999_999), total);
    expect(atEnd.offset).toBe(total - atEnd.len);
    expect(atEnd.offset + atEnd.len).toBe(total);
  });

  it("asks for a window starting before the first visible row", () => {
    const view = viewport(800, 100 * ROW);
    const { offset } = windowFor(view, 100_000);
    expect(offset).toBe(100 - OVERSCAN_ROWS);
  });

  it("survives a degenerate viewport rather than dividing by zero", () => {
    const zero = windowFor({ heightPx: 0, scrollTopPx: 0, rowHeightPx: 0 }, 100);
    expect(zero.offset).toBe(0);
    expect(Number.isFinite(zero.len)).toBe(true);
  });
});

describe("re-fetching", () => {
  it("fetches when nothing is held", () => {
    expect(needsRefetch(viewport(800), 1_000, null)).toBe(true);
  });

  /**
   * The overscan has to actually save round trips, or it is pure cost. A
   * trackpad emits dozens of scroll events per second; querying on each would
   * put the R2 budget on the critical path of every frame.
   */
  it("does not fetch while scrolling inside the overscan", () => {
    const held = windowFor(viewport(800, 100 * ROW), 100_000);
    const nudged = viewport(800, 105 * ROW);
    expect(needsRefetch(nudged, 100_000, held)).toBe(false);
  });

  it("fetches once the viewport leaves the held window", () => {
    const held = windowFor(viewport(800, 100 * ROW), 100_000);
    const jumped = viewport(800, 900 * ROW);
    expect(needsRefetch(jumped, 100_000, held)).toBe(true);
  });

  it("fetches when the window grows", () => {
    const held = windowFor(viewport(400), 100_000);
    expect(needsRefetch(viewport(1600), 100_000, held)).toBe(true);
  });

  it("fetches when scrolling back above the held window", () => {
    const held = windowFor(viewport(800, 500 * ROW), 100_000);
    expect(needsRefetch(viewport(800, 0), 100_000, held)).toBe(true);
  });
});

describe("the cursor comes from core", () => {
  const rows = ["a", "b", "c"];

  it("marks the row core names, in view coordinates", () => {
    const placed = placeRows(rows, 100, 101);
    expect(placed.map((p) => p.index)).toEqual([100, 101, 102]);
    expect(placed.filter((p) => p.isCursor).map((p) => p.row)).toEqual(["b"]);
  });

  /**
   * The discriminating case for "computes neither locally" (task 3.4).
   *
   * Same rows, different `cursor_index` — as happens when a sort reorders
   * the view and core recomputes where the cursor landed. A panel tracking
   * its own index would keep marking the old position and this would fail.
   */
  it("follows core when the cursor moves under identical rows", () => {
    const before = placeRows(rows, 0, 0);
    const after = placeRows(rows, 0, 2);
    expect(before.find((p) => p.isCursor)?.row).toBe("a");
    expect(after.find((p) => p.isCursor)?.row).toBe("c");
  });

  it("marks nothing when the cursor is outside the view", () => {
    // `cursor_index` is null when the cursor's entry is filtered out.
    expect(placeRows(rows, 0, null).some((p) => p.isCursor)).toBe(false);
    expect(placeRows(rows, 0, undefined).some((p) => p.isCursor)).toBe(false);
    // …or simply not in this window.
    expect(placeRows(rows, 0, 900).some((p) => p.isCursor)).toBe(false);
  });

  /** Index 0 must not be confused with "no cursor" — a classic falsy bug. */
  it("treats a cursor at index zero as a cursor", () => {
    expect(placeRows(rows, 0, 0).find((p) => p.isCursor)?.row).toBe("a");
  });
});

describe("scroll follows the cursor", () => {
  it("leaves scrollTop alone when the cursor is already fully visible", () => {
    const view = viewport(800, 10 * ROW);
    // Rows 10..~46 visible; cursor 20 is inside.
    expect(scrollTopToRevealCursor(20, view, 1000)).toBe(view.scrollTopPx);
  });

  it("scrolls down when the cursor is below the viewport", () => {
    const view = viewport(800, 0);
    const next = scrollTopToRevealCursor(50, view, 1000);
    expect(next).toBeGreaterThan(view.scrollTopPx);
    // Cursor row bottom sits at or above the new viewport bottom.
    expect(50 * ROW + ROW).toBeLessThanOrEqual(next + view.heightPx);
  });

  it("scrolls up when the cursor is above the viewport", () => {
    const view = viewport(800, 100 * ROW);
    const next = scrollTopToRevealCursor(5, view, 1000);
    expect(next).toBeLessThan(view.scrollTopPx);
    expect(next).toBe(5 * ROW);
  });
});
