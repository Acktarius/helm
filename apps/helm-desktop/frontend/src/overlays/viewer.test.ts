import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it, vi } from "vitest";

import type {
  Command,
  Query,
  QueryResult,
  ViewResult,
} from "../generated/api";
import { VIEW_WINDOW_LEN, createViewerController, dismissViewer, focusPaneRows } from "./viewer";

function textFixture(overrides: Partial<ViewResult> = {}): ViewResult {
  return {
    path: "/notes.txt",
    mode: "text",
    encoding: "utf8",
    file_size: 4096,
    payload: {
      Text: {
        exhausted: false,
        indexed_lines: 3,
        lines: [
          { byte_offset: 0, line_index: 0, text: "alpha" },
          { byte_offset: 6, line_index: 1, text: "beta" },
        ],
        spans: [],
      },
    },
    ...overrides,
  };
}

function hexFixture(overrides: Partial<ViewResult> = {}): ViewResult {
  return {
    path: "/notes.txt",
    mode: "hex",
    encoding: null,
    file_size: 4096,
    payload: {
      Hex: {
        rows: [
          { offset: 0, hex: "61 6c", ascii: "al" },
          { offset: 2, hex: "70 68", ascii: "ph" },
        ],
      },
    },
    ...overrides,
  };
}

function assertEveryViewQueryBounded(calls: Query[]): void {
  for (const q of calls) {
    expect(typeof q).toBe("object");
    expect(q).toHaveProperty("View");
    if (typeof q === "object" && "View" in q) {
      expect(q.View.len).toBe(VIEW_WINDOW_LEN);
      expect(q.View.len).toBeLessThanOrEqual(VIEW_WINDOW_LEN);
      // Guard against whole-file fetch: len must stay the documented page size.
      expect(q.View.len).not.toBeGreaterThan(VIEW_WINDOW_LEN);
    }
  }
}

