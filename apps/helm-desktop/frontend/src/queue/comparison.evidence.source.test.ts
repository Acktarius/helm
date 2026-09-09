import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

const comparison = join(
  dirname(fileURLToPath(import.meta.url)),
  "../../../../../design/workspace-refresh/evidence/workspace-operations-redesign/comparison.md",
);

describe("workspace-operations-redesign comparison evidence", () => {
  it("names the four mockups and records unresolved visual differences", () => {
    const md = readFileSync(comparison, "utf8");
    for (const mockup of [
      "operations-single.png",
      "operations-two.png",
      "operations-queue.png",
      "operations-details.png",
    ]) {
      expect(md, `comparison.md must name ${mockup}`).toContain(mockup);
    }
    expect(md).toMatch(/## Unresolved visual differences/i);
    expect(md).toContain("Details / Pause-Resume-Review / Cancel");
    expect(md).toContain("FileOutcomeRow");
    expect(md).toContain("e2e-results.json");
    expect(md).toContain("JobErrors");
    expect(md).toMatch(/1024.?768/);
    expect(md).toContain("check:contrast");
    expect(md).toContain("aria-controls");
  });
});
