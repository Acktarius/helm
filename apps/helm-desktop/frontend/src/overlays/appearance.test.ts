import { beforeEach, describe, expect, it, vi } from "vitest";

import type { SettingsSnapshot, ThemeChoice } from "../generated/api";

const queryMock = vi.fn();
const dispatchMock = vi.fn();
vi.mock("../api", () => ({
  query: (...args: unknown[]) => queryMock(...args),
  dispatch: (...args: unknown[]) => dispatchMock(...args),
}));

const {
  clampThemeIndex,
  loadTheme,
  selectTheme,
  THEME_OPTIONS,
  themeOptionIndex,
  ThemeListController,
} = await import("./appearance");
const { EXPLICIT_THEMES } = await import("../theme");

/** Shape-complete `SettingsSnapshot` fixture (same idiom as
 *  `intro/registry.test.ts`'s `settings()`) — only `ui.theme` varies per test. */
function settingsFixture(theme: ThemeChoice): SettingsSnapshot {
  return {
    ui: { first_run_seen: true, theme },
    keymap: { preset: "helm-default" },
    tools: { editor: "" },
    viewer: { default_mode: "auto" },
    panel: { show_hidden: false, sort_key: "Name", sort_direction: "Asc" },
    safety: { confirm_permanent_delete: true },
  };
}

/**
 * Minimal stand-in for `document.documentElement` — a real attribute store
 * (Map-backed get/set/remove), not a spy that only records calls. Stubbed
 * as `globalThis.document` because vitest's `environment: "node"` (see
 * `../../vite.config.ts`) has no DOM; this is the smallest thing that makes
 * `applyTheme`'s actual attribute mutation (imported unmocked from
 * `../theme`) observable, so "genuinely changes the applied attribute" is an
 * assertion on real resulting state rather than proof a function was called.
 */
class FakeRootElement {
  private attrs = new Map<string, string>();
  getAttribute(name: string): string | null {
    return this.attrs.has(name) ? this.attrs.get(name)! : null;
  }
  setAttribute(name: string, value: string): void {
    this.attrs.set(name, value);
  }
  removeAttribute(name: string): void {
    this.attrs.delete(name);
  }
}

let root: FakeRootElement;

beforeEach(() => {
  queryMock.mockReset();
  dispatchMock.mockReset();
  dispatchMock.mockResolvedValue(null);
  root = new FakeRootElement();
  vi.stubGlobal("document", { documentElement: root });
});

describe("THEME_OPTIONS", () => {
  it("is system plus every explicit theme theme.ts recognizes, derived rather than retyped", () => {
    // Cross-checked against theme.ts's own EXPLICIT_THEMES set rather than a
    // second hand-typed list — the two must never be able to drift apart.
    expect(THEME_OPTIONS.map((option) => option.id)).toEqual([
      "system",
      ...EXPLICIT_THEMES,
    ]);
  });

  it("has no duplicate ids and no blank label", () => {
    const ids = THEME_OPTIONS.map((option) => option.id);
    expect(new Set(ids).size).toBe(ids.length);
    for (const option of THEME_OPTIONS) {
      expect(option.label.length).toBeGreaterThan(0);
    }
  });
});

describe("clampThemeIndex", () => {
  it("clamps against THEME_OPTIONS' own length, not a stand-in number", () => {
    // Discriminating: derived from the real option count so a clamp bound
    // tied to the wrong constant fails here.
    const count = THEME_OPTIONS.length;
    expect(clampThemeIndex(99, count)).toBe(count - 1);
    expect(clampThemeIndex(-1, count)).toBe(0);
    expect(clampThemeIndex(0, 0)).toBe(0);
  });

  it("passes an in-range index through unchanged", () => {
    // Discriminating: an off-by-one clamp would shift this to 0 or 2.
    expect(clampThemeIndex(1, THEME_OPTIONS.length)).toBe(1);
  });
});

describe("loadTheme", () => {
  it("returns the theme Query::Settings actually holds, not a hardcoded default", async () => {
    // Discriminating: "night-helm" is neither the schema default ("system")
    // nor first in THEME_OPTIONS, so a stale-default bug reads back wrong.
    queryMock.mockResolvedValueOnce({ Settings: settingsFixture("night-helm") });

    const theme = await loadTheme();

    expect(queryMock).toHaveBeenCalledWith("Settings");
    expect(theme).toBe("night-helm");
  });

  it("rejects when the bridge answers a different query", async () => {
    queryMock.mockResolvedValueOnce({ Hotlist: [] });

    await expect(loadTheme()).rejects.toThrow(/expected a Settings result/);
  });
});

