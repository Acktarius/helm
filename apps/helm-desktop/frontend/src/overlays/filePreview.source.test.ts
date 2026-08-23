import { readFileSync } from "node:fs";

import { describe, expect, it } from "vitest";

/**
 * Source-shape audit for the shared file preview (first-class-file-preview
 * task 2.3): the fetch discipline that keeps two shipped bug classes from
 * regressing here —
 * - manual-tick repaints that freeze when background work lands (the find
 *   footer), and
 * - per-event fetches whose latest-wins guards livelock under bursts (the
 *   blanking pane).
 * The unit tests prove behavior; this pins the wiring so a refactor cannot
 * quietly reintroduce the pattern with tests still green on fakes.
 */
const controller = readFileSync(new URL("./filePreview.ts", import.meta.url), "utf8");
const component = readFileSync(new URL("./FilePreview.tsx", import.meta.url), "utf8");

const compact = (s: string) => s.replace(/\s+/g, "");

describe("file-preview fetch discipline (source audit)", () => {
  it("controller commits notify subscribers — never bare state writes", () => {
    expect(controller).toContain("function commit(next: FilePreviewSnapshot): void {");
    expect(compact(controller)).toContain("state=next;for(constlisteneroflisteners)listener();");
    // Every state replacement outside commit() itself is a commit call.
    const bareWrites = controller
      .split("\n")
      .filter((line) => /^\s*state = /.test(line) && !line.includes("state = next"));
    expect(bareWrites).toEqual([]);
  });

  it("all fetch work is serialized through one chain with a trailing viewport", () => {
    expect(compact(controller)).toContain("letchain:Promise<void>=Promise.resolve();");
    expect(compact(controller)).toContain("construn=chain.then(");
    expect(compact(controller)).toContain("if(fetchActive){queuedViewport=viewport;return;}");
    expect(compact(controller)).toContain(
      "constviewport=queuedViewport;queuedViewport=null;",
    );
  });

  it("every landed window passes the generation guard", () => {
    const guards = controller.match(/gen !== generation\) return;/g) ?? [];
    expect(guards.length).toBeGreaterThanOrEqual(2);
    expect(compact(controller)).toContain("constgen=++generation;");
  });

  it("the component repaints from a subscription, not manual ticks alone", () => {
    expect(compact(component)).toContain(
      "onCleanup(props.controller.subscribe(()=>setTick((n)=>n+1)));",
    );
    expect(compact(component)).toContain("onScroll={onScroll}");
    expect(compact(component)).toContain("props.controller.ensureWindow(currentViewport())");
  });

  it("the scroller virtualizes over totalRows with the preview row token", () => {
    expect(compact(component)).toContain("height:`${snap().totalRows*rowHeight()}px`");
    expect(compact(component)).toContain(
      "transform:`translateY(${(held()?.offset??0)*rowHeight()}px)`",
    );
    expect(component).toContain("--preview-row-height");
  });
});
