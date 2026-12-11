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

it("previews a folder in one step without requesting automatic tool setup", async () => {
  mount();
  await vi.waitFor(() => node("managed-settings-add").click());
  input("managed-location-path", "/scratch");
  await vi.waitFor(() => expect(node<HTMLButtonElement>("managed-location-next").disabled).toBe(false));
  node("managed-location-next").click();
  await vi.waitFor(() => expect(document.body.textContent).toContain(proposed.path));
  expect(dispatch.mock.calls.every(([command]) => command.EditManagedSettings.dry_run)).toBe(true);
  node("managed-location-save").click();
  await vi.waitFor(() => expect(dispatch.mock.lastCall![0].EditManagedSettings).toEqual({
    dry_run: false, edit: { action: "add-location", draft: {
      id: "scratch", path: "/scratch", mode: "allocate", kinds: ["all"], layout: "by-kind",
    } },
  }));
});

it("drops custom keep times and tool setup when switching back to quick setup", async () => {
  mount();
  await vi.waitFor(() => node("managed-settings-add").click());
  input("managed-location-path", "/scratch");
  node("managed-customize").click();
  await vi.waitFor(() => expect(node<HTMLButtonElement>("managed-location-next").disabled).toBe(false));
  node("managed-location-next").click();
  node("managed-location-next").click();
  input("managed-location-days", "12");
  for (let i = 0; i < 2; i++) {
    document.querySelector<HTMLButtonElement>(".managed-wizard__foot button")!.click();
  }
  node("managed-customize").click();
  await vi.waitFor(() => expect(node<HTMLButtonElement>("managed-location-next").disabled).toBe(false));
  node("managed-location-next").click();
  await vi.waitFor(() => expect(document.body.textContent).toContain(proposed.path));
  expect(dispatch.mock.lastCall![0].EditManagedSettings.edit.draft).toEqual({
    id: "scratch", path: "/scratch", mode: "allocate", kinds: ["all"], layout: "by-kind",
  });
});

it("filters a long list by path and opens details only on request", async () => {
  const values = Array.from({ length: 38 }, (_, i) => [
    { ...savedLocation, key: `root.item${i}.id`, value: `item${i}` },
    { ...savedLocation, key: `paths.item${i}`, descriptionId: "paths.<id>", value: `/build/cache-${i}` },
  ]).flat();
  query.mockResolvedValue({ ManagedSettings: { ...defaults, values } });
  mount();
  await vi.waitFor(() => expect(document.querySelectorAll(".managed-card")).toHaveLength(38));
  expect(document.querySelector(".managed-card__body, .managed-tabs, .managed-stop-btn")).toBeNull();
  input("managed-filter", "CACHE-23");
  expect(document.querySelectorAll(".managed-card")).toHaveLength(1);
  node("managed-details-item23").click();
  expect(node("managed-location-stop-item23")).toBeDefined();
  input("managed-filter", "");
  node("managed-details-item2").click();
  expect(document.querySelectorAll(".managed-card__body")).toHaveLength(1);
  expect(node("managed-details-item23").getAttribute("aria-expanded")).toBe("false");
});

it("keeps the validated draft read-only until Save and retains it on a write failure", async () => {
  mount();
  await vi.waitFor(() => node("managed-settings-add").click());
  expect(document.activeElement).toBe(node("managed-location-path"));
  node("managed-customize").click();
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
  await vi.waitFor(() => expect(node("managed-details-scratch").getAttribute("aria-expanded")).toBe("false"));
  // "retention" also finds History's retention rows, listed first in General;
  // "expiry" is the keep setting's own synonym (managed/describe.rs).
  input("settings-search-input", "expiry");
  expect(node("settings-search-results").textContent).toContain(keep.label);
  node("settings-search-input").dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }));
  await vi.waitFor(() => expect(document.activeElement?.getAttribute("data-setting-id")).toBe("root.scratch.retain_days"));
  expect(document.body.textContent).toContain("/fixture/.helm/managed.toml");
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
  await vi.waitFor(() => node("managed-details-scratch").click());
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
  await vi.waitFor(() => node("managed-details-scratch").click());
  const form = await vi.waitFor(() => keepField().closest("form")!);
  expect(form.textContent).toContain("/fixture/managed.toml");
  expect(form.querySelector('[aria-label="Reset Keep for to default"]')).toBeNull();
});

