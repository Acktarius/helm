import { readFileSync } from "node:fs";

import { describe, expect, it } from "vitest";

const readRepoDoc = (name: string) =>
  readFileSync(new URL(`../../../../../docs/${name}`, import.meta.url), "utf8");

describe("context-menu documentation status", () => {
  it("documents the shipped user and operator paths", () => {
    expect(readRepoDoc("user-guide.md")).toContain("Right-click a file row");
    expect(readRepoDoc("running-helm.md")).toContain("### Desktop file context menu");
  });

  it("marks only the context menu accepted in V2-b", () => {
    const plan = readRepoDoc("V2-PLAN.md");
    expect(plan).toContain("**Context menu: implemented and accepted.**");
    expect(plan).toContain("**In-app drag and drop: implemented and accepted.**");
    expect(plan).toContain("F1 live-keymap help");
    expect(plan).toMatch(/final mouse-only and\s+keyboard-only V2-b acceptance/);
    expect(plan).not.toContain("**V2-b: complete.**");
  });
});
