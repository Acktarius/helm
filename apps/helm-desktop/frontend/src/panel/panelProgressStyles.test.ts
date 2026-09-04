import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const styles = readFileSync(new URL("../styles/base.css", import.meta.url), "utf8");

function ruleBody(selector: string): string {
  const start = styles.indexOf(`${selector} {`);
  expect(start, `${selector} exists in base.css`).toBeGreaterThanOrEqual(0);
  const open = styles.indexOf("{", start);
  const close = styles.indexOf("}", open);
  return styles.slice(open + 1, close);
}

describe("panel working-indicator layout in a column flex parent (review defect #1)", () => {
  // `.panel` is `display: flex; flex-direction: column` (base.css ~652).
  // The shared `.progress-strip__track` rule was written for a row layout
  // and sets `flex: 1` (i.e. `flex: 1 1 0%`) with no explicit height — in a
  // column parent that grows *height* from a zero basis, so without an
  // override the indicator and `.panel__scroller` (also `flex: 1`) split
  // the pane's free vertical space roughly 50/50 instead of staying a thin
  // strip. `.find-overlay__progress` guards against the identical main-axis
  // hazard with `flex: none`.
  it("keeps .panel__progress a fixed-height strip, not a flex-grow region", () => {
    const body = ruleBody(".panel__progress");
    expect(body).toMatch(/flex:\s*none/);
  });

  // Cross-axis half (review round 2): `.panel__progress` has *inline*
  // margins (`margin: 0 var(--space-3) var(--space-1)`), unlike
  // `.find-overlay__progress`'s block-only `margin-block`. Pairing inline
  // margins with `width: 100%` over-constrains the cross axis — the margin
  // box becomes `100% + 2 × --space-3` inside a `100%` container line, and
  // nothing in `.panel`/`.pane` clips it, so the indicator overflows into
  // the neighbouring pane. With no `width` declared, `flex: none` leaves
  // the cross size `auto`, and `align-items: stretch` sizes the margin box
  // to the line instead — the gutter this rule actually wants.
  it("does not pair its inline margins with width: 100% — that combination overflows the pane", () => {
    const body = ruleBody(".panel__progress");
    expect(body).toMatch(/margin:\s*0\s+var\(--space-3\)\s+var\(--space-1\)/);
    expect(body).not.toMatch(/width\s*:/);
  });
});
