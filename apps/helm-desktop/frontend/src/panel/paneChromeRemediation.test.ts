import { describe, expect, it } from "vitest";
import type { PaneChromeSnapshot, Query, QueryResult, WindowResult } from "../generated/api";
import { fetchLocationStrip, fetchPanelProjection, fetchPanelWindow } from "./paneChromeController";

const chrome: PaneChromeSnapshot = { breadcrumbs: [], path: "/", provider_kind: "Local", provider_label: "Local", sort_key: "Name", sort_direction: "Asc" };
const windowResult: WindowResult = { complete: true, cursor_index: null, enumeration_phase: "Complete", generation: 1, listing_error: null, rows: [], total: 0 };

describe("pane projection work boundaries", () => {
  it("keeps chrome projection exact and repeated window work ListWindow-only", async () => {
    const seen: Query[] = [];
    const query = async (value: Query): Promise<QueryResult> => {
      seen.push(value);
      if (typeof value !== "string" && "PaneChrome" in value) return { PaneChrome: chrome };
      if (typeof value !== "string" && "ListWindow" in value) return { Window: windowResult };
      throw new Error("location store must not be reached");
    };
    await fetchPanelProjection(query, 7, { offset: 0, len: 20 });
    await fetchPanelWindow(query, 7, { offset: 20, len: 20 });
    await fetchPanelWindow(query, 7, { offset: 40, len: 20 });
    expect(seen).toEqual([
      { PaneChrome: { tab: 7 } }, { ListWindow: { tab: 7, offset: 0, len: 20 } },
      { ListWindow: { tab: 7, offset: 20, len: 20 } },
      { ListWindow: { tab: 7, offset: 40, len: 20 } },
    ]);
  });

  it("loads location registry separately and does not hide store failure in a window error", async () => {
    const seen: Query[] = [];
    const query = async (value: Query): Promise<QueryResult> => {
      seen.push(value);
      if (value === "Locations") return { Locations: [] };
      if (value === "Connections") throw new Error("credential store unavailable");
      if (typeof value !== "string" && "ListWindow" in value) return { Window: windowResult };
      throw new Error("unexpected query");
    };
    await expect(fetchLocationStrip(query)).rejects.toThrow("credential store unavailable");
    await expect(fetchPanelWindow(query, 7, { offset: 0, len: 5 })).resolves.toEqual({ tab: 7, window: windowResult });
    expect(seen.at(-1)).toEqual({ ListWindow: { tab: 7, offset: 0, len: 5 } });
  });
});
