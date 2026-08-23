import { readFileSync } from "node:fs";

import { describe, expect, it } from "vitest";

const readRepoDoc = (name: string) =>
  readFileSync(new URL(`../../../../docs/${name}`, import.meta.url), "utf8").replace(
    /\s+/g,
    " ",
  );

describe("in-app drag-and-drop documentation", () => {
  it("documents the shipped user contract", () => {
    const userGuide = readRepoDoc("user-guide.md");
    const runningGuide = readRepoDoc("running-helm.md");

    for (const guide of [userGuide, runningGuide]) {
      expect(guide).toContain("opposite pane's current directory");
      expect(guide).toContain(
        "Normal and Ctrl-modified drops copy; Shift-modified drops move",
      );
      expect(guide).toContain("Ctrl wins when both are held");
      expect(guide).toContain("existing selection wins over the dragged row");
      expect(guide).toContain("When the selection is empty, the dragged row is used");
      expect(guide).toContain("F5/F6 remain the keyboard-equivalent paths");
      expect(guide).toContain("dropping on a child row does not target that child directory");
      expect(guide).toContain("same-pane, external, stale-tab, and stale-listing drops do no work");
      expect(guide).toContain("OS drag-out and drag-in are not supported");
    }
  });

  it("keeps drag and drop accepted when the final V2-b scope closes", () => {
    const plan = readRepoDoc("V2-PLAN.md");

    expect(plan).toContain("**In-app drag and drop: implemented and accepted.**");
    expect(plan).toContain("**V2-b: complete.**");
    expect(plan).not.toContain("**Still open:** in-app drag & drop");
  });
});