it("reviews missing paths, cancels without writing and confirms the reviewed set once", async () => {
  const missingLocations = { scratch: "/tmp/scratch", other: "/tmp/other" };
  let removed = false;
  query.mockImplementation(async () => ({ ManagedSettings: { ...defaults, values: removed ? [] : [
    savedLocation, { ...savedLocation, key: "root.other.id", value: "other" },
  ] } }));
  dispatch.mockImplementation(async ({ EditManagedSettings: request }) => {
    if (!request.dry_run) removed = true;
    return { ManagedSettingsChange: { dryRun: request.dry_run, files: [], missingLocations } };
  });
  mount();
  await vi.waitFor(() => node("managed-remove-missing").click());
  await vi.waitFor(() => expect(node("managed-missing-review").textContent).toContain("/tmp/scratch"));
  expect(node("managed-missing-review").textContent).toContain("/tmp/other");
  expect(document.activeElement).toBe(node("managed-missing-cancel"));
  node("managed-missing-cancel").click();
  expect(removed).toBe(false);
  node("managed-remove-missing").click();
  await vi.waitFor(() => node("managed-missing-confirm").click());
  await vi.waitFor(() => expect(document.body.textContent).toContain("Removed 2 missing locations"));
  expect(dispatch.mock.calls.filter(([cmd]) => !cmd.EditManagedSettings.dry_run)).toEqual([
    [{ EditManagedSettings: { edit: { action: "remove-missing", reviewed: missingLocations }, dry_run: false } }],
  ]);
});

it("reports an empty missing-location check without writing", async () => {
  query.mockResolvedValue({ ManagedSettings: { ...defaults, values: [savedLocation] } });
  mount();
  await vi.waitFor(() => node("managed-remove-missing").click());
  await vi.waitFor(() => expect(document.body.textContent).toContain("No missing locations to remove"));
  expect(dispatch.mock.calls.map(([cmd]) => cmd.EditManagedSettings.dry_run)).toEqual([true]);
});