describe("selectTheme", () => {
  it("dispatches UpdateSettings with the picked theme", async () => {
    queryMock.mockResolvedValueOnce({ Settings: settingsFixture("dark") });

    await selectTheme("dark");

    expect(dispatchMock).toHaveBeenCalledWith({ UpdateSettings: { theme: "dark" } });
  });

  it("re-queries after writing and returns what the store actually holds — not the clicked value — so a refused write can never read back as saved", async () => {
    // The store "refuses" dark and keeps light: the re-query fixture
    // deliberately differs from what was dispatched.
    queryMock.mockResolvedValueOnce({ Settings: settingsFixture("light") });

    const persisted = await selectTheme("dark");

    expect(queryMock).toHaveBeenCalledWith("Settings");
    expect(persisted).toBe("light");
    expect(persisted).not.toBe("dark");
  });

  it("genuinely sets data-theme on the root element to the re-queried value, not the clicked one", async () => {
    queryMock.mockResolvedValueOnce({ Settings: settingsFixture("light") });

    await selectTheme("dark");

    expect(root.getAttribute("data-theme")).toBe("light");
    expect(root.getAttribute("data-theme")).not.toBe("dark");
  });

  it("clears data-theme when the persisted theme is system, mirroring themeAttribute's null mapping", async () => {
    queryMock.mockResolvedValueOnce({ Settings: settingsFixture("system") });

    await selectTheme("night-helm");

    expect(root.getAttribute("data-theme")).toBeNull();
  });
});

describe("themeOptionIndex", () => {
  it("finds the option matching the given theme, not a stand-in constant", () => {
    // Discriminating: "night-helm" is neither index 0 nor 1, so a hardcoded
    // return would fail this.
    expect(themeOptionIndex("night-helm")).toBe(
      THEME_OPTIONS.findIndex((o) => o.id === "night-helm"),
    );
    expect(themeOptionIndex("night-helm")).toBeGreaterThan(0);
  });

  it("falls back to 0 for null (theme not loaded yet)", () => {
    expect(themeOptionIndex(null)).toBe(0);
  });
});

/** Records what `ThemeListController` reports through its callbacks, without
 *  a real solid-js signal or DOM — plain closure state, same idiom as
 *  `FakeRootElement` above. */
function recordThemeListCallbacks() {
  let highlightIndex = 0;
  let appliedTheme: ThemeChoice | null = null;
  let errorMessage: string | null = null;
  return {
    highlightIndex: () => highlightIndex,
    appliedTheme: () => appliedTheme,
    errorMessage: () => errorMessage,
    callbacks: {
      onHighlightChange: (index: number) => {
        highlightIndex = index;
      },
      onThemeApplied: (theme: ThemeChoice) => {
        appliedTheme = theme;
      },
      onError: (message: string | null) => {
        errorMessage = message;
      },
    },
  };
}

describe("ThemeListController", () => {
  beforeEach(() => {
    // These two tests only assert on the *synchronous* highlight index, not
    // on what eventually persists — but selectTheme's fire-and-forget round
    // trip must still resolve to something, not reject unhandled.
    dispatchMock.mockResolvedValue(null);
    queryMock.mockResolvedValue({ Settings: settingsFixture("system") });
  });

  it("three ArrowDown presses fired before any round trip settles land on index 3 (night-helm), not a stale index", () => {
    // THEME_OPTIONS is [system(0), dark(1), light(2), night-helm(3)] — see
    // the THEME_OPTIONS describe block above. Starting from system (index 0)
    // and calling move(1) three times back-to-back, with no await between
    // calls, is exactly "three ArrowDown presses before selectTheme's async
    // dispatch->requery round trip resolves" — the scenario a reviewer
    // measured landing on the wrong theme in the real app.
    const recorder = recordThemeListCallbacks();
    const controller = new ThemeListController(recorder.callbacks);
    controller.initialize("system");
    expect(recorder.highlightIndex()).toBe(0);

    controller.move(1);
    controller.move(1);
    controller.move(1);

    // Discriminating: the stale-index bug this guards against lands on 1
    // (every one of the three presses re-reads the same not-yet-updated
    // "current" theme and computes 0+1), not 3 — so a regression here fails
    // with an actual value distinct from the expected one, not a crash.
    expect(recorder.highlightIndex()).toBe(3);
  });

  it("Enter fired immediately after ArrowDown re-affirms the just-moved highlight, not the previous theme", () => {
    // Second reviewer's finding: ArrowDown then Enter, back-to-back with no
    // await between them, must not revert to the pre-ArrowDown theme.
    const recorder = recordThemeListCallbacks();
    const controller = new ThemeListController(recorder.callbacks);
    controller.initialize("system");

    controller.move(1); // ArrowDown: system -> dark (index 1)
    controller.confirmHighlighted(); // Enter, fired before the ArrowDown round trip settles

    // Discriminating: the revert bug this guards against sends this back to
    // 0 (system) because Enter's stale re-affirm read the pre-ArrowDown
    // theme.
    expect(recorder.highlightIndex()).toBe(1);
  });
});
