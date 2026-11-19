import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const panel = readFileSync(new URL("./FilePanel.tsx", import.meta.url), "utf8");
const main = readFileSync(new URL("../main.tsx", import.meta.url), "utf8");

function checkboxMarkup(): string {
  const start = panel.indexOf('class="row__check"');
  expect(start, "row checkbox").toBeGreaterThanOrEqual(0);
  const icon = panel.indexOf("<EntryIcon", start);
  expect(icon, "checkbox precedes icon").toBeGreaterThan(start);
  return panel.slice(start - 80, icon);
}

describe("FilePanel row checkbox", () => {
  it("exposes a named checkbox using bounded display feedback over core state", () => {
    const markup = checkboxMarkup();
    expect(markup).toContain("<input");
    expect(markup).toContain('type="checkbox"');
    expect(markup).toContain("name=");
    expect(markup).toContain("aria-label=");
    expect(markup).toContain("checked={displayedSelected(entry().row,entry().index)}");
    expect(markup).not.toContain('aria-hidden="true"');
  });

  it("toggles exactly that row through core, activates the pane, and keeps scroller focus", () => {
    const markup = checkboxMarkup();
    expect(markup).toContain("event.stopPropagation()");
    expect(markup).toContain("event.preventDefault()");
    expect(markup).toContain("previewPointer(entry().index,{ctrl:false,shift:false},true)");
    expect(markup).toContain("scroller?.focus()");
    expect(panel).toContain("onRowToggle: (index: number) => void | Promise<boolean>");
    expect(panel).toContain("props.onRowToggle(index)");
    expect(main).toContain("pointerCheckboxPlan");
    expect(main).toContain("onRowToggle=");
    expect(main).toContain("routeCheckboxFromMouse");
  });

  it("does not turn modifiers into a range or launch on checkbox double-click", () => {
    const markup = checkboxMarkup();
    expect(markup).toContain("onDblClick");
    expect(markup).toMatch(/onDblClick=\{[\s\S]*?event\.stopPropagation\(\)/);
    expect(markup).not.toContain("select.range_to");
    expect(markup).not.toContain("props.onRowActivate");
    expect(markup).not.toContain("props.onRowClick");
  });
});
