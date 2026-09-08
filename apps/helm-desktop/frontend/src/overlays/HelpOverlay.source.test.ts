import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

const here = dirname(fileURLToPath(import.meta.url));
const component = readFileSync(resolve(here, "./HelpOverlay.tsx"), "utf8");
const main = readFileSync(resolve(here, "../main.tsx"), "utf8");
const css = readFileSync(resolve(here, "../styles/base.css"), "utf8");

describe("HelpOverlay accessible presentation", () => {
  it("uses a native dialog, one close path, and a labelled autofocus search field", () => {
    expect(component).toContain("<dialog");
    expect(component).toContain('data-testid="help-dialog"');
    expect(component).toContain("closeShellDialog(dialogRef)");
    expect(component).toContain("onClose={onDialogClose}");
    expect(component).toContain('<label for="help-search"');
    expect(component).toContain('id="help-search"');
    expect(component).toContain("autofocus");
    expect(component).toContain('data-testid="help-search"');
    expect(component).not.toMatch(/onKeyDown=.*Escape/);
  });

  it("renders polite counts, semantic noninteractive groups, all caps, and stable hooks", () => {
    expect(component).toContain('data-testid="help-result-count"');
    expect(component).toContain('aria-live="polite"');
    expect(component).toContain('data-testid="help-group"');
    expect(component).toContain("<section");
    expect(component).toContain("<h3");
    expect(component).toContain("<ul");
    expect(component).toContain("<li");
    expect(component).toContain("data-testid={row.testId}");
    expect(component).toContain('data-testid="help-binding-cap"');
    expect(component).toContain('data-testid="help-close"');
    expect(component).not.toContain('role="listbox"');
    expect(component).not.toContain('role="option"');
    expect(component).not.toContain("onClick={() => props.on");
  });

  it("keeps loading, query-error, empty-registry, and no-result states explicit", () => {
    for (const text of [
      "Loading commands…",
      "Could not load commands",
      "No commands are registered.",
      "No commands match your search.",
    ]) {
      expect(component).toContain(text);
    }
  });

  it("queries the full registry and never imports command dispatch", () => {
    expect(component).toContain("query(helpCommandsQuery())");
    expect(component).not.toMatch(/coreCommandGateway|coreCommandBridge|\bdispatch\b|\bexecute\b/);
  });
});

describe("Help shell integration and restrained styles", () => {
  it("mounts Help from shell state and restores the captured pane list on dismissal", () => {
    expect(main).toContain('import { HelpOverlay } from "./overlays/HelpOverlay"');
    expect(main).toContain("<Show when={helpOpen()}>");
    expect(main).toContain("<HelpOverlay");
    expect(main).toContain("getOpen: helpOpen");
    expect(main).toContain("setOpen: setHelpOpen");
    expect(main).toContain("else if (target === \"help\") helpLifecycle.open()");
    expect(main).toContain("helpLifecycle.close()");
    expect(main).not.toContain("setHelpOpen(true)");
    expect(main).toContain("onExecuted: handleExecutedCommand");
    expect(main).toContain("void activateShellCommand(id)");
    // Coordinator-recorded guard allowance (workspace-shell-redesign group
    // 02a fix round 1): the toolbar is a legitimate third caller of this
    // same shared activator (fn-bar, and now the toolbar, both route
    // through it) — the "Help and the fn-bar share one activator"
    // obligation this count proxies for is unchanged, only the count moved.
    expect(main.match(/void activateShellCommand\(id\)/g)).toHaveLength(3);
  });

  it("uses tokens and adds no Help row motion, raw colors, shadows, or z-index", () => {
    const helpRules = css.match(/\.help-overlay__[^{]+\{[^}]*\}/gs)?.join("\n") ?? "";
    expect(helpRules).toContain("var(--");
    expect(helpRules).not.toMatch(/#[0-9a-f]{3,8}|rgba?\(|hsla?\(/i);
    expect(helpRules).not.toMatch(/\b(?:transition|animation|box-shadow|z-index)\s*:/);
  });
});