it("requires confirmation and a dry run before removing the saved location from Settings", async () => {
  let removed = false;
  query.mockImplementation(async () => ({ ManagedSettings: { ...defaults, values: removed ? [] : [savedLocation] } }));
  dispatch.mockImplementation(async ({ EditManagedSettings: request }) => {
    if (!request.dry_run) removed = true;
    return { ManagedSettingsChange: { dryRun: request.dry_run, files: [] } };
  });
  mount();
  await vi.waitFor(() => node("managed-details-scratch").click());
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

  node("managed-advanced").click();
  // Automation tab shows the compact Folder types table.
  node("managed-tab-automation").click();
  await vi.waitFor(() => expect(document.body.textContent).toContain("Folder types"));
  expect(document.body.textContent).toContain("Temporary");

  // Tools & Shells tab shows formatted tool labels, counts, active-folder badge, and Session folders.
  node("managed-tab-tools").click();
  await vi.waitFor(() => expect(document.querySelector('[role="switch"][aria-label="Go"]')).not.toBeNull());
  expect(document.querySelector('[role="switch"][aria-label="Gradle"]')).not.toBeNull();
  const toolsText = document.body.textContent ?? "";
  expect(toolsText).toContain("1 in active folder");
  expect(toolsText).toContain("In active folder");
  expect(toolsText).toContain("Project match checked in /projects/helm");
  expect(toolsText).not.toContain("Not detected");
  expect(toolsText).toContain("1 enabled");
  expect(toolsText).toContain("Session folders");

  // Protection tab shows Protection and limits with Shared / This machine scopes and Discard.
  node("managed-tab-protection").click();
  await vi.waitFor(() => expect(document.body.textContent).toContain("Protection and limits"));
  const protectionText = document.body.textContent ?? "";
  expect(protectionText).toContain("Shared");
  expect(protectionText).toContain("This machine");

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

it("formats low free space bytes, avoids literal N-day purge label, renders compact folder type rows, and switches tabs on search", async () => {
  const richDescriptions = [
    { id: "schedule.daily", label: "Check daily", description: "Daily check.", allowedValues: "On/Off", default: "Off", synonyms: ["daily", "schedule"] },
    { id: "root.id", label: "Managed location name", description: "Names a location.", allowedValues: "id", default: "None", synonyms: ["location"] },
    { id: "root.<id>.kinds", label: "Types at this location", description: "Folder types.", allowedValues: "all or array", default: "all", synonyms: ["types"] },
    { id: "root.<id>.kind", label: "Type at this location", description: "Single type.", allowedValues: "type", default: "Unset", synonyms: ["type"] },
    { id: "root.<id>.quarantine_days", label: "Days to keep quarantined folders", description: "Days before delete.", allowedValues: "days", default: "Unset", synonyms: ["quarantine"] },
    { id: "root.<id>.auto_purge", label: "Delete set-aside folders after N days", description: "Deletes set-aside folders.", allowedValues: "bool", default: "Off", synonyms: ["purge"] },
    { id: "root.<id>.low_free_space_bytes", label: "Low free space warning", description: "Warn when low.", allowedValues: "size", default: "Unset", synonyms: ["space"] },
    { id: "kind.retain_days", label: "Days to keep this type", description: "Default keep days.", allowedValues: "days", default: "1", synonyms: ["keep"] },
    { id: "kind.auto_quarantine", label: "Auto-quarantine this type", description: "Auto set-aside.", allowedValues: "bool", default: "Off", synonyms: ["auto"] },
    { id: "kind.auto_purge", label: "Auto-purge this type", description: "Auto delete.", allowedValues: "bool", default: "Off", synonyms: ["auto"] },
    { id: "policy.never_touch", label: "Always keep matching folders", description: "Protects folders.", allowedValues: "patterns", default: "None", synonyms: ["protect"] },
  ];
  query.mockResolvedValue({
    ManagedSettings: {
      kinds: [
        { id: "tmp", label: "Temporary", example: "Short-lived build output", retainDays: 1 },
        { id: "cache", label: "Cache", example: "Reusable downloads", retainDays: null },
      ],
      descriptions: richDescriptions,
      schedule: { installed: false, backend: "Windows Task Scheduler" },
      values: [
        { key: "root.main.id", descriptionId: "root.id", value: "main", source: { kind: "user", path: "/managed.toml" } },
        { key: "root.main.kinds", descriptionId: "root.<id>.kinds", value: ["all"], defaultValue: null, source: { kind: "user", path: "/managed.toml" } },
        { key: "root.main.kind", descriptionId: "root.<id>.kind", value: null, defaultValue: null, source: { kind: "default" } },
        { key: "root.main.quarantine_days", descriptionId: "root.<id>.quarantine_days", value: null, defaultValue: null, source: { kind: "default" } },
        { key: "root.main.auto_purge", descriptionId: "root.<id>.auto_purge", value: false, defaultValue: false, source: { kind: "default" } },
        { key: "root.main.low_free_space_bytes", descriptionId: "root.<id>.low_free_space_bytes", value: 10 * 1024 ** 3, defaultValue: null, source: { kind: "user", path: "/managed.toml" } },
        { key: "kind.tmp.retain_days", descriptionId: "kind.retain_days", value: 1, defaultValue: 1, source: { kind: "default" } },
        { key: "kind.tmp.auto_quarantine", descriptionId: "kind.auto_quarantine", value: false, defaultValue: false, source: { kind: "default" } },
        { key: "kind.tmp.auto_purge", descriptionId: "kind.auto_purge", value: false, defaultValue: false, source: { kind: "default" } },
        { key: "kind.cache.retain_days", descriptionId: "kind.retain_days", value: null, defaultValue: null, source: { kind: "default" } },
        { key: "kind.cache.auto_quarantine", descriptionId: "kind.auto_quarantine", value: false, defaultValue: false, source: { kind: "default" } },
        { key: "kind.cache.auto_purge", descriptionId: "kind.auto_purge", value: false, defaultValue: false, source: { kind: "default" } },
        { key: "policy.never_touch", descriptionId: "policy.never_touch", value: [], defaultValue: [], source: { kind: "default" } },
      ],
      tools: [{ id: "cargo", description: "Cargo build files", detected: false, active: false }],
    },
  });

  mount();
  await vi.waitFor(() => expect(document.querySelector('[data-testid="managed-location-card-main"]')).not.toBeNull());

  node("managed-details-main").click();
  // Low free space formats 10 GiB cleanly as 10G and has an example placeholder.
  const spaceInput = document.querySelector<HTMLInputElement>('[data-setting-id="root.main.low_free_space_bytes"]')!;
  expect(spaceInput.value).toBe("10G");
  expect(spaceInput.placeholder).toContain("10G");

  // Auto-purge does not display literal "after N days" when quarantine_days is unset.
  const autoPurgeSwitch = document.querySelector<HTMLButtonElement>('[data-testid="managed-auto-toggle-root.main.auto_purge"]')!;
  expect(autoPurgeSwitch.getAttribute("aria-label")).toBe("Delete set-aside folders permanently");
  expect(document.body.textContent).not.toContain("after N days");

  // Unified kinds control renders segmented All types instead of a raw textarea.
  expect(document.querySelector('textarea[data-setting-id="root.main.kinds"]')).toBeNull();
  expect(document.querySelector('[data-setting-id="root.main.kinds"] [role="radio"][aria-checked="true"]')?.textContent).toBe("All types");

  // Search for "daily" switches automatically to the Automation tab and focuses schedule.daily.
  input("settings-search-input", "daily");
  node("settings-search-input").dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }));
  await vi.waitFor(() => expect(document.activeElement?.getAttribute("data-setting-id")).toBe("schedule.daily"));

  // Automation tab renders one compact row per folder type (Cache auto-cleanup shows Never, not a switch).
  expect(document.querySelectorAll(".managed-kind-table__row")).toHaveLength(2);
  expect(document.querySelector('[data-testid="managed-kind-auto-quarantine-tmp"]')).not.toBeNull();
  expect(document.querySelector('[data-testid="managed-kind-auto-quarantine-cache"]')).toBeNull();
});

