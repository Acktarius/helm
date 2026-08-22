import { describe, expect, it } from "vitest";

import { stepPreview } from "./cursorPreview";

describe("the optimistic cursor preview", () => {
  it("steps from the authoritative index when no preview is showing", () => {
    expect(stepPreview(null, 40, 1_000, 1)).toBe(41);
    expect(stepPreview(null, 40, 1_000, -1)).toBe(39);
  });

  it("chains steps from the previewed index, not the stale authoritative one", () => {
    // Three presses landed while core answered one: each step continues
    // from where the display is, which is what makes held keys glide.
    let preview: number | null = null;
    preview = stepPreview(preview, 40, 1_000, 1);
    expect(preview).toBe(41);
    preview = stepPreview(preview, 40, 1_000, 1);
    expect(preview).toBe(42);
    preview = stepPreview(preview, 40, 1_000, -1);
    expect(preview).toBe(41);
  });

  it("clamps at both listing ends", () => {
    expect(stepPreview(null, 0, 100, -1)).toBeNull();
    expect(stepPreview(0, 1, 100, -1)).toBe(0);
    expect(stepPreview(null, 98, 100, 1)).toBe(99);
    expect(stepPreview(99, 98, 100, 1)).toBe(99);
  });

  it("collapses back to nothing when a step lands on the authoritative index", () => {
    // Core already answered ahead of us — `null` means "confirmed", so
    // reconciliation needs no comparison anywhere else.
    expect(stepPreview(41, 42, 1_000, 1)).toBeNull();
  });

  it("stays inert without an authoritative anchor", () => {
    expect(stepPreview(null, null, 1_000, 1)).toBeNull();
    expect(stepPreview(null, undefined, 1_000, -1)).toBeNull();
  });

  it("stays inert in an empty listing", () => {
    expect(stepPreview(null, 0, 0, 1)).toBeNull();
  });
});
