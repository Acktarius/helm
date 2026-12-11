/** @vitest-environment jsdom */
import { createComponent } from "solid-js";
import { render } from "solid-js/web";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ManagedWiringRequest, Query } from "../generated/api";
import { ManagedFoldersSettings } from "./ManagedFoldersSettings";

const { query, pickFolder, execute, dispatch } = vi.hoisted(() => ({
  query: vi.fn(),
  pickFolder: vi.fn(),
  execute: vi.fn(),
  dispatch: vi.fn(),
}));
vi.mock("../api", () => ({ query, pickFolder }));
vi.mock("../coreCommandGateway", () => ({ execute, dispatch }));

let dispose: (() => void) | undefined;

const EMPTY_WINDOW = { pending: false, offset: 0, total: 0, counts: {}, issues: [], rows: [] };

const wiringRequests = () =>
  query.mock.calls
    .map(([q]) => q as Query)
    .filter((q): q is { ManagedWiring: { request: ManagedWiringRequest } } => typeof q === "object" && "ManagedWiring" in q)
    .map((q) => q.ManagedWiring.request);

const byTestId = <T extends HTMLElement>(id: string) => document.querySelector<T>(`[data-testid="${id}"]`);

/** Queries answer a preview window, and wiring status or repair unless `wiringFails`. */
function answer(wiringFails = false) {
  query.mockImplementation(async (q: Query) => {
    if (typeof q === "object" && "ManagedWiring" in q) {
      if (wiringFails) throw new Error("no access to the user environment");
      const request = q.ManagedWiring.request;
      const state = request.action === "status" ? "missing" : "ok";
      return {
        ManagedWiring: {
          action: request.action,
          dryRun: request.dryRun ?? false,
          probe: "fresh environment",
          restartNeeded: request.action === "repair",
          systemTemp: request.systemTemp ?? false,
          items: [
            { id: "helm-cli", label: "helm-cli for hooks", state: "ok", detail: "" },
            { id: "user-env", label: "Tool cache folders for all programs", state, detail: "" },
            { id: "system-temp", label: "System-wide temp folder", state: "off", detail: "" },
            { id: "shell-hook:bash", label: "Bash hook", state, detail: "" },
            { id: "claude-hook", label: "Claude Code session hook", state, detail: "" },
            { id: "folders", label: "Session folders", state, detail: "" },
          ],
        },
      };
    }
    return { ManagedReportWindow: EMPTY_WINDOW };
  });
}

async function openPreview() {
  dispose = render(
    () =>
      createComponent(ManagedFoldersSettings, {
        snapshot: {
          kinds: [
            { id: "tmp", label: "Temporary", example: "Build temp", retainDays: 1 },
            { id: "cache", label: "Cache", example: "Build cache", retainDays: null },
          ],
          descriptions: [],
          values: [],
          tools: [],
        },
        busy: false,
        onReload: vi.fn().mockResolvedValue(undefined),
        trackWrite: (fn) => fn,
      }),
    document.body,
  );
  byTestId<HTMLButtonElement>("managed-settings-add")!.click();
  document.querySelector<HTMLInputElement>('[data-testid="managed-customize"]')!.click();
  const pathInput = byTestId<HTMLInputElement>("managed-location-path")!;
  pathInput.value = "S:\\work";
  pathInput.dispatchEvent(new Event("input", { bubbles: true }));
  await vi.waitFor(() => expect(byTestId<HTMLButtonElement>("managed-location-next")!.disabled).toBe(false));
  for (let i = 0; i < 3; i++) byTestId<HTMLButtonElement>("managed-location-next")!.click();
  await vi.waitFor(() => expect(byTestId<HTMLButtonElement>("managed-location-save")!.disabled).toBe(false));
}

beforeEach(() => {
  query.mockReset();
  pickFolder.mockReset().mockResolvedValue(null);
  execute.mockReset().mockResolvedValue(null);
  dispatch.mockReset().mockImplementation(async (cmd?: { EditManagedSettings?: { dry_run: boolean } }) => ({
    ManagedSettingsChange: { dryRun: cmd?.EditManagedSettings?.dry_run ?? true, files: [] },
  }));
});

afterEach(() => {
  dispose?.();
  dispose = undefined;
  document.body.innerHTML = "";
});

