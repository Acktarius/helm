import { describe, expect, it } from "vitest";

import { inactiveSide, paneShowsQuickView } from "./quickview";

describe("quick-view pane arithmetic", () => {
  it("renders in the inactive pane only while enabled", () => {
    expect(paneShowsQuickView(true, "right", "left")).toBe(true);
    expect(paneShowsQuickView(true, "left", "left")).toBe(false);
    expect(paneShowsQuickView(false, "right", "left")).toBe(false);
    expect(paneShowsQuickView(true, "left", "right")).toBe(true);
  });

  it("inactiveSide flips the active side", () => {
    expect(inactiveSide("left")).toBe("right");
    expect(inactiveSide("right")).toBe("left");
  });
});

/**
 * Review F6b: the rewrite dropped the old controller suite; the behavior
 * that suite pinned lives elsewhere now (filePreview.test.ts for windows /
 * errors), but two shell guarantees deserve their own pins:
 */
import { readFileSync } from "node:fs";

describe("quick-view shell guarantees (source pins)", () => {
  const pane = readFileSync(new URL("./QuickViewPane.tsx", import.meta.url), "utf8");
  const main = readFileSync(new URL("../main.tsx", import.meta.url), "utf8");
  const compact = (t: string) => t.replace(/\s+/g, "");

  it("is inactive-pane content, never a modal: no dialog, no chord suppression", () => {
    expect(pane).not.toContain("<dialog");
    expect(pane).not.toContain("showModal");
    // No suppression wiring — prose may mention the word; imports may not.
    expect(pane).not.toContain('from "./suppress"');
    expect(pane).not.toContain("shouldSuppressChords");
    // And the shell's suppression set never consults quick-view state.
    const suppressBlock = main.slice(
      main.indexOf("shouldSuppressChords({"),
      main.indexOf("})", main.indexOf("shouldSuppressChords({")),
    );
    expect(suppressBlock).not.toContain("quickView");
  });

  it("the toggle resets the reload revision instead of bumping it", () => {
    expect(compact(main)).toContain(
      'if(id==="view.quick_toggle"){setQuickViewRevision(0);voidrefetch();return;}',
    );
    expect(compact(main)).toContain(
      "if(quickViewEnabled()){setQuickViewRevision((n)=>n+1);}",
    );
  });

  it("retries while the session is missing, so a restored session heals", () => {
    expect(compact(pane)).toContain("if(!snap().missing)return;");
    expect(compact(pane)).toContain("controller.attachDebounced()");
  });
});
