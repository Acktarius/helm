/** @vitest-environment jsdom */
import { createComponent } from "solid-js";
import { render } from "solid-js/web";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { CoreError } from "../coreError";
import { SettingsOverlay } from "./SettingsOverlay";

const { query, dispatch } = vi.hoisted(() => ({ query: vi.fn(), dispatch: vi.fn() }));
vi.mock("../api", () => ({ query }));
vi.mock("../coreCommandGateway", () => ({ dispatch }));
vi.mock("./AppearanceSection", () => ({ AppearanceSection: () => null }));
vi.mock("./KeymapSection", () => ({ KeymapSection: () => null }));
vi.mock("./ToolsSection", () => ({ ToolsSection: () => null }));
vi.mock("./GeneralSection", () => ({ GeneralSection: () => null }));
vi.mock("./VcsSection", () => ({ VcsSection: () => null }));

const keep = {
  id: "root.<id>.retain_days", label: "Keep for", description: "Sets the keep time for this location.",
  allowedValues: "Whole days", default: "Use the type default", synonyms: ["keep", "retention", "expiry", "age"],
};
const defaults = {
  kinds: [{ id: "tmp", label: "Temporary", example: "Build and test output", retainDays: 1 }],
  descriptions: [keep], values: [], tools: [{ id: "cargo", description: "Rust build folders", detected: true, active: false }],
};
const proposed = {
  path: "/scratch/built", kind: "tmp", retainUntil: "2030-01-02T00:00:00Z", producer: "fixture",
  size: { state: "known", bytes: 42 }, reasons: [], pins: [], state: "bound",
};
const window = { pending: false, offset: 0, total: 1, counts: { active: 1 }, issues: [],
  rows: [{ folder: proposed, root: "scratch", group: "active" }] };

let dispose: (() => void) | undefined;

function node<T extends HTMLElement>(id: string): T {
  const found = document.querySelector<T>(`[data-testid="${id}"]`);
  expect(found, id).not.toBeNull();
  return found!;
}

function input(id: string, value: string) {
  const field = node<HTMLInputElement>(id);
  field.value = value;
  field.dispatchEvent(new Event("input", { bubbles: true }));
}

function mount(initialSettingId?: string, activeFolderPath?: string) {
  dispose = render(() => createComponent(SettingsOverlay, {
    onDismissed: vi.fn(), onCommandRegistryChange: vi.fn(),
    ...(initialSettingId ? { initialSection: "managed", initialSettingId } : {}),
    ...(activeFolderPath ? { activeFolderPath } : {}),
  }), document.body);
  const managed = document.getElementById("settings-section-option-managed");
  expect(managed, "Managed Folders appears in Settings navigation").not.toBeNull();
  managed!.click();
}

beforeEach(() => {
  vi.stubGlobal("requestAnimationFrame", (callback: FrameRequestCallback) => setTimeout(() => callback(Date.now()), 0));
  if (!HTMLDialogElement.prototype.showModal) {
    HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  }
  query.mockReset().mockImplementation(async (request: unknown) => request === "ManagedSettings"
    ? { ManagedSettings: defaults } : { ManagedReportWindow: window });
  dispatch.mockReset().mockResolvedValue({ ManagedSettingsChange: { dryRun: true, files: [] } });
});

afterEach(() => {
  dispose?.();
  vi.unstubAllGlobals();
});

it("keeps the validated draft read-only until Save and retains it on a write failure", async () => {
  mount();
  await vi.waitFor(() => node("managed-settings-add").click());
  expect(document.activeElement).toBe(node("managed-location-path"));
  input("managed-location-path", "/scratch");
  await vi.waitFor(() => expect(node<HTMLButtonElement>("managed-location-next").disabled).toBe(false));
  node("managed-location-next").click();
  node("managed-location-next").click();
  input("managed-location-days", "12");
  await vi.waitFor(() => expect(node<HTMLButtonElement>("managed-location-next").disabled).toBe(false));
  node("managed-location-next").click();
  await vi.waitFor(() => expect(document.body.textContent).toContain(proposed.path));
  expect(dispatch.mock.calls.every(([command]) => command.EditManagedSettings.dry_run)).toBe(true);
  const dryRun = dispatch.mock.lastCall![0].EditManagedSettings.edit;
  expect(dryRun).toEqual({ action: "add-location", draft: {
    id: "scratch", path: "/scratch", mode: "allocate", kinds: ["all"], layout: "by-kind",
    autoConfigureTools: true, retainDays: 12,
  } });

  dispatch.mockRejectedValueOnce(new CoreError({ kind: "ManagedSetting", reason: "The settings file is busy.", action: "Try again." }));
  node("managed-location-save").click();
  await vi.waitFor(() => expect(document.body.textContent).toContain("Try again."));
  expect(document.body.textContent).not.toContain("Location saved");
  expect(document.body.textContent).toContain(proposed.path);
  expect(dispatch.mock.lastCall![0].EditManagedSettings).toEqual({ edit: dryRun, dry_run: false });

  dispatch.mockResolvedValueOnce({ ManagedSettingsChange: { dryRun: false, files: [] } });
  node("managed-location-save").click();
  await vi.waitFor(() => expect(document.body.textContent).toContain("Location saved"));
});

