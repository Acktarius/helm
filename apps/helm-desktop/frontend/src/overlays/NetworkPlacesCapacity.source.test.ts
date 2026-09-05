import { readFileSync } from "node:fs";
import { expect, it } from "vitest";
const component = readFileSync(new URL("./NetworkPlaces.tsx", import.meta.url), "utf8");
it("retains the known-capacity bar and leaves unknown capacity indeterminate", () => {
  expect(component).toContain("item().capacityCopy");
  expect(component).toContain("item().usedRatio != null");
  expect(component).toContain('data-testid="location-space-track"');
  expect(component).toContain('data-testid="location-space-fill"');
  expect(component).toContain("(item().usedRatio ?? 0) * 100");
});
