/**
 * Shape of the overall / current-file regions and the tab count chips against
 * `design/workspace-refresh/operations-details.png` (task 9.2,
 * `workspace-operations-redesign`).
 *
 * Truthfulness itself is unit-tested in `transferDetails.test.ts`; what this
 * file locks is the wiring the mockup requires — that the fourth stat exists
 * and is bound to the presentation's own total, that the current-file region
 * shows *its own* percentage rather than reusing the overall one, and that
 * the tab counts render as chips.
 */
import { readFileSync } from "node:fs";

import { describe, expect, it } from "vitest";

const component = readFileSync(new URL("./TransferDetails.tsx", import.meta.url), "utf8");
const styles = readFileSync(new URL("../styles/base.css", import.meta.url), "utf8");

const statsBlock = component.slice(
  component.indexOf("transfer-details__stats"),
  component.indexOf("</dl>"),
);
const currentFileSection = component.slice(
  component.indexOf('aria-label={presented().currentFile.label}'),
  component.indexOf("transfer-details__tabs-block"),
);
const tabsBlock = component.slice(
  component.indexOf("transfer-details__tabs-block"),
  component.indexOf("transfer-details__files"),
);

describe("overall region — four stats, value above label", () => {
  it("renders the mockup's fourth stat from the presentation's own total work", () => {
    const entries = statsBlock.match(/<dt>/g) ?? [];
    expect(entries.length, `stats block rendered ${entries.length} entries`).toBe(4);
    expect(statsBlock).toContain("Transfer speed");
    expect(statsBlock).toContain("Remaining");
    expect(statsBlock).toContain("Elapsed");
    expect(statsBlock).toContain("<dt>Total</dt>");
    expect(statsBlock).toContain("presented().totalWork");
  });

  it("gives every stat the same Unavailable fallback rather than an invented number", () => {
    const values = statsBlock.match(/<dd>[^<]*\{[^}]*\}<\/dd>/g) ?? [];
    expect(values.length).toBe(4);
    for (const value of values) {
      expect(value, `${value} must fall back to Unavailable`).toContain('?? "Unavailable"');
    }
  });

  it("stacks each stat's value above its label, centred, with the column hairlines kept", () => {
    const stats = styles.slice(styles.indexOf(".transfer-details__stats {"));
    expect(stats).toMatch(/grid-template-columns:\s*repeat\(4,/);
    const cell = stats.slice(stats.indexOf(".transfer-details__stats > div {"));
    expect(cell).toMatch(/flex-direction:\s*column-reverse;/);
    expect(cell).toMatch(/align-items:\s*center;/);
    expect(cell).toMatch(/border-inline-start:\s*1px solid var\(--border-subtle\);/);
  });
});

describe("current file region — its own percentage, never the overall one", () => {
  it("shows the file percentage beside the filename and again with the file bytes", () => {
    const nameLine = currentFileSection.slice(
      currentFileSection.indexOf("transfer-details__current-line"),
      currentFileSection.indexOf("transfer-details__track"),
    );
    expect(nameLine).toContain("transfer-details__current-name");
    expect(nameLine).toContain("transfer-details__percent");
    expect(nameLine).toContain("currentFilePercentText()");
    const bytesLine = currentFileSection.slice(currentFileSection.indexOf("currentFile.bytesText"));
    expect(bytesLine, "the file bytes line must carry the file percentage too").toContain(
      "currentFilePercentText",
    );
  });

  it("derives that percentage from the current-file track alone", () => {
    const at = component.indexOf("const currentFilePercentText");
    expect(at).toBeGreaterThan(-1);
    const accessor = component.slice(at, at + 260);
    expect(accessor).toContain("presented().currentFile");
    expect(accessor).not.toContain("overall");
  });

  it("never reads the overall track inside the current-file region", () => {
    expect(currentFileSection).not.toContain("overall.percent");
    expect(currentFileSection).not.toContain("presented().overall");
  });

  it("keeps the finalizing phase note instead of a frozen filename", () => {
    expect(currentFileSection).toContain("currentFile.phaseNote");
  });
});

describe("Files / Issues tabs — count chips", () => {
  it("renders each tab's count as a chip while the accessible name keeps the full label", () => {
    expect(tabsBlock).toContain("transfer-details__tab-count");
    expect(tabsBlock).toContain("aria-label={filesTabLabel(filesTotal())}");
    expect(tabsBlock).toContain("aria-label={issuesTabLabel(issuesTotal())}");
    const chips = tabsBlock.match(/transfer-details__tab-count/g) ?? [];
    expect(chips.length, "both tabs need a count chip").toBe(2);
  });

  it("styles the chip as a pill that reads as selected on the active tab", () => {
    const chip = styles.slice(styles.indexOf(".transfer-details__tab-count {"));
    expect(chip).toMatch(/border-radius:\s*999px;/);
    expect(styles).toContain(".transfer-details__tab--active .transfer-details__tab-count");
  });
});
