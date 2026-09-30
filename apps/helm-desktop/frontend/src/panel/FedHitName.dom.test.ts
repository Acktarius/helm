/** @vitest-environment jsdom */
/**
 * workspace-find-redesign task 4.3 (coordinator follow-up) — a fed pane's
 * row names the FILE, with where it is relative to the submitted search root
 * as secondary text (FIND.md "The results-pane exit": "Result rows use
 * filename plus relative parent rather than repeating /home/irena/temp/ for
 * every file"). The core row still carries the full path: it stays the row's
 * tooltip and what file tools act on (4.5); this is presentation only.
 *
 * A long name truncates in the middle and keeps its extension, the way the
 * Find dialog's rows do (`nameEllipsisParts`); the relative location gives
 * way first. Geometry at wide and narrow splits is measured in the real app
 * (`drive-results-pane.cjs`); here the structure and the CSS that produces it.
 */
import { render } from "solid-js/web";

import { readFileSync } from "node:fs";
import { afterEach, describe, expect, it } from "vitest";

import { stripCssComments, topLevelDeclarations } from "../jsxSourceTree";
import { FedHitName } from "./FedHitName";

/** A source file beside this test, by plain path (jsdom's URL is not one node:fs accepts). */
function source(relative: string): string {
  const url = new URL(relative, import.meta.url);
  return readFileSync(decodeURIComponent(url.pathname).replace(/^\/([A-Za-z]:)/, "$1"), "utf8");
}
const baseCss = source("../styles/base.css");

const disposers: Array<() => void> = [];
afterEach(() => {
  while (disposers.length > 0) disposers.pop()!();
  document.body.innerHTML = "";
});

const ROOT = "/C/Users/irena/temp/search";
const STEM = "web-server-with-a-rather-long-name";

function mount(path: string, root = ROOT): HTMLElement {
  const host = document.createElement("div");
  document.body.append(host);
  disposers.push(render(() => FedHitName({ path, root }), host));
  return host.querySelector<HTMLElement>(".row__hit")!;
}
const part = (hit: HTMLElement, cls: string) => hit.querySelector<HTMLElement>(`.${cls}`)?.textContent ?? null;

describe("fed pane row name", () => {
  it("shows the file name, its location under the search root, and the full path as tooltip", () => {
    const path = `${ROOT}/deep/er/${STEM}.log`;
    const hit = mount(path);
    expect(part(hit, "row__hit-name-head")).toBe(STEM);
    expect(part(hit, "row__hit-name-tail")).toBe(".log");
    expect(part(hit, "row__hit-location")).toBe("deep/er");
    expect(hit.title).toBe(path);
    // The root prefix is never repeated in the row's visible text.
    expect(hit.textContent).not.toContain(ROOT);
  });

  it("says '.' for a match directly in the search root, as the dialog does", () => {
    const hit = mount(`${ROOT}/app.log`);
    expect(part(hit, "row__hit-name-head")).toBe("app");
    expect(part(hit, "row__hit-location")).toBe(".");
  });

  it("keeps the absolute parent for a match outside the summarised root", () => {
    const hit = mount("/D/other/worker.log");
    expect(part(hit, "row__hit-location")).toBe("/D/other");
  });

  it("has no separate tail for a name without an extension", () => {
    const hit = mount(`${ROOT}/Makefile`);
    expect(part(hit, "row__hit-name-head")).toBe("Makefile");
    expect(hit.querySelector(".row__hit-name-tail")).toBeNull();
  });

  it("truncates the name in the middle, keeps the extension, and gives way to it with the location", () => {
    const css = stripCssComments(baseCss);
    const head = topLevelDeclarations(css, "row__hit-name-head");
    expect(head["text-overflow"]).toBe("ellipsis");
    expect(head["overflow"]).toBe("hidden");
    expect(head["min-width"]).toBe("0");
    expect(topLevelDeclarations(css, "row__hit-name-tail")["flex"]).toBe("none");
    const name = topLevelDeclarations(css, "row__hit-name");
    expect(name["min-width"]).toBe("0");
    // The location only takes space the name leaves over (zero basis), so a
    // narrow pane loses it before any of the file name.
    const location = topLevelDeclarations(css, "row__hit-location");
    expect(location["flex"]).toMatch(/^1 1 0(px|%)?$/);
    expect(location["text-overflow"]).toBe("ellipsis");
    expect(location["color"]).toBe("var(--text-secondary)");
  });
});

describe("FilePanel renders fed rows with it", () => {
  const panel = source("./FilePanel.tsx");

  it("uses FedHitName for rows of a fed pane, with the core row's full path and the submitted root", () => {
    const at = panel.indexOf("<FedHitName");
    expect(at, "FilePanel renders <FedHitName").toBeGreaterThan(0);
    const usage = panel.slice(at, panel.indexOf("/>", at));
    expect(usage).toMatch(/path=\{entry\(\)\.row\.name\}/);
    expect(usage).toMatch(/root=\{/);
    // Only while fed, and never over an open inline rename editor.
    const guard = panel.slice(panel.lastIndexOf("<Show", at), at);
    expect(guard).toMatch(/fedHitRoot\(\)/);
    expect(guard).toMatch(/!renamingThisRow\(entry\(\)\.index, entry\(\)\.row\)/);
    const root = panel.slice(panel.indexOf("const fedHitRoot"), panel.indexOf("const fedHitRoot") + 200);
    expect(root).toMatch(/find_results\?\.root/);
  });

  it("marks fed rows so the plain full-path name gives way to it, and keeps the full path as the row title", () => {
    expect(panel).toMatch(/"row--hit": fedHitRoot\(\) != null/);
    expect(panel).toContain("title={entry().row.name}");
    const css = stripCssComments(baseCss);
    expect(css).toMatch(/\.row--hit \.row__name\s*\{[^}]*display:\s*none/);
  });
});
