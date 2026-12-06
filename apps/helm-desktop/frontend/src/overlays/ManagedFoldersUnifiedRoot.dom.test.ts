/** @vitest-environment jsdom */
import { createComponent } from "solid-js";
import { render } from "solid-js/web";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CommandInfo, Query } from "../generated/api";
import { toolbarToolsGroups, withManagedBadge } from "../toolbar/toolsMenu";
import { composeSwitcherGroups } from "./locationsSwitcher";
import { ManagedFoldersOverlay } from "./ManagedFoldersOverlay";
import { ManagedLocationWizard } from "./ManagedLocationWizard";

const { query, execute, dispatch } = vi.hoisted(() => ({
  query: vi.fn(),
  execute: vi.fn(),
  dispatch: vi.fn(),
}));
vi.mock("../api", () => ({ query }));
vi.mock("../coreCommandGateway", () => ({ execute, dispatch }));

let dispose: (() => void) | undefined;

beforeEach(() => {
  query.mockReset();
  execute.mockReset().mockResolvedValue(null);
  dispatch.mockReset().mockResolvedValue({ ManagedSettingsChange: { dryRun: true, files: [] } });
  Object.defineProperty(HTMLDialogElement.prototype, "showModal", {
    configurable: true,
    value: function () {
      this.open = true;
    },
  });
});

afterEach(() => {
  dispose?.();
  dispose = undefined;
  document.body.innerHTML = "";
});

