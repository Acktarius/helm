import { readFileSync } from "node:fs";

import { describe, expect, it } from "vitest";

const main = readFileSync(new URL("../main.tsx", import.meta.url), "utf8");
const filePanel = readFileSync(new URL("../panel/FilePanel.tsx", import.meta.url), "utf8");

describe("live movement-key hold wiring", () => {
  it("releases one cached hold on keyup and all holds on blur", () => {
    expect(main).toContain("resolver.release(event)");
    expect(main).toContain('window.addEventListener("keyup", onKeyUp)');
    expect(main).toMatch(
      /window\.addEventListener\("blur",[\s\S]*?resolver\.reset\(\)/,
    );
  });

  it("routes the actual dispatched row count to viewport scrolling", () => {
    expect(main).toMatch(
      /onExecuted:\s*\(id, pane, rows\)\s*=>\s*handleExecutedCommand\(id, pane, \{ movementRows: rows \}\)/,
    );
    expect(main).toContain(
      "scrollExecutedPageViewport(id, pane, resolveActiveSide(), options.movementRows)",
    );
  });

  it("routes previews and refreshes into the pane resolved by core", () => {
    expect(main).toContain(
      "onWillExecute: (id, rows, discardQueued, inFlight, pane, replaceQueuedPreview) =>",
    );
    expect(main).toContain("const side = pane ?? resolveActiveSide()");
    expect(main).toContain("const tab = executedPaneTab(ws, pane)");
    expect(main).toContain("setStale(tab, (n) => n + 1)");
    expect(main).toContain(
      "previewCursorStep(side, rows ?? 1, replaceQueuedPreview)",
    );
    expect(main).toContain(
      'previewCursorAbsolute(side, "first", discardQueued ?? false, inFlightPreview)',
    );
    expect(main).toContain(
      'previewCursorAbsolute(side, "last", discardQueued ?? false, inFlightPreview)',
    );
    expect(filePanel).toContain("absolutePreview(");
    expect(filePanel).toContain("absolute: (edge, discardQueued, inFlight) =>");
  });
});
