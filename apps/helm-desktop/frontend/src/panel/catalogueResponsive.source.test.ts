/**
 * Catalogue responsiveness, theming and motion (task 5.4).
 *
 * The pane is the container, not the viewport: a 25% split at 1280×800 and a
 * 50% split at 1024×768 are the same width problem, so the narrow rules key
 * off the pane's own container query exactly as the file pane's do.
 */
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const styles = readFileSync(new URL("../styles/base.css", import.meta.url), "utf8");
const tokens = readFileSync(new URL("../styles/tokens.css", import.meta.url), "utf8");
const panel = readFileSync(new URL("./CataloguePanel.tsx", import.meta.url), "utf8");
const evidence = readFileSync(
  new URL("../../../../../design/workspace-refresh/evidence/workspace-network-browser/README.md", import.meta.url),
  "utf8",
);

/** The catalogue's slice of the pane container query, at the narrow breakpoint. */
function narrowRules(): string {
  const start = styles.indexOf("@container file-pane (max-width: 30rem) {\n  .catalogue");
  expect(start).toBeGreaterThan(-1);
  let depth = 0;
  for (let index = start; index < styles.length; index += 1) {
    if (styles[index] === "{") depth += 1;
    if (styles[index] === "}") {
      depth -= 1;
      if (depth === 0) return styles.slice(start, index + 1);
    }
  }
  throw new Error("unterminated container block");
}

describe("narrow pane splits", () => {
  it("keeps Name and Status and drops the Type column into the name's second line", () => {
    const rules = narrowRules();
    expect(rules).toMatch(/\.catalogue__type\s*\{[^}]*display:\s*none/s);
    // The header cell must carry the column class too, or hiding the column
    // leaves four header cells over three body cells.
    // The header cell keeps the column class; only its wording follows the view.
    expect(panel).toContain('<th scope="col" class="catalogue__type">');
    expect(panel).toContain("catalogueTypeHeading(");
    expect(panel).toContain('<td class="catalogue__type" title={catalogueTypeScheme(row)}>');
    // `display: block` on a table cell would break the grid the column needs,
    // so the truncation group must not claim this class.
    expect(styles).not.toMatch(/\.catalogue__share-name,\s*\.catalogue__type\s*\{[^}]*display:\s*block/s);
    expect(rules).toMatch(/\.catalogue__secondary--protocol\s*\{[^}]*display:\s*block/s);
    // Name and Status are the two that must survive.
    expect(rules).not.toMatch(/\.catalogue__name\s*\{[^}]*display:\s*none/s);
    expect(rules).not.toMatch(/\.catalogue__state\s*\{[^}]*display:\s*none/s);
    expect(rules).not.toMatch(/\.catalogue__share-name\s*\{[^}]*display:\s*none/s);
  });

  it("gives search its own row and folds the secondary tools into one overflow", () => {
    const rules = narrowRules();
    // The filter now shares the header line (N02) and the host line (N03);
    // both must still hand it a full row of its own when the pane is narrow.
    expect(rules).toMatch(/\.catalogue__host\s*\{[^}]*flex-wrap:\s*wrap/s);
    expect(rules).toMatch(/\.catalogue__host-tools\s*\{[^}]*flex-wrap:\s*wrap/s);
    expect(panel).toContain("{filterField()}");
    expect(rules).toMatch(/\.catalogue__filter\s*\{[^}]*order:\s*1/s);
    expect(rules).toMatch(/\.catalogue__filter\s*\{[^}]*flex:\s*1\s*0\s*100%/s);
    // Wide: the group dissolves into the toolbar. Narrow: one trigger owns it,
    // so the tools are moved rather than deleted.
    expect(styles).toMatch(/\.catalogue__overflow\s*\{[^}]*display:\s*contents/s);
    expect(styles).toMatch(/\.catalogue__overflow-trigger\s*\{[^}]*display:\s*none/s);
    expect(rules).toMatch(/\.catalogue__overflow-trigger\s*\{[^}]*display:\s*inline-flex/s);
    expect(rules).toMatch(/\.catalogue__overflow-items\s*\{[^}]*display:\s*none/s);
    expect(rules).toMatch(/\.catalogue__overflow-items\[data-open="true"\]\s*\{[^}]*display:\s*flex/s);
    expect(panel).toContain('data-testid="catalogue-overflow"');
    expect(panel).toContain('class="catalogue__overflow-items"');
  });

  it("never lets a catalogue pane push the workspace sideways", () => {
    const base = styles.match(/\.catalogue\s*\{[^}]*\}/s)?.[0] ?? "";
    expect(base).toContain("min-width: 0");
    expect(base).toContain("overflow: auto");
    expect(styles).toMatch(/\.catalogue__table\s*\{[^}]*table-layout:\s*fixed/s);
    expect(styles).toMatch(/\.catalogue__name[^{]*\{[^}]*text-overflow:\s*ellipsis/s);
  });
});

describe("long names, addresses and identifiers", () => {
  it("truncates row text but wraps the full value where it can be read and copied", () => {
    expect(styles).toMatch(/\.catalogue__detail-address\s*\{[^}]*overflow-wrap:\s*anywhere/s);
    expect(styles).toMatch(/\.mount-choice__option-detail\s*\{[^}]*overflow-wrap:\s*anywhere/s);
    expect(styles).toMatch(/\.mount-choice__address\s*\{[^}]*overflow-wrap:\s*anywhere/s);
    // The truncated row still carries its full name to assistive tech.
    expect(panel).toContain("aria-label={catalogueRowAriaLabel(row)}");
    expect(panel).toContain("aria-label={shareRowAriaLabel(share)}");
    expect(panel).toContain('data-testid="catalogue-copy-address"');
  });
});

