import { describe, expect, it } from "vitest";
import { focusQuickFilter, registerQuickFilter } from "./quickFilterFocus";

describe("per-pane quick-filter focus registration", () => {
  it("focuses the requested pane and unregisters without disturbing the other pane", () => {
    const calls: string[] = [];
    const removeLeft = registerQuickFilter("left", () => ({ focus: () => calls.push("left") }));
    const removeRight = registerQuickFilter("right", () => ({ focus: () => calls.push("right") }));
    expect(focusQuickFilter("right")).toBe(true);
    expect(focusQuickFilter("left")).toBe(true);
    removeLeft();
    expect(focusQuickFilter("left")).toBe(false);
    expect(focusQuickFilter("right")).toBe(true);
    removeRight();
    expect(calls).toEqual(["right", "left", "right"]);
  });
});