describe("Group 4: quick access, unified root wizard, and Scan & Move", () => {
  it("t4_2 includes Managed Folders in Tools menu with cached reclaimable badge and Managed group in Locations", () => {
    const commands: CommandInfo[] = [
      {
        id: "managed.view",
        title: "Managed Folders",
        category: "Ui",
        bindings: ["Ctrl+Shift+M"],
        description: "Report managed folders",
        args_schema: {},
      },
      {
        id: "select.calculate_all_dir_sizes",
        title: "Calculate all folder sizes",
        category: "Selection",
        bindings: [],
        description: "",
        args_schema: {},
      },
    ];

    const groups = withManagedBadge(toolbarToolsGroups(commands), 3);
    const managedAction = groups
      .flatMap((g) => g.actions)
      .find((a) => a.id === "managed.view");
    expect(managedAction).toBeDefined();
    expect(managedAction?.title).toBe("Managed Folders");
    expect(managedAction?.badge).toBe("3 to review");

    const switcher = composeSwitcherGroups({
      locations: [
        {
          action: "open",
          actionCopy: "Open",
          locationId: "managed:main",
          locationIdForOpen: "managed:main",
          label: "main",
          kind: "Managed",
          root: "/managed",
          availability: "Available",
          availabilityCopy: "",
          totalBytes: null,
          availableBytes: null,
          capacityCopy: "",
          usedRatio: null,
        },
        {
          action: "open",
          actionCopy: "Open",
          locationId: "managed:main:quarantine",
          locationIdForOpen: "managed:main:quarantine",
          label: "main — Quarantine",
          kind: "Managed",
          root: "/managed/.helm-quarantine",
          availability: "Available",
          availabilityCopy: "",
          totalBytes: null,
          availableBytes: null,
          capacityCopy: "",
          usedRatio: null,
        },
      ],
      catalogue: [],
      filter: "",
    });
    const managedGroup = switcher.find((g) => (g.title as string) === "Managed");
    expect(managedGroup?.rows.map((r) => r.key)).toEqual([
      "managed:main",
      "managed:main:quarantine",
    ]);
  });

  it("t4_3 defaults ManagedLocationWizard to All types (unified root) with auto-configure tools and Pin to Favorites", async () => {
    const onSave = vi.fn().mockResolvedValue(undefined);
    query.mockResolvedValue({
      ManagedReportWindow: {
        pending: false,
        offset: 0,
        total: 0,
        counts: {},
        issues: [],
        rows: [],
      },
    });
    dispose = render(
      () =>
        createComponent(ManagedLocationWizard, {
          settings: {
            kinds: [
              { id: "tmp", label: "Temporary", example: "Build temp", retainDays: 1 },
              { id: "cache", label: "Cache", example: "Build cache", retainDays: null },
              { id: "scratch", label: "Scratch", example: "Scratch work", retainDays: 7 },
            ],
            descriptions: [],
            values: [],
            tools: [],
          },
          busy: false,
          onCancel: vi.fn(),
          onSave,
        }),
      document.body,
    );

    const pathInput = document.querySelector<HTMLInputElement>('[data-testid="managed-location-path"]')!;
    pathInput.value = "/dev/managed";
    pathInput.dispatchEvent(new Event("input", { bubbles: true }));

    await vi.waitFor(() => {
      const nextBtn = document.querySelector<HTMLButtonElement>('[data-testid="managed-location-next"]')!;
      expect(nextBtn.disabled).toBe(false);
    });
    document.querySelector<HTMLButtonElement>('[data-testid="managed-location-next"]')!.click();

    // Type step defaults to All types (unified root) + auto-configure tools checked
    const scopeAll = document.querySelector<HTMLInputElement>('[data-testid="managed-scope-all"]');
    expect(scopeAll?.checked).toBe(true);
    const autoTools = document.querySelector<HTMLInputElement>('[data-testid="managed-location-auto-tools"]');
    expect(autoTools?.checked).toBe(true);

    document.querySelector<HTMLButtonElement>('[data-testid="managed-location-next"]')!.click();
    document.querySelector<HTMLButtonElement>('[data-testid="managed-location-next"]')!.click();

    // Preview step offers Pin to Favorites toggle
    const pinFav = document.querySelector<HTMLInputElement>('[data-testid="managed-location-pin-favorite"]');
    expect(pinFav).not.toBeNull();
    pinFav!.click();

    await vi.waitFor(() => {
      const saveBtn = document.querySelector<HTMLButtonElement>('[data-testid="managed-location-save"]')!;
      expect(saveBtn.disabled).toBe(false);
    });
    document.querySelector<HTMLButtonElement>('[data-testid="managed-location-save"]')!.click();

    await vi.waitFor(() => expect(onSave).toHaveBeenCalledTimes(1));
    const [edit, options] = onSave.mock.calls[0]!;
    expect(edit).toMatchObject({
      action: "add-location",
      draft: {
        mode: "allocate",
        kinds: ["all"],
        layout: "by-kind",
        autoConfigureTools: true,
      },
    });
    expect(options).toEqual({ pinToFavorites: true });
  });

  it("t4_5 runs Scan & Move review in ManagedFoldersOverlay and confirms only checked candidates", async () => {
    query.mockImplementation(async (request: Query) => {
      if (request === "ManagedMutation") return { ManagedMutation: { state: "idle" } };
      if (typeof request === "object" && "ManagedReportWindow" in request) {
        return {
          ManagedReportWindow: {
            pending: false,
            offset: 0,
            total: 0,
            counts: {},
            issues: [],
            rows: [],
          },
        };
      }
      if (typeof request === "object" && "ManagedScan" in request) {
        return {
          ManagedScan: {
            version: 1,
            roots: ["/projects"],
            totalBytes: 3000,
            visitedEntries: 20,
            incomplete: false,
            skippedManagedRoots: 0,
            skippedProtected: 0,
            warnings: [],
            candidates: [
              {
                path: "/projects/app/target",
                kind: "cache",
                tool: "cargo",
                bytes: 2000,
                targetRoot: "main",
                recommendedAction: "move_and_link",
                reason: "Move and link",
                sameVolume: true,
                crossVolumeWarning: false,
              },
              {
                path: "/projects/web/playwright-report",
                kind: "evidence",
                tool: "playwright",
                bytes: 1000,
                targetRoot: "main",
                recommendedAction: "move",
                reason: "Move evidence",
                sameVolume: true,
                crossVolumeWarning: false,
              },
            ],
          },
        };
      }
      if (typeof request === "object" && "ManagedIntake" in request) {
        return {
          ManagedIntake: {
            planId: "blake3:abc",
            dryRun: false,
            job: 7,
            movedBytes: 2000,
            items: [
              {
                path: "/projects/app/target",
                action: "move_and_link",
                status: "moved_and_linked",
                destination: "/managed/cache/app-target",
                link: "/projects/app/target",
                bytes: 2000,
              },
            ],
          },
        };
      }
      throw new Error(`Unexpected query: ${JSON.stringify(request)}`);
    });

    dispose = render(
      () =>
        createComponent(ManagedFoldersOverlay, {
          onClose: vi.fn(),
          onOpenFolder: vi.fn(),
          onOperations: vi.fn(),
        }),
      document.body,
    );

    const scanTab = document.querySelector<HTMLButtonElement>('[data-testid="managed-tab-scan"]');
    expect(scanTab).not.toBeNull();
    scanTab!.click();

    const scanInput = document.querySelector<HTMLInputElement>('[data-testid="managed-scan-roots"]')!;
    scanInput.value = "/projects";
    scanInput.dispatchEvent(new Event("input", { bubbles: true }));
    document.querySelector<HTMLButtonElement>('[data-testid="managed-scan-run"]')!.click();

    await vi.waitFor(() => {
      expect(document.querySelectorAll('[data-testid="managed-scan-row"]').length).toBe(2);
    });

    // Uncheck the second candidate so only the first is moved
    const checkboxes = document.querySelectorAll<HTMLInputElement>('[data-testid="managed-scan-check"]');
    checkboxes[1]!.click();

    document.querySelector<HTMLButtonElement>('[data-testid="managed-intake-confirm"]')!.click();

    await vi.waitFor(() => {
      const intakeCall = query.mock.calls.find(
        ([arg]) => typeof arg === "object" && arg !== null && "ManagedIntake" in arg,
      );
      expect(intakeCall).toBeDefined();
      expect(intakeCall![0].ManagedIntake.items).toHaveLength(1);
      expect(intakeCall![0].ManagedIntake.items[0].path).toBe("/projects/app/target");
    });
  });
});