describe("createViewerController", () => {
  it("initial load requests a bounded View query and stores text lines from the fixture", async () => {
    const fixture = textFixture();
    const expectedLines =
      "Text" in fixture.payload ? fixture.payload.Text.lines : [];
    const queries: Query[] = [];
    const runQuery = vi.fn(async (q: Query): Promise<QueryResult> => {
      queries.push(q);
      return { View: fixture };
    });

    const viewer = createViewerController({
      query: runQuery,
      dispatch: async () => null,
    });
    await viewer.loadWindow(0);

    expect(runQuery).toHaveBeenCalledTimes(1);
    expect(queries[0]).toEqual({
      View: { offset: 0, len: VIEW_WINDOW_LEN },
    });
    assertEveryViewQueryBounded(queries);

    const snap = viewer.snapshot();
    expect(snap.loading).toBe(false);
    expect(snap.error).toBeNull();
    expect(snap.path).toBe(fixture.path);
    expect(snap.mode).toBe(fixture.mode);
    expect(snap.encoding).toBe(fixture.encoding);
    expect(snap.fileSize).toBe(fixture.file_size);
    expect(snap.textLines).toEqual(expectedLines);
    expect(snap.textLines).toHaveLength(expectedLines.length);
    // Discriminating: first line text ≠ last — a bug that duplicated one line
    // would still pass a length-only check.
    expect(snap.textLines![0]!.text).not.toBe(snap.textLines![1]!.text);
    expect(snap.exhausted).toBe(false);
    expect(snap.hexRows).toBeNull();
    expect(snap.imageInfo).toBeNull();
    expect(snap.offset).toBe(0);
  });

  it("page advance requests the next window with the same len bound", async () => {
    const page0 = textFixture({
      payload: {
        Text: {
          exhausted: false,
          indexed_lines: 3,
          lines: [{ byte_offset: 0, line_index: 0, text: "page-zero" }],
          spans: [],
        },
      },
    });
    const page1 = textFixture({
      payload: {
        Text: {
          exhausted: true,
          indexed_lines: 3,
          lines: [
            {
              byte_offset: 100,
              line_index: VIEW_WINDOW_LEN,
              text: "page-one",
            },
          ],
          spans: [],
        },
      },
    });
    const queries: Query[] = [];
    const runQuery = vi.fn(async (q: Query): Promise<QueryResult> => {
      queries.push(q);
      if (typeof q === "object" && "View" in q && q.View.offset === 0) {
        return { View: page0 };
      }
      return { View: page1 };
    });

    const viewer = createViewerController({
      query: runQuery,
      dispatch: async () => null,
    });
    await viewer.loadWindow(0);
    await viewer.loadNextPage();

    expect(queries).toHaveLength(2);
    expect(queries[1]).toEqual({
      View: { offset: VIEW_WINDOW_LEN, len: VIEW_WINDOW_LEN },
    });
    assertEveryViewQueryBounded(queries);

    const snap = viewer.snapshot();
    expect(snap.offset).toBe(VIEW_WINDOW_LEN);
    expect(snap.textLines![0]!.text).toBe("page-one");
    expect(snap.textLines![0]!.text).not.toBe("page-zero");
    expect(snap.exhausted).toBe(true);
  });

  it("setMode hex dispatches view.set_mode then re-queries and stores hex rows", async () => {
    const text = textFixture();
    const hex = hexFixture();
    const expectedRows = "Hex" in hex.payload ? hex.payload.Hex.rows : [];
    const commands: Command[] = [];
    const queries: Query[] = [];
    const runQuery = vi.fn(async (q: Query): Promise<QueryResult> => {
      queries.push(q);
      if (queries.length === 1) return { View: text };
      return { View: hex };
    });
    const runDispatch = vi.fn(async (c: Command): Promise<QueryResult | null> => {
      commands.push(c);
      return null;
    });

    const viewer = createViewerController({
      query: runQuery,
      dispatch: runDispatch,
    });
    await viewer.loadWindow(0);
    await viewer.setMode("hex");

    expect(commands).toEqual([
      { Execute: { id: "view.set_mode", args: { mode: "hex" } } },
    ]);
    // set_mode must precede the re-query.
    expect(runDispatch.mock.invocationCallOrder[0]!).toBeLessThan(
      runQuery.mock.invocationCallOrder[1]!,
    );
    expect(queries[1]).toEqual({
      View: { offset: 0, len: VIEW_WINDOW_LEN },
    });
    assertEveryViewQueryBounded(queries);

    const snap = viewer.snapshot();
    expect(snap.mode).toBe(hex.mode);
    expect(snap.hexRows).toEqual(expectedRows);
    expect(snap.hexRows![0]!.ascii).not.toBe(snap.hexRows![1]!.ascii);
    expect(snap.textLines).toBeNull();
    expect(snap.error).toBeNull();
  });

  it("goto dispatches view.goto then re-queries at the new offset", async () => {
    const gotoOffset = 120;
    const initial = textFixture();
    const jumped = textFixture({
      payload: {
        Text: {
          exhausted: false,
          indexed_lines: 3,
          lines: [
            { byte_offset: 500, line_index: gotoOffset, text: "jumped-line" },
          ],
          spans: [],
        },
      },
    });
    const commands: Command[] = [];
    const queries: Query[] = [];
    const runQuery = vi.fn(async (q: Query): Promise<QueryResult> => {
      queries.push(q);
      if (typeof q === "object" && "View" in q && q.View.offset === gotoOffset) {
        return { View: jumped };
      }
      return { View: initial };
    });
    const runDispatch = vi.fn(async (c: Command): Promise<QueryResult | null> => {
      commands.push(c);
      return null;
    });

    const viewer = createViewerController({
      query: runQuery,
      dispatch: runDispatch,
    });
    await viewer.loadWindow(0);
    await viewer.goto(gotoOffset);

    expect(commands).toEqual([
      { Execute: { id: "view.goto", args: { offset: gotoOffset } } },
    ]);
    expect(runDispatch.mock.invocationCallOrder[0]!).toBeLessThan(
      runQuery.mock.invocationCallOrder[1]!,
    );
    expect(queries[1]).toEqual({
      View: { offset: gotoOffset, len: VIEW_WINDOW_LEN },
    });
    assertEveryViewQueryBounded(queries);

    const snap = viewer.snapshot();
    expect(snap.offset).toBe(gotoOffset);
    expect(snap.textLines![0]!.text).toBe("jumped-line");
    expect(snap.textLines![0]!.line_index).toBe(gotoOffset);
  });

  it("query rejection sets error state instead of silent empty success", async () => {
    const reason = "no viewer session open";
    const runQuery = vi.fn(async (): Promise<QueryResult> => {
      throw new Error(reason);
    });

    const viewer = createViewerController({
      query: runQuery,
      dispatch: async () => null,
    });
    await viewer.loadWindow(0);

    const snap = viewer.snapshot();
    expect(snap.loading).toBe(false);
    expect(snap.error).toBe(reason);
    expect(snap.textLines).toBeNull();
    expect(snap.path).toBeNull();
    // Must not look like a successful empty window.
    expect(snap.error).not.toBeNull();
  });

  it("exposes VIEW_WINDOW_LEN as a finite page size (not whole-file)", () => {
    expect(VIEW_WINDOW_LEN).toBeGreaterThan(0);
    expect(Number.isFinite(VIEW_WINDOW_LEN)).toBe(true);
    // CLI `query view` default is 50 — keep the shell on the same bound.
    expect(VIEW_WINDOW_LEN).toBe(50);
  });
});

