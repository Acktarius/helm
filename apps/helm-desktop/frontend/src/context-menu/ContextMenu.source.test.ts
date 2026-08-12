import { readFileSync } from "node:fs";

import { describe, expect, it } from "vitest";

const source = readFileSync(new URL("./ContextMenu.tsx", import.meta.url), "utf8");

describe("ContextMenu component contract", () => {
  it("renders an accessible measured fixed menu through a portal", () => {
    expect(source).toContain('import { Portal } from "solid-js/web"');
    expect(source).toContain("<Portal>");
    expect(source).toContain('role="menu"');
    expect(source).toContain('role="menuitem"');
    expect(source).toContain('role="separator"');
    expect(source).toContain("entry.title");
    expect(source).toContain("entry.shortcut");
    expect(source).toContain("entry.testId");
    expect(source).toContain("getBoundingClientRect()");
    expect(source).toContain("clampContextMenuPosition");
    expect(source).toContain('position: "fixed"');
  });

  it("uses the shared keyboard model and all required dismissal paths", () => {
    expect(source).toContain("openContextMenuController");
    expect(source).toContain("handleContextMenuKey");
    expect(source).toContain('window.addEventListener("resize"');
    expect(source).toContain('window.addEventListener("scroll"');
    expect(source).toContain('document.addEventListener("pointerdown"');
    expect(source).toContain('document.addEventListener("focusin"');
    expect(source).toContain("queueMicrotask");
    expect(source).toContain("props.origin.focus()");
    expect(source).not.toMatch(/\.\.(?:\/)+(?:api|coreCommandGateway|coreCommandBridge)/);
  });
});
