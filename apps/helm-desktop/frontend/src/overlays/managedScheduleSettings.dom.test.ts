/** @vitest-environment jsdom */
import { createComponent } from "solid-js";
import { render } from "solid-js/web";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { SettingsOverlay } from "./SettingsOverlay";

const { query, dispatch } = vi.hoisted(() => ({ query: vi.fn(), dispatch: vi.fn() }));
vi.mock("../api", () => ({ query }));
vi.mock("../coreCommandGateway", () => ({ dispatch }));
vi.mock("./AppearanceSection", () => ({ AppearanceSection: () => null }));
vi.mock("./KeymapSection", () => ({ KeymapSection: () => null }));
vi.mock("./ToolsSection", () => ({ ToolsSection: () => null }));
vi.mock("./GeneralSection", () => ({ GeneralSection: () => null }));
vi.mock("./VcsSection", () => ({ VcsSection: () => null }));

const descriptions = [
  {
    id: "schedule.daily",
    label: "Check daily",
    description: "Installs a user-level daily task in your operating system’s scheduler.",
    allowedValues: "On or Off",
    default: "Off",
    riskNote: "Runs helm-cli managed run-scheduled once per day as your user; by default it writes a report and changes no files.",
    synonyms: ["schedule", "daily", "timer"],
  },
  {
    id: "root.id",
    label: "Managed location name",
    description: "Names a location.",
    allowedValues: "id",
    default: "None",
    synonyms: ["location"],
  },
  {
    id: "root.<id>.quarantine_days",
    label: "Days to keep quarantined folders",
    description: "Days before purge.",
    allowedValues: "Whole days",
    default: "Unset",
    synonyms: ["quarantine"],
  },
  {
    id: "root.<id>.auto_quarantine",
    label: "Set aside expired folders automatically",
    description: "Moves expired folders from closed sessions into quarantine during the daily check.",
    allowedValues: "true or false",
    default: "Off",
    riskNote: "During the daily check, Helm will move expired folders from closed sessions in this location into quarantine; open sessions stay untouched.",
    synonyms: ["auto", "automatic", "quarantine"],
  },
  {
    id: "root.<id>.auto_purge",
    label: "Delete set-aside folders after N days",
    description: "Permanently deletes quarantined folders after the keep period.",
    allowedValues: "true or false",
    default: "Off",
    riskNote: "During the daily check, Helm will permanently delete quarantined folders in this location once they pass the quarantine keep period; deleted folders cannot be restored.",
    synonyms: ["auto", "purge", "delete"],
  },
];

function makeSnapshot(installed: boolean, autoQuarantine = false, autoPurge = false) {
  return {
    kinds: [],
    tools: [],
    descriptions,
    schedule: { installed, backend: "Windows Task Scheduler", taskName: "HelmManagedFoldersCheck" },
    values: [
      { key: "root.scratch.id", descriptionId: "root.id", value: "scratch", source: { kind: "user", path: "/managed.toml" } },
      { key: "root.scratch.quarantine_days", descriptionId: "root.<id>.quarantine_days", value: 7, defaultValue: null, source: { kind: "user", path: "/managed.toml" } },
      { key: "root.scratch.auto_quarantine", descriptionId: "root.<id>.auto_quarantine", value: autoQuarantine, defaultValue: false, source: autoQuarantine ? { kind: "user", path: "/managed.toml" } : { kind: "default" } },
      { key: "root.scratch.auto_purge", descriptionId: "root.<id>.auto_purge", value: autoPurge, defaultValue: false, source: autoPurge ? { kind: "user", path: "/managed.toml" } : { kind: "default" } },
    ],
  };
}

let dispose: (() => void) | undefined;

function mount() {
  dispose = render(() => createComponent(SettingsOverlay, {
    onDismissed: vi.fn(),
    onCommandRegistryChange: vi.fn(),
    initialSection: "managed",
  }), document.body);
  document.getElementById("settings-section-option-managed")?.click();
}

beforeEach(() => {
  vi.stubGlobal("requestAnimationFrame", (cb: FrameRequestCallback) => setTimeout(() => cb(Date.now()), 0));
  if (!HTMLDialogElement.prototype.showModal) {
    HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  }
  query.mockReset();
  dispatch.mockReset();
});

afterEach(() => {
  dispose?.();
  vi.unstubAllGlobals();
});