it("refreshes the same location draft when the user returns to Preview", async () => {
  const empty: typeof window = { ...window, total: 0, counts: { active: 0 }, rows: [] };
  let live = empty;
  let cached = empty;
  const refreshRequests: boolean[] = [];
  query.mockImplementation(async (request: unknown) => {
    if (request === "ManagedSettings") return { ManagedSettings: defaults };
    const { ManagedSettingsPreview: preview } = request as { ManagedSettingsPreview: { refresh?: boolean } };
    refreshRequests.push(preview.refresh === true);
    if (preview.refresh) {
      cached = live;
      return { ManagedReportWindow: { ...empty, pending: true } };
    }
    return { ManagedReportWindow: cached };
  });
  mount();
  await vi.waitFor(() => node("managed-settings-add").click());
  input("managed-location-path", "/scratch");
  await vi.waitFor(() => expect(node<HTMLButtonElement>("managed-location-next").disabled).toBe(false));
  node("managed-location-next").click();
  node("managed-location-next").click();
  node("managed-location-next").click();
  await vi.waitFor(() => expect(document.body.textContent).toContain("0 folders found."));

  const back = [...document.querySelectorAll<HTMLButtonElement>(".managed-settings__wizard button")]
    .find(button => button.textContent === "Back");
  expect(back).toBeDefined();
  back!.click();
  live = window;
  node("managed-location-next").click();
  await vi.waitFor(() => expect(document.body.textContent).toContain(proposed.path));
  expect(refreshRequests).toEqual([true, false, true, false]);
  expect(dispatch.mock.calls.every(([command]) => command.EditManagedSettings.dry_run)).toBe(true);
});

it("shows the overlap fix before leaving the first step", async () => {
  const overlap = new CoreError({ kind: "ManagedSetting", reason: "The locations overlap.", action: "Choose a folder outside the other managed location." });
  dispatch.mockRejectedValue(overlap);
  mount();
  await vi.waitFor(() => node("managed-settings-add").click());
  input("managed-location-path", "/scratch/nested");
  await vi.waitFor(() => expect(document.body.textContent).toContain(overlap.api.action));
  expect(node<HTMLButtonElement>("managed-location-next").disabled).toBe(true);
  expect(dispatch.mock.calls.every(([command]) => command.EditManagedSettings.dry_run)).toBe(true);
});

it("finds a keep setting by synonym and renders the supplying project file", async () => {
  query.mockResolvedValue({ ManagedSettings: { ...defaults, values: [
    { key: "root.scratch.id", descriptionId: "root.id", value: "scratch", source: { kind: "user", path: "/fixture/managed.toml" } },
    {
    key: "root.scratch.retain_days", descriptionId: keep.id, value: 5, defaultValue: 1,
    source: { kind: "project", path: "/fixture/.helm/managed.toml" },
  }] } });
  mount();
  await vi.waitFor(() => expect(document.body.textContent).toContain("/fixture/.helm/managed.toml"));
  // "retention" also finds History's retention rows, listed first in General;
  // "expiry" is the keep setting's own synonym (managed/describe.rs).
  input("settings-search-input", "expiry");
  expect(node("settings-search-results").textContent).toContain(keep.label);
  node("settings-search-input").dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }));
  await vi.waitFor(() => expect(document.activeElement?.getAttribute("data-setting-id")).toBe("root.scratch.retain_days"));
});

