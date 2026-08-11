import { beforeEach, describe, expect, it, vi } from "vitest";

import type { SettingsSnapshot, ViewerDefaultMode } from "../generated/api";

const queryMock = vi.fn();
const dispatchMock = vi.fn();
vi.mock("../api", () => ({
  query: (...args: unknown[]) => queryMock(...args),
}));
vi.mock("../coreCommandGateway", () => ({
  dispatch: (...args: unknown[]) => dispatchMock(...args),
}));

const {
  createEditorController,
  createViewerModeController,
  loadToolsSettings,
  VIEWER_MODE_OPTIONS,
  writeEditor,
  writeViewerMode,
} = await import("./tools");

function settingsFixture(overrides: Partial<SettingsSnapshot> = {}): SettingsSnapshot {
  return {
    ui: { first_run_seen: true, theme: "system" },
    keymap: { preset: "helm-default" },
    tools: { editor: "" },
    viewer: { default_mode: "auto" },
    panel: { show_hidden: false, sort_key: "Name", sort_direction: "Asc" },
    safety: { confirm_permanent_delete: true },
    ...overrides,
  };
}

beforeEach(() => {
  queryMock.mockReset();
  dispatchMock.mockReset();
  dispatchMock.mockResolvedValue(null);
});

describe("VIEWER_MODE_OPTIONS", () => {
  it("names exactly the vocabulary `[viewer] default_mode` accepts, in the settings file's own lowercase spelling", () => {
    // The set is `helm_core::settings::ViewerDefaultMode::parse` — auto |
    // text | hex, lowercase on the wire in both directions. `image` is
    // deliberately absent (a detection outcome, not a settable default).
    expect(VIEWER_MODE_OPTIONS.map((option) => option.id)).toEqual([
      "auto",
      "text",
      "hex",
    ]);
    for (const option of VIEWER_MODE_OPTIONS) {
      expect(option.id).toBe(option.id.toLowerCase());
      expect(option.label.length).toBeGreaterThan(0);
    }
  });
});

describe("loadToolsSettings", () => {
  it("reads both fields out of the stored snapshot, not a default", async () => {
    // Discriminating: neither value is its schema default ("" and "auto").
    const fixture = settingsFixture({
      tools: { editor: "nvim" },
      viewer: { default_mode: "hex" },
    });
    queryMock.mockResolvedValueOnce({ Settings: fixture });

    const loaded = await loadToolsSettings();

    expect(queryMock).toHaveBeenCalledWith("Settings");
    expect(loaded).toEqual({ editor: "nvim", viewerMode: "hex" });
  });
});

describe("writeEditor", () => {
  it("sends only `editor` and answers the value the store actually holds", async () => {
    // The store keeps "vi" — different from what was written, so a version
    // that echoed its argument fails here.
    queryMock.mockResolvedValueOnce({
      Settings: settingsFixture({ tools: { editor: "vi" } }),
    });

    const stored = await writeEditor("nvim");

    expect(dispatchMock).toHaveBeenCalledWith({ UpdateSettings: { editor: "nvim" } });
    expect(queryMock).toHaveBeenCalledWith("Settings");
    expect(stored).toBe("vi");
    expect(stored).not.toBe("nvim");
  });

  it("writes the empty string as a real value — empty means 'use the environment'", async () => {
    queryMock.mockResolvedValueOnce({
      Settings: settingsFixture({ tools: { editor: "" } }),
    });

    const stored = await writeEditor("");

    expect(dispatchMock).toHaveBeenCalledWith({ UpdateSettings: { editor: "" } });
    expect(stored).toBe("");
  });
});

describe("writeViewerMode", () => {
  it("sends the lowercase wire spelling under `default_mode` and re-reads the store", async () => {
    queryMock.mockResolvedValueOnce({
      Settings: settingsFixture({ viewer: { default_mode: "text" } }),
    });

    const stored: ViewerDefaultMode = await writeViewerMode("hex");

    expect(dispatchMock).toHaveBeenCalledWith({ UpdateSettings: { default_mode: "hex" } });
    // Discriminating: the store kept "text", not the requested "hex".
    expect(stored).toBe("text");
    expect(stored).not.toBe("hex");
  });
});

/**
 * The section's own wiring of the spec rule — "a refused value is not shown
 * as saved" — as `ToolsSection.tsx` actually builds it, not just as the
 * generic controller implements it. A future edit that hand-rolled a
 * controller here would pass `setting-controls.test.ts` and fail these.
 */
describe("the Tools controls never display a value the store refused", () => {
  it("the viewer-mode list moves its highlight back to the stored mode", async () => {
    let highlightIndex = -1;
    let applied: string | null = null;
    let errorMessage: string | null = null;
    const controller = createViewerModeController({
      onHighlightChange: (index) => {
        highlightIndex = index;
      },
      onApplied: (mode) => {
        applied = mode;
      },
      onError: (message) => {
        errorMessage = message;
      },
    });
    controller.initialize("auto");
    const storedIndex = VIEWER_MODE_OPTIONS.findIndex((option) => option.id === "auto");
    const refusedIndex = VIEWER_MODE_OPTIONS.findIndex((option) => option.id === "hex");
    // Discriminating: the refused row is a different row from the stored one.
    expect(refusedIndex).not.toBe(storedIndex);

    dispatchMock.mockRejectedValueOnce(
      new Error("invalid value `hex` for key `viewer.default_mode`"),
    );
    await controller.select(refusedIndex);

    expect(controller.highlightIndex()).toBe(storedIndex);
    expect(highlightIndex).toBe(storedIndex);
    expect(errorMessage).toMatch(/viewer.default_mode/);
    expect(applied).toBeNull();
  });

  it("the editor field falls back to the stored command when the write is refused", async () => {
    let draft = "";
    let errorMessage: string | null = null;
    const controller = createEditorController({
      onDraftChange: (value) => {
        draft = value;
      },
      onStoredChange: () => {},
      onError: (message) => {
        errorMessage = message;
      },
    });
    controller.initialize("vi");

    controller.setDraft("nvim");
    expect(controller.draft()).toBe("nvim"); // typing is never blocked
    dispatchMock.mockRejectedValueOnce(new Error("settings store I/O error"));
    await controller.submit();

    // Discriminating: the refused draft differs from the stored value.
    expect(controller.draft()).toBe("vi");
    expect(draft).toBe("vi");
    expect(errorMessage).toMatch(/I\/O error/);
  });
});
