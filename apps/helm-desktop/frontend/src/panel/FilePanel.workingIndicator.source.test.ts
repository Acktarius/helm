import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const source = readFileSync(new URL("./FilePanel.tsx", import.meta.url), "utf8");

describe("FilePanel working indicator wiring", () => {
  it("shows the indicator only when panelWorkingIndicator(state()) is true, reusing the existing indeterminate bar", () => {
    expect(source).toContain("panelWorkingIndicator(state())");
    expect(source).toContain('class="progress-strip__track');
    expect(source).toContain("progress-strip__bar--indeterminate");
    // Not a new animation vocabulary: no bespoke keyframes/animation class
    // introduced by this component.
    expect(source).not.toMatch(/animation:\s*panel-progress/);
  });

  it("names the indicator with the pane test-id convention", () => {
    expect(source).toContain("paneProgressTestId(props.side)");
  });

  it("places the indicator in the pane chrome next to the existing status region, not inside the row scroller", () => {
    const status = source.indexOf('class="panel__status"');
    const progress = source.indexOf("paneProgressTestId(props.side)");
    const sort = source.indexOf('class="panel__sort"');
    const scroller = source.indexOf('class="panel__scroller"');
    expect(status).toBeGreaterThanOrEqual(0);
    expect(progress).toBeGreaterThan(status);
    expect(progress).toBeLessThan(sort);
    expect(progress).toBeLessThan(scroller);
  });
});
