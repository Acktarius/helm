/**
 * workspace-find-redesign task 3.4 — the results keep usable height, and
 * the title, status and actions stay reachable, at 1280×800, 1024×768, a
 * narrow (< 900px) dialog and enlarged text (root font ×1.5), read from the
 * declared stylesheet the way `FindOverlay.fit.source.test.ts` reads the
 * criteria budget (no DOM harness lays out CSS; the native captures confirm).
 *
 * Budget at a W×H client and root font F: the page area is the dialog's
 * clamped height minus the header, main tabs and footer bar (all in rem, so
 * they grow with text). On the Search page the results region spends it on
 * the narrow Criteria / Results bar (narrow only), its summary line, column
 * heads and local actions (fixed block sizes) and the hit list, which must
 * keep at least its declared minimum — four rows or more — at every case.
 * Every content region scrolls on its own, the results region included as
 * a last resort, and the dialog never outgrows the client width.
 */
import { readFileSync } from "node:fs";

import { describe, expect, it } from "vitest";

import { topLevelDeclarations } from "../jsxSourceTree";

const CSS = readFileSync(new URL("../styles/base.css", import.meta.url), "utf8").replace(
  /\/\*[\s\S]*?\*\//g,
  "",
);
const TOKENS = readFileSync(new URL("../styles/tokens.css", import.meta.url), "utf8");

interface Client {
  width: number;
  height: number;
  font: number;
}

function token(name: string): string {
  const value = TOKENS.match(new RegExp(`--${name}:\\s*([^;]+);`))?.[1]?.trim();
  expect(value, `token --${name}`).toBeDefined();
  return value!;
}

function splitArgs(args: string): string[] {
  const out: string[] = [];
  let depth = 0;
  let start = 0;
  for (let index = 0; index < args.length; index += 1) {
    if (args[index] === "(") depth += 1;
    if (args[index] === ")") depth -= 1;
    if (args[index] === "," && depth === 0) {
      out.push(args.slice(start, index));
      start = index + 1;
    }
  }
  out.push(args.slice(start));
  return out.map((arg) => arg.trim());
}

function px(value: string, at: Client): number {
  const text = value.trim();
  const variable = text.match(/^var\(--([\w-]+)\)$/);
  if (variable) return px(token(variable[1]!), at);
  const min = text.match(/^min\((.*)\)$/);
  if (min) return Math.min(...splitArgs(min[1]!).map((arg) => px(arg, at)));
  const calc = text.match(/^calc\((.*)\)$/);
  if (calc) {
    const [left, op, right] = calc[1]!.split(/\s+([+-])\s+/);
    return op === "+" ? px(left!, at) + px(right!, at) : px(left!, at) - px(right!, at);
  }
  const unit = text.match(/^(-?[0-9.]+)(px|rem|vh|vw)?$/);
  expect(unit, `a length: ${text}`).not.toBeNull();
  const amount = Number(unit![1]);
  switch (unit![2]) {
    case "rem":
      return amount * at.font;
    case "vh":
      return (amount * at.height) / 100;
    case "vw":
      return (amount * at.width) / 100;
    default:
      return amount;
  }
}

function decl(cls: string, prop: string): string {
  const value = topLevelDeclarations(CSS, cls)[prop];
  expect(value, `.${cls} declares ${prop}`).toBeDefined();
  return value!;
}

/** The narrow breakpoint: the ~900px `@container find-dialog` rule. */
const NARROW_AT = Number(
  [...CSS.matchAll(/@container find-dialog \(max-width: ([0-9.]+)px\)/g)]
    .map((match) => Number(match[1]))
    .find((width) => width >= 850 && width <= 950),
);

