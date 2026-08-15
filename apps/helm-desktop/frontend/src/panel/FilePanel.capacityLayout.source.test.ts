import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const panel = readFileSync(new URL("./FilePanel.tsx", import.meta.url), "utf8");
const styles = readFileSync(new URL("../styles/base.css", import.meta.url), "utf8");
const webkit = readFileSync(new URL("../../e2e/pane-capacity.spec.ts", import.meta.url), "utf8");

function ruleBody(selector: string): string {
  const start = styles.indexOf(selector);
  if (start < 0) return "";
  const open = styles.indexOf("{", start);
  const close = styles.indexOf("}", open);
  return open < 0 || close < 0 ? "" : styles.slice(open + 1, close);
}

describe("FilePanel capacity responsive layout", () => {
  it("keeps a fixed strip between live chrome and quick filter, outside rows", () => {
    const chrome = panel.indexOf('<Show when={chrome()}>');
    const capacity = panel.indexOf('class="panel__capacity"');
    const filter = panel.indexOf('class="panel__filter"');
    const scroller = panel.indexOf('class="panel__scroller"');

    expect(chrome).toBeGreaterThanOrEqual(0);
    expect(capacity).toBeGreaterThan(chrome);
    expect(filter).toBeGreaterThan(capacity);
    expect(scroller).toBeGreaterThan(filter);
    expect(ruleBody(".panel__capacity")).toMatch(/flex:\s*0 0 var\(--space-6\)/);
    expect(ruleBody(".panel__capacity")).toMatch(/height:\s*var\(--space-6\)/);
  });

  it("hides only the used phrase at the existing pane container threshold", () => {
    expect(styles).toContain("@container file-pane (max-width: 30rem)");
    const containerStart = styles.indexOf("@container file-pane (max-width: 30rem)");
    const containerTail = styles.slice(containerStart);
    expect(containerTail).toMatch(/\.panel__capacity-used\s*\{[^}]*display:\s*none/s);
    expect(containerTail).not.toMatch(/\.panel__capacity(?:-track|-free)?\s*\{[^}]*display:\s*none/s);
    expect(styles).not.toMatch(/@media[^\{]*max-width[^\{]*\{[^}]*\.panel__capacity/s);
    expect(panel).toMatch(/class="panel__capacity-used">[\s\S]*class="panel__capacity-separator"[\s\S]*<span class="panel__capacity-free">/);
  });

  it("keeps breadcrumb buttons on one line inside the horizontal scroller", () => {
    const buttons = ruleBody(".panel__breadcrumbs button");
    expect(buttons).toMatch(/flex:\s*0 0 auto/);
    expect(buttons).toMatch(/white-space:\s*nowrap/);
    expect(styles).toMatch(/\.panel__breadcrumbs\s*\{[^}]*overflow-x:\s*auto/s);
  });

  it("keeps the pane meter fill static", () => {
    const fill = ruleBody(".panel__capacity-fill");
    expect(fill).toMatch(/transition:\s*none/);
    expect(fill).toMatch(/animation:\s*none/);
    expect(fill).not.toMatch(/transition:\s*width/);
  });

  it("proves both strips align and the narrow pane keeps meter plus free copy in WebKit", () => {
    expect(webkit).toContain('getByTestId("pane-separator")');
    expect(webkit).toContain("new PointerEvent");
    expect(webkit).toContain("30 * 16");
    expect(webkit).toContain('locator(".panel__capacity-used")');
    expect(webkit).toContain('locator(".panel__capacity-free")');
    expect(webkit).toContain("knownLayout[0]!.stripHeight");
    expect(webkit).toContain("narrowLayout.left.filterTop");
    expect(webkit).toContain("breadcrumbScrollWidth");
    expect(webkit).toContain("breadcrumbButtonHeights");
  });
});