describe("themes, density, icon size, enlarged text and motion", () => {
  it("carries no colour literal anywhere in the catalogue or chooser rules", () => {
    const rules = [
      ...(styles.match(/\.catalogue[^{]*\{[^}]*\}/gs) ?? []),
      ...(styles.match(/\.mount-choice[^{]*\{[^}]*\}/gs) ?? []),
    ].join("\n");
    expect(rules.length).toBeGreaterThan(0);
    expect(rules).not.toMatch(/#[0-9a-f]{3,8}\b|rgba?\(|hsla?\(/i);
  });

  it("owns a catalogue row height that follows density without borrowing the file row", () => {
    expect(styles).toMatch(/\.catalogue\s*\{[^}]*--catalogue-row-height:\s*44px/s);
    // Density re-picks it without touching the file-row token blocks.
    expect(styles).toMatch(/:root\[data-density="compact"\] \.catalogue\s*\{[^}]*--catalogue-row-height/s);
    expect(styles).toMatch(/:root\[data-density="comfortable"\] \.catalogue\s*\{[^}]*--catalogue-row-height/s);
    expect(tokens).not.toContain("--catalogue-row-height");
    // The endpoint rows keep their own pitch; only the compact share table
    // borrows the file-row height, and it says so in its own selector.
    expect(styles).not.toMatch(/(^|\n)\.catalogue__row\s*\{[^}]*height:\s*var\(--row-height\)/s);
  });

  it("sizes its icons from the shared icon token and keeps rows from growing with text", () => {
    expect(styles).toMatch(/\.catalogue__state svg\s*\{[^}]*width:\s*var\(--chrome-icon\)/s);
    expect(styles).toMatch(/\.catalogue__row\s*\{[^}]*min-height:\s*var\(--catalogue-row-height\)/s);
    expect(styles).toMatch(/\.catalogue__row\s*\{[^}]*height:\s*auto/s);
  });

  it("stands still under prefers-reduced-motion", () => {
    expect(styles).toMatch(
      /@media \(prefers-reduced-motion: reduce\) \{\s*\.catalogue[^}]*\{[^}]*(animation|transition):\s*none/s,
    );
  });
});

describe("the variant matrix handed to the native spec", () => {
  it("is written down for task 6.2 in the change's evidence record", () => {
    expect(evidence).toContain("Desktop browsing surfaces");
    expect(evidence).toContain("catalogue-view-nearby");
    expect(evidence).toContain("mount-choice-overlay");
    for (const variant of ["25%", "1024×768", "1280×800", "Daylight", "Night", "Dark", "System"]) {
      expect(evidence).toContain(variant);
    }
  });
});

describe("server share rows stay compact and fixed height", () => {
  it("keeps Status in its own column on the same line as the share name", () => {
    // Measured in the native run at a ~507px pane: Status wrapped below the
    // share name and the row grew to 47px. NETWORKING: share rows remain
    // compact and fixed height.
    expect(panel).toContain('class="catalogue__table catalogue__table--shares"');
    expect(styles).toMatch(/\.catalogue__table--shares\s+\.catalogue__row\s*\{[^}]*height:\s*var\(--row-height\)/s);
    expect(styles).toMatch(/\.catalogue__table--shares\s+\.catalogue__row\s*\{[^}]*min-height:\s*0/s);
    // A table row's `height` is a minimum, so the cells' own vertical padding
    // would push the measured row past `--row-height`.
    expect(styles).toMatch(/\.catalogue__table--shares\s+\.catalogue__row\s+td\s*\{[^}]*padding-block:\s*0/s);
    expect(styles).toMatch(/\.catalogue__state\s*\{[^}]*white-space:\s*nowrap/s);
    // No table cell may carry a block or flex display: that takes it out of
    // the table's column grid, which is how Status came to sit under the name.
    for (const cell of [
      "catalogue__name-cell",
      "catalogue__share-name",
      "catalogue__state",
      "catalogue__type",
      "catalogue__actions",
    ]) {
      const rule = styles.match(new RegExp(`(^|\\n)\\.${cell}\\s*\\{[^}]*\\}`, "s"))?.[0] ?? "";
      expect(rule, cell).not.toMatch(/display:\s*(block|flex|grid|inline-flex)/);
    }
    expect(styles).toMatch(/\.catalogue__name-stack\s*\{[^}]*display:\s*flex/s);
    expect(styles).toMatch(/\.catalogue__state-inner\s*\{[^}]*display:\s*flex/s);
    // Fixed columns: the name takes the slack and truncates; Status and the
    // overflow trigger keep their width.
    expect(styles).toMatch(/\.catalogue__table--shares\s+th:nth-child\(2\)\s*\{[^}]*width:/s);
    expect(styles).toMatch(/\.catalogue__table--shares\s+th:nth-child\(3\)\s*\{[^}]*width:/s);
    // The truncated share name still carries its full accessible name.
    expect(panel).toContain("aria-label={shareRowAriaLabel(share)}");
  });
});
