import { readFileSync } from "node:fs";
import { expect, it } from "vitest";

const source = readFileSync(
  new URL("../e2e/in-app-drag-drop.spec.ts", import.meta.url),
  "utf8",
);

it("identifies the newly added move job and waits for that job to complete", () => {
  expect(source).toContain("moveJobIdsBefore");
  expect(source).toContain("moveJobIdsAfter");
  expect(source).toContain("newMoveJobIds");
  expect(source).toContain("expect(newMoveJobIds).toHaveLength(1)");
  expect(source).toContain(".job-panel__verb");
  expect(source).toContain('toHaveText("move")');
  expect(source).toContain('data-job-state", "Completed"');
});
