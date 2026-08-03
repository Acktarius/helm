import { describe, expect, it } from "vitest";

import { overlaysAutorunSucceeded } from "./autorun-proof";

describe("overlaysAutorunSucceeded", () => {
  it("passes when the hotlist grew", () => {
    expect(overlaysAutorunSucceeded(0, 1)).toBe(true);
    expect(overlaysAutorunSucceeded(2, 3)).toBe(true);
  });

  it("fails when the count did not grow (dialog-only / no-op execute)", () => {
    expect(overlaysAutorunSucceeded(0, 0)).toBe(false);
    expect(overlaysAutorunSucceeded(1, 1)).toBe(false);
    expect(overlaysAutorunSucceeded(2, 1)).toBe(false);
  });
});