it("disables automatic options until Check daily is installed and requires confirmation when enabling", async () => {
  let installed = false;
  let autoQ = false;
  query.mockImplementation(async () => ({ ManagedSettings: makeSnapshot(installed, autoQ) }));
  dispatch.mockImplementation(async (command: Record<string, unknown>) => {
    if ("SetManagedSchedule" in command) {
      const req = command.SetManagedSchedule as { enabled: boolean };
      installed = req.enabled;
      return { ManagedSchedule: { installed, backend: "Windows Task Scheduler", taskName: "HelmManagedFoldersCheck" } };
    }
    if ("EditManagedSettings" in command) {
      const req = command.EditManagedSettings as { edit: { setting?: string; value?: string }; dry_run: boolean };
      if (!req.dry_run && req.edit.setting === "root.scratch.auto_quarantine") {
        autoQ = req.edit.value === "true";
      }
      return { ManagedSettingsChange: { dryRun: req.dry_run, files: [] } };
    }
    return {};
  });

  mount();
  await vi.waitFor(() => document.querySelector<HTMLButtonElement>('[data-testid="managed-details-scratch"]')!.click());
  await vi.waitFor(() => {
    expect(document.querySelector('[data-testid="managed-auto-toggle-root.scratch.auto_quarantine"]')).not.toBeNull();
  });

  const autoQBtn = () => document.querySelector<HTMLButtonElement>('[data-testid="managed-auto-toggle-root.scratch.auto_quarantine"]')!;
  const autoPBtn = () => document.querySelector<HTMLButtonElement>('[data-testid="managed-auto-toggle-root.scratch.auto_purge"]')!;
  const scheduleBtn = () => document.querySelector<HTMLButtonElement>('[data-testid="managed-schedule-toggle"]')!;

  // Automatic options are disabled until Check daily is installed, with a direct link to Automation.
  expect(autoQBtn().disabled).toBe(true);
  expect(autoPBtn().disabled).toBe(true);
  expect(autoPBtn().getAttribute("aria-label")).toBe("Delete set-aside folders after 7 days");
  expect(document.querySelector('[data-testid="managed-schedule-gate-scratch"]')?.textContent).toContain("Check daily");

  // Jump straight to Automation via the inline gate button and install Check daily.
  document.querySelector<HTMLButtonElement>('[data-testid="managed-open-automation-scratch"]')!.click();
  await vi.waitFor(() => expect(scheduleBtn()).not.toBeNull());
  scheduleBtn().click();
  await vi.waitFor(() => expect(scheduleBtn().getAttribute("aria-checked")).toBe("true"));

  // Return to Locations; automatic options are now unlocked.
  document.querySelector<HTMLButtonElement>('[data-testid="managed-tab-locations"]')!.click();
  await vi.waitFor(() => expect(autoQBtn().disabled).toBe(false));
  expect(autoPBtn().disabled).toBe(false);

  // Turning on automatic set-aside asks for confirmation with consequence sentence; Cancel saves nothing.
  autoQBtn().click();
  await vi.waitFor(() => {
    expect(document.querySelector('[data-testid="managed-auto-confirm-root.scratch.auto_quarantine"]')).not.toBeNull();
  });
  const confirmBox = document.querySelector('[data-testid="managed-auto-confirm-root.scratch.auto_quarantine"]')!;
  expect(confirmBox.textContent).toContain("closed sessions");
  expect(confirmBox.textContent).toContain("scratch");
  expect(autoQ).toBe(false);

  document.querySelector<HTMLButtonElement>('[data-testid="managed-auto-cancel-root.scratch.auto_quarantine"]')!.click();
  await vi.waitFor(() => {
    expect(document.querySelector('[data-testid="managed-auto-confirm-root.scratch.auto_quarantine"]')).toBeNull();
  });
  expect(autoQ).toBe(false);

  // Confirming saves the setting.
  autoQBtn().click();
  await vi.waitFor(() => {
    expect(document.querySelector('[data-testid="managed-auto-accept-root.scratch.auto_quarantine"]')).not.toBeNull();
  });
  document.querySelector<HTMLButtonElement>('[data-testid="managed-auto-accept-root.scratch.auto_quarantine"]')!.click();
  await vi.waitFor(() => expect(autoQBtn().getAttribute("aria-checked")).toBe("true"));
  expect(autoQ).toBe(true);
});
