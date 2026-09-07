import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const panel = readFileSync(new URL("./FilePanel.tsx", import.meta.url), "utf8");
const styles = readFileSync(new URL("../styles/base.css", import.meta.url), "utf8");
const webkit = readFileSync(new URL("../../e2e/pane-capacity.spec.ts", import.meta.url), "utf8");

function ruleBody(selector: string): string {
  const start = styles.indexOf(`${selector} {`);
  if (start < 0) return "";
  const open = styles.indexOf("{", start);
  const close = styles.indexOf("}", open);
  return open < 0 || close < 0 ? "" : styles.slice(open + 1, close);
}

describe("FilePanel capacity responsive layout", () => {
  it("keeps a fixed footer below the listing, with capacity inside it", () => {
    const footer = panel.indexOf('class="panel__footer"');
    const capacity = panel.indexOf('class="panel__capacity"');
    const scroller = panel.indexOf('class="panel__scroller"');
    const filter = panel.indexOf('class="panel__filter"');

    expect(footer).toBeGreaterThanOrEqual(0);
    expect(capacity).toBeGreaterThan(footer);
    expect(footer).toBeGreaterThan(scroller);
    expect(scroller).toBeGreaterThan(filter);
    expect(ruleBody(".panel__footer")).toMatch(/flex:\s*0 0 36px/);
    expect(ruleBody(".panel__footer")).toMatch(/height:\s*36px/);
  });

  it("hides only the optional total phrase at the existing pane container threshold", () => {
    expect(styles).toContain("@container file-pane (max-width: 30rem)");
    const containerStart = styles.indexOf("@container file-pane (max-width: 30rem)");
    const containerTail = styles.slice(containerStart);
    expect(containerTail).toMatch(/\.panel__capacity-used\s*\{[^}]*display:\s*none/s);
    expect(containerTail).not.toMatch(/\.panel__capacity(?:-track|-free)?\s*\{[^}]*display:\s*none/s);
    expect(styles).not.toMatch(/@media[^\{]*max-width[^\{]*\{[^}]*\.panel__capacity/s);
    expect(panel).toMatch(/class="panel__capacity-free">\{capacity\(\)\.freeCopy\}/);
    expect(panel).toMatch(/class="panel__capacity-used"> of \{capacity\(\)\.totalCopy\}/);
    expect(panel).not.toContain("panel__capacity-separator");
  });

  it("keeps breadcrumb buttons on one line inside the horizontal scroller", () => {
    const buttons = ruleBody(".panel__breadcrumbs button");
    expect(buttons).toMatch(/flex:\s*0 0 auto/);
    expect(buttons).toMatch(/white-space:\s*nowrap/);
    expect(buttons).toMatch(/height:\s*calc\(var\(--chrome-icon\)/);
    expect(styles).toMatch(/\.panel__breadcrumbs\s*\{[^}]*overflow-x:\s*auto/s);
  });

  it("keeps the pane meter fill static", () => {
    const fill = ruleBody(".panel__capacity-fill");
    expect(fill).toMatch(/transition:\s*none/);
    expect(fill).toMatch(/animation:\s*none/);
    expect(fill).not.toMatch(/transition:\s*width/);
  });

  it("proves both footers align and the narrow pane keeps meter plus free copy in WebKit", () => {
    expect(webkit).toContain('getByTestId("pane-separator")');
    expect(webkit).toContain("new PointerEvent");
    expect(webkit).toContain("30 * 16");
    expect(webkit).toContain('locator(".panel__capacity-used")');
    expect(webkit).toContain('locator(".panel__capacity-free")');
    expect(webkit).toContain("knownLayout[0]!.stripHeight");
    expect(webkit).toContain("narrowLayout.left.filterTop");
    expect(webkit).toContain("breadcrumbScrollWidth");
    expect(webkit).toContain("breadcrumbButtonHeights");
    expect(webkit).toContain("inFooter");
  });
});
