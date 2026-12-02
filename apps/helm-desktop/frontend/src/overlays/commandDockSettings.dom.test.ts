/** @vitest-environment jsdom */
import { createComponent } from "solid-js";
import { render } from "solid-js/web";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { SettingsSnapshot } from "../generated/api";
import type { SettingsPatch } from "./setting-controls";
import { GeneralSection } from "./GeneralSection";
import { ToolsSection } from "./ToolsSection";

const { query, dispatch } = vi.hoisted(() => ({ query: vi.fn(), dispatch: vi.fn() }));
vi.mock("../api", () => ({ query, pickEditorExecutable: vi.fn(), configDiagnostics: vi.fn(async () => ({})) }));
vi.mock("../coreCommandGateway", () => ({ dispatch }));

let dispose: (() => void) | undefined;
let settings: SettingsSnapshot;
beforeEach(() => {
  settings = {
    ui: { first_run_seen: true, theme: "system" }, tools: { editor: "", shell: "pwsh.exe" },
    keymap: { preset: "helm-default" },
    viewer: { default_mode: "auto", maximized_f3: false, wrap_f3: false, wrap_quick_view: false },
    panel: { show_hidden: false, sort_key: "Name", sort_direction: "Asc" },
    safety: { confirm_permanent_delete: true, confirm_trash: true },
  };
  query.mockReset().mockImplementation(async (request: unknown) =>
    request === "Settings" ? { Settings: settings } : { EditorDiagnostics: { detected: [], rule_validations: [] } });
  dispatch.mockReset().mockImplementation(async ({ UpdateSettings }: { UpdateSettings: SettingsPatch }) => {
    if (UpdateSettings.shell !== undefined) settings.tools.shell = UpdateSettings.shell;
    if (UpdateSettings.command_dock !== undefined) settings.ui.command_dock = UpdateSettings.command_dock ?? undefined;
  });
});

afterEach(() => {
  dispose?.();
  document.body.replaceChildren();
});

function mount(section: typeof GeneralSection) {
  const host = document.createElement("main");
  document.body.append(host);
  dispose = render(() => createComponent(section, {}), host);
  return host;
}

it("5.3 defaults Show command dock on and persists a change through typed settings", async () => {
  const host = mount(GeneralSection);
  const control = await vi.waitFor(() => {
    const checkbox = host.querySelector<HTMLInputElement>("#general-command-dock");
    expect(checkbox?.checked).toBe(true);
    return checkbox!;
  });
  control.click();
  await vi.waitFor(() => expect(settings.ui.command_dock).toBe(false));
  expect(dispatch).toHaveBeenCalledWith({ UpdateSettings: { command_dock: false } });
  expect(control.checked).toBe(false);
});

it("5.3 saves the Shell choice and resets it to automatic when cleared", async () => {
  const host = mount(ToolsSection);
  const control = await vi.waitFor(() => {
    const input = host.querySelector<HTMLInputElement>("#tools-shell");
    expect(input?.value).toBe("pwsh.exe");
    return input!;
  });
  const button = host.querySelector<HTMLButtonElement>('[data-testid="tools-shell-save"]')!;
  for (const value of ["cmd.exe", ""]) {
    control.value = value;
    control.dispatchEvent(new Event("input", { bubbles: true }));
    button.click();
    await vi.waitFor(() => expect(button.disabled).toBe(true));
    expect(dispatch).toHaveBeenLastCalledWith({ UpdateSettings: { shell: value } });
    expect(settings.tools.shell).toBe(value);
    expect(control.value).toBe(value);
  }
  expect(control.placeholder).toBe("Automatic");
});
