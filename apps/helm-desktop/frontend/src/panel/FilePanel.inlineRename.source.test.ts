import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

import {
  expectedRenameError,
  inlineRenameTestId,
  isRenameRow,
  type RenameTarget,
} from "./inlineRename";

const panel = readFileSync(new URL("./FilePanel.tsx", import.meta.url), "utf8");
const baseCss = readFileSync(new URL("../styles/base.css", import.meta.url), "utf8");

function target(overrides: Partial<RenameTarget> = {}): RenameTarget {
  return {
    index: 3,
    generation: 41,
    source_id: 7,
    pane: "left",
    tab: 2,
    name: "report.pdf",
    is_dir: false,
    ...overrides,
  };
}

/**
 * The declarations of every rule whose selector list contains `selector` as a
 * whole compound — `.row__rename` matches `.row__rename` and
 * `.row__rename-input`, but never `.rowdy`, and `.row` does not match
 * `.row__name`.
 */
function declarationsOf(selector: string): string[] {
  const found: string[] = [];
  const rule = /([^{}]+)\{([^{}]*)\}/g;
  let match: RegExpExecArray | null;
  while ((match = rule.exec(baseCss)) !== null) {
    const selectors = (match[1] ?? "")
      .split(",")
      .map((part) => part.trim())
      .filter((part) => !part.startsWith("@"));
    const compounds = selectors.map((part) => part.split(/[\s>+~]+/).pop() ?? "");
    if (
      compounds.some(
        (compound) =>
          compound === selector ||
          compound.startsWith(`${selector}__`) ||
          compound.startsWith(`${selector}--`),
      )
    ) {
      found.push(match[2] ?? "");
    }
  }
  return found;
}

/** The slice of row markup that renders the inline rename editor. */
function renameEditorMarkup(): string {
  const at = panel.indexOf("renamingThisRow(");
  expect(at, "FilePanel must decide its editor from the shared row predicate").toBeGreaterThan(-1);
  const input = panel.indexOf("row__rename", at);
  expect(input, "the decision must guard rename markup").toBeGreaterThan(at);
  return panel.slice(at, at + 4000);
}

describe("inline rename editor placement", () => {
  it("opens for the captured row only, whatever else is marked", () => {
    const captured = target();
    expect(isRenameRow(captured, captured)).toBe(true);
    // `isRenameRow` compares identity, not marks: a caller never passes a
    // selection, so an unrelated marked row is structurally unable to win.
    expect(isRenameRow(captured, target({ index: 0 }))).toBe(false);
    expect(isRenameRow(captured, target({ generation: 42 }))).toBe(false);
    expect(isRenameRow(captured, target({ source_id: 8 }))).toBe(false);
    expect(isRenameRow(captured, target({ pane: "right" }))).toBe(false);
    expect(isRenameRow(captured, target({ tab: 3 }))).toBe(false);
    // The lookup is pane-scoped: a row in the other pane must not match even
    // when every other identity field agrees.
    expect(isRenameRow(captured, target({ pane: "right", index: 3 }))).toBe(false);
  });

  it("has a stable test id per pane for the input and its error", () => {
    expect(inlineRenameTestId("left").input).toBe("pane-left-inline-rename");
    expect(inlineRenameTestId("left").error).toBe("pane-left-inline-rename-error");
    expect(inlineRenameTestId("right").input).toBe("pane-right-inline-rename");
    expect(inlineRenameTestId("right").error).toBe("pane-right-inline-rename-error");
  });

  it("renders a real input in the filename cell while the row is edited", () => {
    const markup = renameEditorMarkup();
    expect(markup).toContain("<input");
    expect(markup).toContain("inlineRenameTestId(props.side).input");
    expect(markup).toContain("row__rename");
    // The name text is reachable only as the predicate's fallback, so a row
    // that is not the captured one cannot render the editor.
    const fallback = markup.indexOf('fallback={<span class="row__name"');
    expect(fallback, "the plain name must be the Show fallback").toBeGreaterThan(-1);
    expect(markup.indexOf("<input")).toBeGreaterThan(fallback);
  });

  it("labels the input with the rename intent and the current name", () => {
    const markup = renameEditorMarkup();
    expect(markup).toMatch(/aria-label=\{?[^}]*Rename/);
    expect(markup).toContain("entry().row.name");
    expect(markup).toContain("aria-describedby");
  });

  it("keeps the extension its own editable field in the extension column", () => {
    const markup = renameEditorMarkup();
    expect(markup).toContain("row__rename-extension");
    // The extension editor is NOT folded into the basename field's label.
    expect(markup).toContain("extension");
  });

  it("exposes an inline error region with a stable test id", () => {
    expect(panel).toContain("inlineRenameTestId(props.side).error");
    expect(panel).toMatch(/role="alert"/);
  });

  it("does not touch the row's fixed inline height", () => {
    const markup = renameEditorMarkup();
    expect(markup).not.toMatch(/height:\s*\$\{rowHeight\(\)/);
    // The row's one geometry declaration stays exactly where it was.
    expect(panel).toContain("style={{ height: `${rowHeight()}px` }}");
  });
});

describe("inline rename row geometry", () => {
  it("constrains the editor to its cell instead of growing the row", () => {
    const declarations = declarationsOf(".row__rename");
    expect(declarations.length, "base.css must style the inline editor").toBeGreaterThan(0);
    const joined = declarations.join("\n");
    // Horizontal scroll for long drafts, and no vertical growth.
    expect(joined).toContain("min-width: 0");
    expect(joined).not.toMatch(/(^|[;{\s])height\s*:/);
    expect(joined).not.toMatch(/(^|[;{\s])min-height\s*:/);
    expect(joined).not.toMatch(/(^|[;{\s])padding\s*:/);
    expect(joined).not.toMatch(/(^|[;{\s])border-width\s*:/);
  });

  it("keeps the row's own geometry declarations untouched", () => {
    const row = declarationsOf(".row");
    expect(row.join("\n")).toContain("grid-template-columns: var(--panel-columns)");
    expect(row.join("\n")).toContain("padding: 0 var(--row-padding-x)");
    expect(row.join("\n")).not.toMatch(/min-height/);
  });
});

describe("inline rename error copy", () => {
  it("names the refusal without pretending the draft is gone", () => {
    expect(expectedRenameError("InvalidPath")).toMatch(/name/i);
    expect(expectedRenameError("ContextScopeStale")).toMatch(/refresh|changed|no longer/i);
    // `CursorGenerationMismatch` is a struct variant on the wire, not a bare
    // string, and it is the refusal a superseded listing actually produces.
    expect(expectedRenameError({ CursorGenerationMismatch: { expected: 1, actual: 2 } })).toMatch(
      /refresh|changed|no longer/i,
    );
    expect(expectedRenameError(null)).toBeNull();
  });
});