const CASES: Array<[string, Client]> = [
  ["1280×800", { width: 1280, height: 800, font: 16 }],
  ["1024×768", { width: 1024, height: 768, font: 16 }],
  ["narrow 860×700", { width: 860, height: 700, font: 16 }],
  ["1280×800, text ×1.5", { width: 1280, height: 800, font: 24 }],
  ["1024×768, text ×1.5", { width: 1024, height: 768, font: 24 }],
  ["narrow 860×700, text ×1.5", { width: 860, height: 700, font: 24 }],
];

function layout(at: Client) {
  const dialogWidth = px(decl("find-overlay", "width"), at);
  const dialogHeight = Math.min(
    px(decl("find-overlay", "height"), at),
    px(decl("find-overlay", "max-height"), at),
  );
  const page =
    dialogHeight -
    px(decl("find-overlay__header", "height"), at) -
    px(decl("find-overlay__tabs", "height"), at) -
    px(decl("find-overlay__footer-bar", "height"), at);
  const narrow = dialogWidth <= NARROW_AT;
  const fixed =
    (narrow ? px(decl("find-overlay__views", "height"), at) : 0) +
    px(decl("find-overlay__summary", "height"), at) +
    px(decl("find-overlay__head", "height"), at) +
    px(decl("find-overlay__result-actions", "height"), at);
  const list = px(decl("find-overlay__list", "min-height"), at);
  return { dialogWidth, page, narrow, fixed, list };
}

describe("results keep usable height", () => {
  it("declares a hit list minimum of at least four rows", () => {
    const at: Client = { width: 1280, height: 800, font: 16 };
    const row = px(token("row-height"), at);
    expect(px(decl("find-overlay__list", "min-height"), at)).toBeGreaterThanOrEqual(4 * row);
  });

  for (const [name, at] of CASES) {
    it(`at ${name}`, () => {
      const { page, fixed, list, dialogWidth, narrow } = layout(at);
      expect(dialogWidth, "the dialog fits the client width").toBeLessThanOrEqual(at.width - 2 * 16);
      if (name.startsWith("narrow")) expect(narrow, "the narrow case really is narrow").toBe(true);
      expect(fixed + list, `results need ${fixed + list}px of ${page}px`).toBeLessThanOrEqual(page);
    });
  }
});

describe("enlarged text", () => {
  it("widens the criteria column with the text (rem), so its fields keep their room", () => {
    const wide = topLevelDeclarations(CSS, "find-overlay")["--find-criteria-width"];
    expect(wide, "the criteria column width is declared on the dialog").toMatch(/rem$/);
    const narrowerAt1000 = [...CSS.matchAll(/--find-criteria-width:\s*([^;]+);/g)].map((match) => match[1]!.trim());
    expect(narrowerAt1000.length).toBeGreaterThanOrEqual(2);
    for (const value of narrowerAt1000) expect(value, "every criteria width scales with text").toMatch(/rem$/);
    // At the standard size the column keeps the design's ~300px.
    expect(px(wide!, { width: 1280, height: 800, font: 16 })).toBe(300);
  });
});

describe("title, status and actions stay reachable", () => {
  it("never shrinks the chrome and scrolls every content region", () => {
    for (const cls of [
      "find-overlay__header",
      "find-overlay__tabs",
      "find-overlay__footer-bar",
      "find-overlay__summary",
      "find-overlay__head",
      "find-overlay__result-actions",
    ]) {
      expect(decl(cls, "flex"), `${cls} never shrinks`).toBe("none");
    }
    for (const cls of ["find-overlay__criteria", "find-overlay__settings", "find-overlay__list", "find-overlay__results"]) {
      expect(decl(cls, "overflow-y"), `${cls} scrolls on its own`).toBe("auto");
    }
    // Local actions never wrap into a second, unbudgeted line.
    expect(decl("find-overlay__result-actions", "flex-wrap")).toBe("nowrap");
    // The dialog clips; nothing inside it can widen the document.
    expect(topLevelDeclarations(CSS, "shell-overlay")["overflow"]).toBe("hidden");
    expect(decl("find-overlay", "max-height")).toMatch(/calc\(100vh/);
  });
});