it("focuses the tool controls from the requested Settings target and reads back the switch after saving", async () => {
  let active = false;
  query.mockImplementation(async () => ({ ManagedSettings: { ...defaults, tools: [{ ...defaults.tools[0], active }] } }));
  dispatch.mockImplementation(async ({ EditManagedSettings: request }) => {
    active = request.edit.active;
    return { ManagedSettingsChange: { dryRun: false, files: [] } };
  });
  mount("managed.tools-heading");
  await vi.waitFor(() => expect(document.activeElement?.textContent).toBe("Tools"));
  const tool = () => document.querySelector<HTMLButtonElement>('[role="switch"][aria-label="Cargo"]')!;
  expect(tool().getAttribute("aria-checked")).toBe("false");
  tool().click();
  await vi.waitFor(() => expect(tool().getAttribute("aria-checked")).toBe("true"));
  expect(dispatch).toHaveBeenLastCalledWith({ EditManagedSettings: {
    edit: { action: "set-profile", id: "cargo", active: true }, dry_run: false,
  } });
  document.querySelector<HTMLButtonElement>('[aria-label="Reset Cargo to default"]')!.click();
  await vi.waitFor(() => expect(tool().getAttribute("aria-checked")).toBe("false"));
  expect(dispatch).toHaveBeenLastCalledWith({ EditManagedSettings: {
    edit: { action: "set-profile", id: "cargo", active: false }, dry_run: false,
  } });
});

const ownedKeep = (hasLocationOverride: boolean) => ({
  key: "root.scratch.retain_days", descriptionId: keep.id, value: 30, defaultValue: 30,
  hasLocationOverride, source: { kind: "user", path: "/fixture/managed.toml" },
});
const savedLocation = { key: "root.scratch.id", descriptionId: "root.id", value: "scratch", source: ownedKeep(true).source };

function keepField() {
  const field = document.querySelector<HTMLInputElement>('[data-setting-id="root.scratch.retain_days"]');
  expect(field).not.toBeNull();
  return field!;
}

it("reviews the exact existing duration change without writing before the user saves", async () => {
  const edit = { action: "set", setting: "root.scratch.retain_days", value: "1" };
  const retention = { ...window, counts: { reclaimable: 1 }, rows: [
    { folder: { ...proposed, reasons: ["The keep date has passed."] }, root: "scratch", group: "reclaimable" },
  ] };
  query.mockImplementation(async request => request === "ManagedSettings"
    ? { ManagedSettings: { ...defaults, values: [savedLocation, ownedKeep(true)] } }
    : { ManagedReportWindow: retention });
  dispatch.mockImplementation(async ({ EditManagedSettings: request }) =>
    ({ ManagedSettingsChange: { dryRun: request.dry_run, files: [] } }));
  mount();
  await vi.waitFor(() => keepField());
  keepField().value = "1";
  keepField().dispatchEvent(new Event("input", { bubbles: true }));
  await vi.waitFor(() => expect(node<HTMLButtonElement>("managed-retention-review").disabled).toBe(false));
  node("managed-retention-review").click();
  await vi.waitFor(() => expect(node("managed-retention-preview").textContent).toContain(proposed.path));
  expect(node("managed-retention-preview").textContent).toContain("Reclaimable");
  expect(dispatch.mock.calls.every(([command]) => command.EditManagedSettings.dry_run)).toBe(true);
  expect(query).toHaveBeenLastCalledWith({ ManagedRetentionPreview: { edit, offset: 0, limit: 15, refresh: true } });
  node("managed-retention-save").click();
  await vi.waitFor(() => expect(document.body.textContent).toContain("Setting saved."));
  expect(dispatch).toHaveBeenLastCalledWith({ EditManagedSettings: { edit, dry_run: false } });
});

it("uses the inherited file source without offering to reset this location's duration", async () => {
  query.mockResolvedValue({ ManagedSettings: { ...defaults, values: [savedLocation, ownedKeep(false)] } });
  mount();
  const form = await vi.waitFor(() => keepField().closest("form")!);
  expect(form.textContent).toContain("/fixture/managed.toml");
  expect(form.querySelector('[aria-label="Reset Keep for to default"]')).toBeNull();
});

