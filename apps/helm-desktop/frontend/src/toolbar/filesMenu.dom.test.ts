/** @vitest-environment jsdom */
import { afterEach, expect, it, vi } from "vitest";
import { createComponent } from "solid-js";
import { render } from "solid-js/web";
import { Toolbar } from "./Toolbar";

let dispose: () => void;
afterEach(() => { dispose(); document.body.replaceChildren(); });

function mount(onNewJunction?: () => void) {
  const activate = vi.fn();
  const host = document.createElement("div");
  document.body.append(host);
  dispose = render(() => createComponent(Toolbar, {
    commands: ["file.mkdir", "file.create_link", "file.pack", "file.unpack", "file.archive_test", "file.properties"].map(id =>
      ({ id, title: id, category: "File" as const, bindings: id === "file.pack" ? ["Alt+P"] : [], args_schema: {} })),
    menuItems: [], onActivate: activate, onNewJunction, onOpenAppearance: vi.fn(),
    backCommandId: "back", forwardCommandId: "forward", upCommandId: "up",
    locationsCommandId: "locations", hotlistCommandId: "hotlist.go", quickViewCommandId: "quick", findCommandId: "find",
  }), host);
  const button = (id: string) => host.querySelector<HTMLButtonElement>(`[data-testid="${id}"]`);
  const files = button("toolbar-files-menu")!;
  files.click();
  return { host, activate, button, files };
}

it("Files uses live bindings, omits absent commands and closes before activating Pack", async () => {
  const { button, files, activate } = mount();
  await Promise.resolve();
  expect(document.activeElement).toBe(button("toolbar-files-menu-file-mkdir"));
  expect(button("toolbar-files-menu-file-create")).toBeNull();
  expect(button("toolbar-files-menu-file-unpack")).toBeTruthy();
  expect(button("toolbar-files-menu-file-archive-test")).toBeTruthy();
  expect(button("toolbar-files-menu-new-junction")).toBeNull();
  const pack = button("toolbar-files-menu-file-pack")!;
  expect(pack.textContent).toContain("Alt+P");
  pack.click();
  expect(activate).toHaveBeenCalledWith("file.pack");
  expect(files.getAttribute("aria-expanded")).toBe("false");
  expect(document.activeElement).toBe(files);
});

it("opens the junction preset separately from the ordinary link command", () => {
  const junction = vi.fn();
  const { button, activate, files } = mount(junction);
  button("toolbar-files-menu-new-junction")!.click();
  expect(junction).toHaveBeenCalledTimes(1);
  expect(activate).not.toHaveBeenCalled();
  files.click();
  button("toolbar-files-menu-file-create-link")!.click();
  expect(activate).toHaveBeenCalledWith("file.create_link");
});

it("Files supports keyboard dismissal and never overlaps Tools", async () => {
  const { button, files } = mount();
  await Promise.resolve();
  const press = (key: string) => document.activeElement!.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true }));
  press("End");
  expect(document.activeElement).toBe(button("toolbar-files-menu-file-properties"));
  press("Escape");
  expect(document.activeElement).toBe(files);
  press("ArrowDown");
  expect(button("toolbar-files-popover")).toBeTruthy();
  button("toolbar-tools-menu")!.click();
  expect(button("toolbar-files-popover")).toBeNull();
  expect(button("toolbar-tools-popover")).toBeTruthy();
});

it.each(["Enter", " "])("Files claims %s before the global file-list shortcuts", key => {
  const { files, button } = mount();
  files.click();
  expect(files.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }))).toBe(false);
  expect(button("toolbar-files-popover")).toBeTruthy();
});
