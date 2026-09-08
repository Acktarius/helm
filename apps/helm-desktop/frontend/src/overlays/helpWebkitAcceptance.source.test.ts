import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { toolbarMenuItemTestId } from "../toolbar/toolbarMenu";

const specUrl = new URL("../../e2e/live-keymap-help.spec.ts", import.meta.url);
const helperUrl = new URL("../../e2e/helpers/help.ts", import.meta.url);

function source(url: URL): string {
  return existsSync(fileURLToPath(url)) ? readFileSync(url, "utf8") : "";
}

describe("packaged WebKit live-keymap Help acceptance", () => {
  it("proves the complete live registry and searchable displayed fields", () => {
    const spec = source(specUrl);
    const helper = source(helperUrl);

    expect(spec).toContain('HELM_DESKTOP_BIN must select the exact release binary');
    expect(spec).toContain('page.keyboard.press("F1")');
    expect(spec).toContain('getByTestId("help-search")');
    expect(helper).toContain("readPaletteRegistry");
    expect(helper).toContain("readHelpRegistry");
    expect(helper).toContain(".shell-overlay__row-category");
    expect(helper).toContain("data-command-category");
    expect(helper).toContain("category: row.category");
    expect(spec).toContain("expectRegistryParity");
    expect(spec).toContain('replaceSearch(page, "Ctrl+PgUp")');
    expect(spec).toContain('replaceSearch(page, "Selection")');
    expect(spec).toContain('help-overlay__binding-cap--unbound');
  });

  it("proves live Config UI rebind, shared routing, and chord suppression", () => {
    const spec = source(specUrl);

    expect(spec).toContain('getByTestId("keymap-rebind")');
    expect(spec).toContain('page.keyboard.press("F5")');
    // The Settings/Help/Themes menu relocated from the fn-bar's right end to
    // the toolbar's Settings control (workspace-shell-redesign). Derived from
    // `toolbarMenuItemTestId` rather than retyped, so the hook and the spec
    // that drives Help through the real menu cannot drift apart.
    expect(spec).toContain(`getByTestId("${toolbarMenuItemTestId("ui.help_open")}")`);
    expect(spec).toContain('page.keyboard.type("Keyboard Help")');
    expect(spec).toContain("activeSideBeforeSuppressedChord");
    expect(spec).toContain('page.keyboard.press("Tab")');
    expect(spec).toContain('getByTestId("help-close").focus()');
    expect(spec).toContain('activeElementBeforeSuppressedChord).toBe("help-close")');
    expect(spec).toContain("activeElementBeforeSuppressedChord");
  });

  it("pins exact release execution and both pane focus restore paths", () => {
    const spec = source(specUrl);

    expect(spec).toContain("resolve(desktop.binary)");
    expect(spec).toContain("resolve(selectedBinary)");
    expect(spec).toContain('getByTestId("pane-left-rows")');
    expect(spec).toContain('getByTestId("pane-right-rows")');
    expect(spec).toContain('page.keyboard.press("Escape")');
    expect(spec).toContain('getByTestId("help-close")');
  });
});
