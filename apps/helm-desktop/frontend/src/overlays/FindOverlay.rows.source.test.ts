/**
 * workspace-find-redesign task 3.3 — the declared layout of result rows:
 *
 * - Name, Location, Size and Modified sit on one grid shared by the column
 *   heads and every row, so the columns actually align;
 * - long names truncate inside their cell (ellipsis on the head, extension
 *   kept) and never widen the row;
 * - the results region is its own size container: as it narrows, Modified
 *   is dropped first, and only after that the Location column folds into a
 *   secondary line inside the Name cell — filename space is the last thing
 *   given up;
 * - the cursor row has its own treatment, separate from the match mark.
 */
import { readFileSync } from "node:fs";

import { describe, expect, it } from "vitest";

import { topLevelDeclarations } from "../jsxSourceTree";

const CSS = readFileSync(new URL("../styles/base.css", import.meta.url), "utf8").replace(
  /\/\*[\s\S]*?\*\//g,
  "",
);
const SOURCE = readFileSync(new URL("./FindOverlay.tsx", import.meta.url), "utf8");

function decl(cls: string): Record<string, string> {
  return topLevelDeclarations(CSS, cls);
}

/** Every `@container find-results (max-width: Npx) { … }` block, by width. */
function resultBreakpoints(): { width: number; body: string }[] {
  const out: { width: number; body: string }[] = [];
  for (const match of CSS.matchAll(/@container find-results \(max-width: ([0-9.]+)px\)\s*\{/g)) {
    let depth = 0;
    const open = CSS.indexOf("{", match.index!);
    for (let index = open; index < CSS.length; index += 1) {
      if (CSS[index] === "{") depth += 1;
      if (CSS[index] === "}") {
        depth -= 1;
        if (depth === 0) {
          out.push({ width: Number(match[1]), body: CSS.slice(open, index + 1) });
          break;
        }
      }
    }
  }
  return out;
}

/** Whether a rule in `body` whose selector list names `.cls` hides it. */
function hidesIn(body: string, cls: string): boolean {
  for (const match of body.matchAll(/([^{}]+)\{([^}]*)\}/g)) {
    const selectors = match[1]!.split(",").map((selector) => selector.trim());
    if (selectors.includes(`.${cls}`) && /display:\s*none/.test(match[2]!)) return true;
  }
  return false;
}

describe("aligned columns", () => {
  it("shares one grid between the column heads and the rows", () => {
    const head = decl("find-overlay__head");
    const hit = decl("find-overlay__hit");
    expect(head["display"]).toBe("grid");
    expect(hit["display"]).toBe("grid");
    expect(hit["grid-template-columns"]).toBe(head["grid-template-columns"]);
    const tracks = head["grid-template-columns"]!.replace(/\([^)]*\)/g, "").trim().split(/\s+/);
    expect(tracks, "icon, name, location, size, modified").toHaveLength(5);
    expect(SOURCE).toMatch(/<span>Name<\/span>/);
    expect(SOURCE).toMatch(/find-overlay__head-location[^>]*>Location</);
    expect(decl("find-overlay__hit-size")["text-align"]).toBe("right");
    expect(decl("find-overlay__hit-size")["font-variant-numeric"]).toBe("tabular-nums");
  });
});

describe("long names", () => {
  it("truncate the head with an ellipsis and keep the extension, inside the cell", () => {
    const name = decl("find-overlay__hit-name");
    expect(name["display"]).toBe("flex");
    expect(name["min-width"]).toBe("0");
    const head = decl("find-overlay__hit-name-head");
    expect(head["overflow"]).toBe("hidden");
    expect(head["text-overflow"]).toBe("ellipsis");
    expect(head["white-space"]).toBe("pre");
    expect(head["min-width"]).toBe("0");
    const tail = decl("find-overlay__hit-name-tail");
    expect(tail["flex"]).toBe("none");
    expect(tail["white-space"]).toBe("pre");
    for (const cls of ["find-overlay__hit-location", "find-overlay__hit-sub"]) {
      expect(decl(cls)["text-overflow"], cls).toBe("ellipsis");
      expect(decl(cls)["white-space"], cls).toBe("nowrap");
      expect(decl(cls)["overflow"], cls).toBe("hidden");
    }
  });
});

describe("narrowing results", () => {
  it("is measured on the results region itself", () => {
    expect(decl("find-overlay__results")["container"]).toBe("find-results / inline-size");
  });

  it("drops Modified first, then folds Location into the Name cell", () => {
    expect(decl("find-overlay__hit-sub")["display"], "no secondary line when wide").toBe("none");
    const points = resultBreakpoints();
    const modified = points.filter((p) => hidesIn(p.body, "find-overlay__hit-modified"));
    const location = points.filter((p) => hidesIn(p.body, "find-overlay__hit-location"));
    expect(modified.length).toBeGreaterThan(0);
    expect(location.length).toBeGreaterThan(0);
    const modifiedAt = Math.max(...modified.map((p) => p.width));
    const locationAt = Math.max(...location.map((p) => p.width));
    expect(modifiedAt, "Modified goes at a wider size than Location").toBeGreaterThan(locationAt);
    const fold = points.find((p) => p.width === locationAt)!;
    expect(fold.body).toMatch(/\.find-overlay__hit-sub\s*\{[^}]*display:\s*block/);
    // Heads follow the rows so every column keeps its header.
    expect(hidesIn(points.find((p) => p.width === modifiedAt)!.body, "find-overlay__head-modified")).toBe(true);
    expect(hidesIn(fold.body, "find-overlay__head-location")).toBe(true);
  });
});

describe("cursor versus match", () => {
  it("styles the cursor row on its own, apart from the match mark", () => {
    // The pane's cursor language: the brass cursor outline on the quiet
    // (inactive) selection fill, whose text pairs are the ordinary ones.
    const cursor = decl("find-overlay__hit--cursor");
    expect(cursor["background"]).toBe("var(--selection-bg-inactive)");
    expect(cursor["outline"]).toBe("2px solid var(--cursor-outline)");
    // The mark keeps its own gated fill, so it reads the same on the cursor
    // row — never the selection fill (the themes alias `--match-bg` to it).
    const mark = decl("find-overlay__hit-match");
    expect(mark["background"]).toBe("var(--accent)");
    expect(mark["color"]).toBe("var(--accent-ink)");
    expect(cursor["background"]).not.toBe(mark["background"]);
  });
});
