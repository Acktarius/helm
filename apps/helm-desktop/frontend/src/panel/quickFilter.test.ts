import { describe, expect, it } from "vitest";
import { createStatusController, filterMatchStatus } from "./quickFilter";
import type { WindowResult } from "../generated/api";

const windowResult = (total: number): WindowResult => ({ complete: true, cursor_index: 0, enumeration_phase: "Complete", generation: 1, listing_error: null, total, rows: [] });

describe("quick-filter status projection", () => {
  it("uses the exact current WindowResult total only for a committed active filter", () => {
    const current = windowResult(7);
    expect(filterMatchStatus(null, current)).toBe("");
    expect(filterMatchStatus("", current)).toBe("");
    expect(filterMatchStatus("needle", current)).toBe("7 matches");
    expect(filterMatchStatus("needle", windowResult(0))).toBe("0 matches");
  });

  it("suppresses duplicate writes and performs work only for changed messages", () => {
    const writes: string[] = [];
    const status = createStatusController((message) => writes.push(message));
    expect(status.publish("")).toBe(false);
    expect(status.publish("")).toBe(false);
    expect(status.publish("7 matches")).toBe(true);
    expect(status.publish("7 matches")).toBe(false);
    expect(status.publish("8 matches")).toBe(true);
    expect(status.workCount()).toBe(2);
    expect(writes).toEqual(["7 matches", "8 matches"]);
  });
});