describe("dismissViewer", () => {
  it("executes view.close, clears the open signal, then focuses the pane", async () => {
    const calls: string[] = [];
    await dismissViewer({
      execute: async (id) => {
        calls.push(`execute:${id}`);
      },
      clearOpen: () => {
        calls.push("clearOpen");
      },
      focusPane: () => {
        calls.push("focusPane");
      },
    });
    expect(calls).toEqual(["execute:view.close", "clearOpen", "focusPane"]);
  });

  it("still clears and focuses when view.close refuses (no session)", async () => {
    const calls: string[] = [];
    await dismissViewer({
      execute: async () => {
        calls.push("execute");
        throw new Error("no viewer session");
      },
      clearOpen: () => {
        calls.push("clearOpen");
      },
      focusPane: () => {
        calls.push("focusPane");
      },
    });
    expect(calls).toEqual(["execute", "clearOpen", "focusPane"]);
  });

  it("does not execute a different command id (discriminating)", async () => {
    const ids: string[] = [];
    await dismissViewer({
      execute: async (id) => {
        ids.push(id);
      },
      clearOpen: () => {},
      focusPane: () => {},
    });
    expect(ids).toEqual(["view.close"]);
    expect(ids).not.toContain("view.open");
  });
});

describe("focusPaneRows", () => {
  it("focuses the element with the active pane rows test id", () => {
    const focused: string[] = [];
    const left = {
      getAttribute: (name: string) =>
        name === "data-testid" ? "pane-left-rows" : null,
      focus: () => {
        focused.push("left");
      },
    };
    const right = {
      getAttribute: (name: string) =>
        name === "data-testid" ? "pane-right-rows" : null,
      focus: () => {
        focused.push("right");
      },
    };
    const root = {
      querySelector: (sel: string) => {
        if (sel === '[data-testid="pane-right-rows"]') return right;
        if (sel === '[data-testid="pane-left-rows"]') return left;
        return null;
      },
    };
    focusPaneRows("right", root as unknown as ParentNode);
    expect(focused).toEqual(["right"]);
    // Discriminating loser: left must not have been focused.
    expect(focused).not.toContain("left");
  });

  it("no-ops when the pane rows element is missing", () => {
    const root = { querySelector: () => null };
    expect(() => focusPaneRows("left", root as unknown as ParentNode)).not.toThrow();
  });
});

/**
 * Vitest cannot render Solid JSX in the node env. Structural guards mirror the
 * keymap editor source-shape tests: prove the overlay file exists and follows
 * the shell-overlay / controller contract without duplicating query logic.
 */
describe("ViewerOverlay source shape", () => {
  const overlayPath = fileURLToPath(
    new URL("./ViewerOverlay.tsx", import.meta.url),
  );

  function code(): string {
    return readFileSync(overlayPath, "utf8")
      .split("\n")
      .filter((line) => {
        const t = line.trim();
        return !t.startsWith("*") && !t.startsWith("//") && !t.startsWith("/*");
      })
      .join("\n");
  }

  it("is a native dialog with shell-overlay class and closeShellDialog close path", () => {
    const source = code();
    expect(source).toContain("<dialog");
    expect(source).toContain('class="shell-overlay"');
    expect(source).toContain("closeShellDialog");
    // Re-F3 while open (chords suppressed) closes via the same path as Esc.
    expect(source).toContain('"F3"');
    expect(source).toContain("onClose");
  });

  it("uses createViewerController from viewer.ts and does not issue View queries inline", () => {
    const source = code();
    expect(source).toContain("createViewerController");
    expect(source).toContain('from "./viewer"');
    // Discriminating: overlay must drive mode/goto via the controller, not
    // raw Execute / Query shapes (those live in viewer.ts). view.close is
    // dispatched by dismissViewer in the parent onClose path, not here.
    expect(source).toContain("setMode");
    expect(source).toContain("goto");
    expect(source).toContain("loadNextPage");
    expect(source).not.toContain("View: {");
    expect(source).not.toContain('"view.set_mode"');
    expect(source).not.toContain('"view.goto"');
    expect(source).not.toContain('"view.close"');
  });

  it("renders session meta, mode/goto controls, and honest image too-large copy", () => {
    const source = code();
    expect(source).toMatch(/path|fileSize|encoding|mode/);
    expect(source).toContain("too-large");
    expect(source).toContain("<img");
  });
});
