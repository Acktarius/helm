import { describe, expect, it } from "vitest";
import type { PaneChromeSnapshot, SortDirection, SortKey } from "../generated/api";
import { paneSortHeaders, sortHeaderCommand } from "./sortHeaders";

function chrome(sort_key: SortKey, sort_direction: SortDirection): PaneChromeSnapshot {
  return { breadcrumbs: [], path: "/fixture", provider_kind: "Virtual", provider_label: "Fixture", sort_key, sort_direction };
}

describe("pane sort header projection", () => {
  for (const direction of ["Asc", "Desc"] as const) {
    for (const key of ["Name", "Ext", "Size", "Mtime"] as const) {
      it(`projects ${key} ${direction} without inventing sort state`, () => {
        const headers = paneSortHeaders(chrome(key, direction));
        expect(headers).toHaveLength(4);
        expect(headers.map((header) => header.key)).toEqual(["Name", "Ext", "Size", "Mtime"]);
        expect(headers.filter((header) => header.pressed)).toHaveLength(1);
        const active = headers.find((header) => header.pressed)!;
        expect(active.key).toBe(key);
        expect(active.accessibleName).toContain(key === "Ext" ? "Extension" : key === "Mtime" ? "Modified" : key);
        expect(active.accessibleName).toBe(`${key === "Ext" ? "Extension" : key === "Mtime" ? "Modified" : key}, sorted by ${key === "Ext" ? "Extension" : key === "Mtime" ? "Modified" : key} ${direction === "Asc" ? "ascending" : "descending"}`);
        expect(active.visibleIndicator).toBe(direction === "Asc" ? "↑" : "↓");
        if (key === "Ext") expect(active.visibleLabel).toBe("Ext");
      });
    }
  }

  it("creates the registered key-only action and never supplies direction", () => {
    expect(sortHeaderCommand("Mtime")).toEqual({ Execute: { id: "view.sort", args: { key: "Mtime" } } });
    expect(JSON.stringify(sortHeaderCommand("Name"))).not.toContain("direction");
  });
});
