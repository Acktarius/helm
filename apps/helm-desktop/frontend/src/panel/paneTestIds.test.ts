import { describe, expect, it } from "vitest";

import { paneBreadcrumbTestId, paneLocationRetryTestId, paneLocationTestId, paneRowsTestId, paneSortTestId, paneTestId } from "./paneTestIds";
import type { PaneSide } from "../generated/api";

describe("pane presentation test ids", () => {
  it("names each pane so Playwright can getByTestId without CSS classes", () => {
    const sides: PaneSide[] = ["left", "right"];
    // Fixture sides differ — assert the side that appears in the id so a
    // helper that always returned "pane-left" would fail for "right".
    for (const side of sides) {
      expect(paneTestId(side)).toBe(`pane-${side}`);
    }
  });

  it("names each pane's row list distinctly from the pane shell", () => {
    const sides: PaneSide[] = ["left", "right"];
    for (const side of sides) {
      const rows = paneRowsTestId(side);
      expect(rows).toBe(`pane-${side}-rows`);
      expect(rows).not.toBe(paneTestId(side));
    }
  });

  it("names each pane and sort control for later WebKit assertions", () => {
    expect(paneSortTestId("left", "Name")).toBe("pane-left-sort-name");
    expect(paneSortTestId("right", "Mtime")).toBe("pane-right-sort-mtime");
  });

  it("stabilizes breadcrumb indexes and encoded location identities", () => {
    expect(paneBreadcrumbTestId("left", 2)).toBe("pane-left-breadcrumb-2");
    expect(paneLocationTestId("right", "loc:sftp:a/b")).toBe("pane-right-location-loc%3Asftp%3Aa%2Fb");
    expect(paneLocationRetryTestId("left")).toBe("pane-left-locations-retry");
    expect(paneLocationRetryTestId("right")).toBe("pane-right-locations-retry");
  });
});
