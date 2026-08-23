import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const fixtureSource = readFileSync(
  new URL("../e2e/helpers/fixture.ts", import.meta.url),
  "utf8",
);
const dragHelperSource = readFileSync(
  new URL("../e2e/helpers/drag.ts", import.meta.url),
  "utf8",
);

describe("packaged WebKit in-app drag acceptance contract", () => {
  it("builds discriminating runtime fixtures in separate source and destination directories", () => {
    expect(fixtureSource).toContain("export interface DragDropFixture");
    expect(fixtureSource).toContain("createDragDropFixture");
    expect(fixtureSource).toContain("randomUUID");
    expect(fixtureSource).toContain("sourceDir");
    expect(fixtureSource).toContain("destinationDir");
    expect(fixtureSource).toContain("sourceFiles");
    expect(fixtureSource).toContain("contents: Buffer");
  });

  it("drives the production DOM through one native HTML drag lifecycle", () => {
    for (const eventName of ["dragstart", "dragenter", "dragover", "drop", "dragend"]) {
      expect(dragHelperSource).toContain(`"${eventName}"`);
    }
    expect(dragHelperSource).toContain("new DataTransfer()");
    expect(dragHelperSource).toContain("ctrlKey");
    expect(dragHelperSource).toContain("shiftKey");
    expect(dragHelperSource).not.toMatch(/sendCoreCommand|coreCommands|dispatch_command|invoke\(/);
    expect(dragHelperSource).not.toMatch(/writeFile|copyFile|rename\(|rm\(/);
    expect(dragHelperSource).not.toMatch(/waitForTimeout|setTimeout/);
  });
});
