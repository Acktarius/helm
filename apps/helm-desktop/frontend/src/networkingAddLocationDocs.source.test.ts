import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const doc = (relative: string) =>
  readFileSync(new URL(relative, import.meta.url), "utf8");

describe("add network location documentation", () => {
  it("documents the shipped unified manual and discovered routes", () => {
    const guide = doc("../../../../docs/user-guide.md");
    const plan = doc("../../../../docs/networking-plan.md");

    for (const required of [
      "**Add network location**",
      "explicit **SFTP** or **SMB** selector",
      "address is optional",
      "only non-secret connection data",
      "password stays in the later explicit Connect",
      "correlated mounted SMB row still opens directly",
    ]) {
      expect(guide).toContain(required);
    }

    expect(plan).toContain("`AddNetworkLocationOverlay.tsx`");
    expect(plan).toContain("one typed **Add network location** dialog");
    expect(plan).toContain("connection manager remains the place to edit, connect, disconnect");
    expect(plan).not.toContain("The connection manager form remains canonical");
    expect(plan).not.toContain("unmounted SMB opens the assisted-mount dialog");
  });
});