it("auto-configures session folders, auto_env, and all tools in one click for an existing allocate location", async () => {
  const state = {
    root: null as string | null,
    caches: null as string | null,
    scratch: null as string | null,
    autoEnv: false,
    cargo: false,
    npm: true,
  };
  const makeSnap = () => ({
    kinds: [
      { id: "tmp", label: "Temporary", example: "Temp", retainDays: 1 },
      { id: "cache", label: "Cache", example: "Cache", retainDays: null },
      { id: "scratch", label: "Scratch", example: "Scratch", retainDays: 7 },
    ],
    descriptions: [
      { id: "root.id", label: "Name", description: "Name", allowedValues: "id", default: "None", synonyms: [] },
      { id: "root.mode", label: "Mode", description: "Mode", allowedValues: "allocate", default: "observe", synonyms: [] },
      { id: "root.<id>.kinds", label: "Types", description: "Types", allowedValues: "all", default: "all", synonyms: [] },
      { id: "sessions.root", label: "Session folder", description: "Root", allowedValues: "id", default: "Unset", synonyms: [] },
      { id: "sessions.caches", label: "Tool cache", description: "Caches", allowedValues: "id", default: "Unset", synonyms: [] },
      { id: "sessions.scratch", label: "Tool scratch", description: "Scratch", allowedValues: "id", default: "Unset", synonyms: [] },
      { id: "sessions.auto_env", label: "Auto-apply", description: "Auto", allowedValues: "bool", default: "false", synonyms: [] },
    ],
    values: [
      { key: "root.managed-data.id", descriptionId: "root.id", value: "managed-data", source: { kind: "user", path: "/managed.toml" } },
      { key: "root.managed-data.mode", descriptionId: "root.mode", value: "allocate", source: { kind: "user", path: "/managed.toml" } },
      { key: "root.managed-data.kinds", descriptionId: "root.<id>.kinds", value: ["all"], source: { kind: "user", path: "/managed.toml" } },
      { key: "sessions.root", descriptionId: "sessions.root", value: state.root, defaultValue: null, source: state.root ? { kind: "user", path: "/managed.toml" } : { kind: "default" } },
      { key: "sessions.caches", descriptionId: "sessions.caches", value: state.caches, defaultValue: null, source: state.caches ? { kind: "user", path: "/managed.toml" } : { kind: "default" } },
      { key: "sessions.scratch", descriptionId: "sessions.scratch", value: state.scratch, defaultValue: null, source: state.scratch ? { kind: "user", path: "/managed.toml" } : { kind: "default" } },
      { key: "sessions.auto_env", descriptionId: "sessions.auto_env", value: state.autoEnv, defaultValue: false, source: state.autoEnv ? { kind: "user", path: "/managed.toml" } : { kind: "default" } },
    ],
    tools: [
      { id: "cargo", description: "Rust", detected: true, active: state.cargo },
      { id: "npm", description: "npm", detected: false, active: state.npm },
    ],
  });

  query.mockImplementation(async () => ({ ManagedSettings: makeSnap() }));
  dispatch.mockImplementation(async ({ EditManagedSettings: req }) => {
    const edit = req.edit;
    if (edit.action === "set") {
      if (edit.setting === "sessions.root") state.root = edit.value;
      if (edit.setting === "sessions.caches") state.caches = edit.value;
      if (edit.setting === "sessions.scratch") state.scratch = edit.value;
      if (edit.setting === "sessions.auto_env") state.autoEnv = edit.value === "true";
    } else if (edit.action === "set-profile" && edit.id === "cargo") {
      state.cargo = edit.active;
    }
    return { ManagedSettingsChange: { dryRun: req.dry_run, files: [] } };
  });

  mount();
  await vi.waitFor(() => node("managed-advanced").click());
  node("managed-tab-tools").click();
  const btn = await vi.waitFor(() => node<HTMLButtonElement>("managed-auto-configure-btn"));
  expect(btn.disabled).toBe(false);
  expect(btn.textContent).toContain("Auto-configure for managed-data");

  btn.click();
  await vi.waitFor(() => expect(btn.textContent).toContain("All tools configured"));
  expect(btn.disabled).toBe(true);
  expect(state).toEqual({
    root: "managed-data",
    caches: "managed-data",
    scratch: "managed-data",
    autoEnv: true,
    cargo: true,
    npm: true,
  });
});