it("requires confirmation and a dry run before removing the saved location from Settings", async () => {
  let removed = false;
  query.mockImplementation(async () => ({ ManagedSettings: { ...defaults, values: removed ? [] : [savedLocation] } }));
  dispatch.mockImplementation(async ({ EditManagedSettings: request }) => {
    if (!request.dry_run) removed = true;
    return { ManagedSettingsChange: { dryRun: request.dry_run, files: [] } };
  });
  mount();
  await vi.waitFor(() => node("managed-location-stop-scratch").click());
  expect(node("managed-location-stop-confirmation").textContent).toContain("files stay where they are");
  expect(dispatch).not.toHaveBeenCalled();
  node("managed-location-stop-confirm").click();
  await vi.waitFor(() => expect(document.body.textContent).toContain("Location removed."));
  expect(dispatch.mock.calls.map(([command]) => command.EditManagedSettings)).toEqual([
    { edit: { action: "remove-root", id: "scratch" }, dry_run: true },
    { edit: { action: "remove-root", id: "scratch" }, dry_run: false },
  ]);
  expect(document.querySelector('[data-testid="managed-location-stop-scratch"]')).toBeNull();
});

it("renders empty-state setup, formatted tool labels with counts, grouped defaults, and Discard", async () => {
  const maxDays = {
    id: "policy.max_retain_days", label: "Maximum days to keep",
    description: "Limits keep periods.", allowedValues: "Positive days", default: "90 days", synonyms: [],
  };
  const neverTouch = {
    id: "policy.never_touch", label: "Always keep matching folders",
    description: "Protects matching folders.", allowedValues: "Patterns", default: "No patterns", synonyms: [],
  };
  const kindKeep = {
    id: "kind.retain_days", label: "Days to keep this type",
    description: "Default keep period.", allowedValues: "Days", default: "1", synonyms: [],
  };
  const sessionRoot = {
    id: "sessions.root", label: "Session folder location",
    description: "Creates session folders here.", allowedValues: "Location", default: "Unset", synonyms: [],
  };
  query.mockResolvedValue({
    ManagedSettings: {
      kinds: [
        { id: "tmp", label: "Temporary", example: "Build and test output", retainDays: 1 },
        { id: "cache", label: "Cache", example: "Reusable caches", retainDays: null },
      ],
      descriptions: [keep, maxDays, neverTouch, kindKeep, sessionRoot],
      values: [
        { key: "kind.tmp.retain_days", descriptionId: "kind.retain_days", value: 1, defaultValue: 1, source: { kind: "default" } },
        { key: "policy.max_retain_days", descriptionId: "policy.max_retain_days", value: 90, defaultValue: 90, source: { kind: "default" } },
        { key: "policy.never_touch", descriptionId: "policy.never_touch", value: [], defaultValue: [], source: { kind: "default" } },
        { key: "local.policy.never_touch", descriptionId: "policy.never_touch", value: [], defaultValue: [], source: { kind: "default" } },
        { key: "sessions.root", descriptionId: "sessions.root", value: null, defaultValue: null, source: { kind: "default" } },
      ],
      tools: [
        { id: "cargo", description: "Cargo build files", detected: true, active: true },
        { id: "go", description: "Go build cache", detected: false, active: false },
        { id: "gradle", description: "Gradle build cache", detected: false, active: false },
      ],
    },
  });
  mount(undefined, "/projects/helm");
  await vi.waitFor(() => expect(document.body.textContent).toContain("No managed locations yet"));

  expect(document.querySelector('[role="switch"][aria-label="Go"]')).not.toBeNull();
  expect(document.querySelector('[role="switch"][aria-label="Gradle"]')).not.toBeNull();
  const text = document.body.textContent ?? "";
  expect(text).toContain("1 in active folder");
  expect(text).toContain("In active folder");
  expect(text).toContain("Project match checked in /projects/helm");
  expect(text).not.toContain("Not detected");
  expect(text).toContain("1 enabled");
  expect(text).toContain("Folder types");
  expect(text).toContain("Protection and limits");
  expect(text).toContain("Session folders");
  expect(text).toContain("Shared");
  expect(text).toContain("This machine");

  const maxInput = document.querySelector<HTMLInputElement>('[data-setting-id="policy.max_retain_days"]')!;
  maxInput.value = "45";
  maxInput.dispatchEvent(new Event("input", { bubbles: true }));
  const discard = await vi.waitFor(() => {
    const btn = [...document.querySelectorAll<HTMLButtonElement>("button")].find(b => b.textContent === "Discard");
    expect(btn).toBeDefined();
    return btn!;
  });
  discard.click();
  expect(maxInput.value).toBe("90");
});