describe("Add-location wizard tool wiring", () => {
  it("lists the wiring with checkboxes and applies the checked items after saving", async () => {
    answer();
    await openPreview();
    await vi.waitFor(() => expect(byTestId("managed-location-wiring-user-env")).not.toBeNull());
    const box = (id: string) => byTestId<HTMLInputElement>(`managed-location-wiring-${id}`);
    expect(box("user-env")!.checked).toBe(true);
    expect(box("shell-hook:bash")!.checked).toBe(true);
    expect(box("claude-hook")!.checked).toBe(true);
    expect(box("system-temp")!.checked).toBe(false);
    expect(box("helm-cli")).toBeNull();
    expect(box("folders")).toBeNull();
    expect(document.body.textContent).not.toContain("cannot write temp files");

    box("system-temp")!.click();
    expect(document.body.textContent).toContain("cannot write temp files");
    box("claude-hook")!.click();
    expect(wiringRequests()).toEqual([{ action: "status" }]);

    byTestId<HTMLButtonElement>("managed-location-save")!.click();
    await vi.waitFor(() => expect(wiringRequests()).toHaveLength(2));
    expect(wiringRequests()[1]).toEqual({
      action: "repair",
      only: ["user-env", "system-temp", "shell-hook:bash", "folders"],
      systemTemp: true,
    });
    await vi.waitFor(() => expect(document.body.textContent).toContain("Location saved and tool wiring set up."));
    expect(document.body.textContent).toContain("Restart programs that are already open");
  });

  it("keeps Save location disabled until the wiring check answers", async () => {
    answer();
    let release: () => void = () => {};
    const gate = new Promise<void>((resolve) => (release = resolve));
    const answered = query.getMockImplementation()!;
    query.mockImplementation(async (q: Query) => {
      if (typeof q === "object" && "ManagedWiring" in q) await gate;
      return answered(q);
    });
    dispose = render(
      () =>
        createComponent(ManagedFoldersSettings, {
          snapshot: {
            kinds: [{ id: "tmp", label: "Temporary", example: "Build temp", retainDays: 1 }],
            descriptions: [],
            values: [],
            tools: [],
          },
          busy: false,
          onReload: vi.fn().mockResolvedValue(undefined),
          trackWrite: (fn) => fn,
        }),
      document.body,
    );
    byTestId<HTMLButtonElement>("managed-settings-add")!.click();
    document.querySelector<HTMLInputElement>('[data-testid="managed-customize"]')!.click();
    const pathInput = byTestId<HTMLInputElement>("managed-location-path")!;
    pathInput.value = "S:\\work";
    pathInput.dispatchEvent(new Event("input", { bubbles: true }));
    await vi.waitFor(() => expect(byTestId<HTMLButtonElement>("managed-location-next")!.disabled).toBe(false));
    for (let i = 0; i < 3; i++) byTestId<HTMLButtonElement>("managed-location-next")!.click();
    await vi.waitFor(() => expect(document.body.textContent).toContain("Checking tool wiring"));
    await new Promise((resolve) => setTimeout(resolve, 50));
    expect(byTestId<HTMLButtonElement>("managed-location-save")!.disabled).toBe(true);

    release();
    await vi.waitFor(() => expect(byTestId<HTMLButtonElement>("managed-location-save")!.disabled).toBe(false));
    expect(byTestId("managed-location-wiring-user-env")).not.toBeNull();
  });

  it("still saves the location when the wiring cannot be checked, and wires nothing", async () => {
    answer(true);
    await openPreview();
    await vi.waitFor(() => expect(document.body.textContent).toContain("no access to the user environment"));

    byTestId<HTMLButtonElement>("managed-location-save")!.click();
    await vi.waitFor(() => expect(document.body.textContent).toContain("Location saved."));
    expect(wiringRequests()).toEqual([{ action: "status" }]);
  });

  it("reports a failed wiring step after the location is saved", async () => {
    answer();
    await openPreview();
    await vi.waitFor(() => expect(byTestId("managed-location-wiring-user-env")).not.toBeNull());
    query.mockImplementation(async (q: Query) => {
      if (typeof q === "object" && "ManagedWiring" in q) throw new Error("profile is read-only");
      return { ManagedReportWindow: EMPTY_WINDOW };
    });
    byTestId<HTMLButtonElement>("managed-location-save")!.click();
    await vi.waitFor(() =>
      expect(document.body.textContent).toContain("Location saved, but tool wiring failed: profile is read-only"),
    );
  });
});
