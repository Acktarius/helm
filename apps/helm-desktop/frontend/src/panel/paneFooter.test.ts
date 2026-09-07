import { describe, expect, it } from "vitest";
import { paneSelectionSummary } from "./paneFooter";

describe("paneSelectionSummary", () => {
  it("names the tab total when nothing is selected", () => {
    expect(paneSelectionSummary({ total: 8, selectedRows: [] })).toBe("8 items");
    expect(paneSelectionSummary({ total: 1, selectedRows: [{ is_dir: false, size: 12, selected: false }] })).toBe(
      "1 item",
    );
  });

  it("counts selected files and their sizes from the bounded window", () => {
    expect(
      paneSelectionSummary({
        total: 12,
        selectedRows: [
          { is_dir: false, size: 142 * 1024, selected: true },
          { is_dir: false, size: 106 * 1024, selected: true },
        ],
      }),
    ).toBe("2 files selected · 248 KB");
  });

  it("does not invent directory byte totals", () => {
    expect(
      paneSelectionSummary({
        total: 4,
        selectedRows: [{ is_dir: true, size: 4096, selected: true }],
      }),
    ).toBe("1 folder selected");
  });
});
