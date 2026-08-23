import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it, vi } from "vitest";

import { CoreError } from "../api";
import type { Query, QueryResult, ViewResult } from "../generated/api";
import {
  QUICKVIEW_WINDOW_LEN,
  applyQuickViewShellCommand,
  createQuickViewController,
  inactiveSide,
  paneShowsQuickView,
} from "./quickview";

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

function assertEveryQuickViewQueryBounded(calls: Query[]): void {
  for (const q of calls) {
    expect(typeof q).toBe("object");
    expect(q).toHaveProperty("QuickView");
    if (typeof q === "object" && "QuickView" in q) {
      expect(q.QuickView.offset).toBe(0);
      expect(q.QuickView.len).toBe(QUICKVIEW_WINDOW_LEN);
      expect(q.QuickView.len).toBeLessThanOrEqual(QUICKVIEW_WINDOW_LEN);
      // Guard against whole-file fetch: len must stay the documented page size.
      expect(q.QuickView.len).not.toBeGreaterThan(QUICKVIEW_WINDOW_LEN);
    }
  }
}

describe("createQuickViewController", () => {
  it("load requests a bounded QuickView first window and stores meta from the fixture", async () => {
    const fixture = textFixture();
    const expectedLines =
      "Text" in fixture.payload ? fixture.payload.Text.lines : [];
    const queries: Query[] = [];
    const runQuery = vi.fn(async (q: Query): Promise<QueryResult> => {
      queries.push(q);
      return { View: fixture };
    });

    const qv = createQuickViewController({ query: runQuery });
    await qv.load();

    expect(runQuery).toHaveBeenCalledTimes(1);
    expect(queries[0]).toEqual({
      QuickView: { offset: 0, len: QUICKVIEW_WINDOW_LEN },
    });
    assertEveryQuickViewQueryBounded(queries);
    // Discriminating: must not issue Query::View (F3 path).
    expect(JSON.stringify(queries)).not.toContain('"View"');

    const snap = qv.snapshot();
    expect(snap.loading).toBe(false);
    expect(snap.error).toBeNull();
    expect(snap.errorKind).toBeNull();
    expect(snap.disabled).toBe(false);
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
  });

  it("QuickViewDisabled surfaces typed error honestly (not silent empty success)", async () => {
    const reason = "quick-view mode is disabled";
    const action = "enable quick-view with view.quick_toggle first";
    const runQuery = vi.fn(async (): Promise<QueryResult> => {
      throw new CoreError({
        kind: "QuickViewDisabled",
        reason,
        target: null,
        action,
      });
    });

    const qv = createQuickViewController({ query: runQuery });
    await qv.load();

    const snap = qv.snapshot();
    expect(snap.loading).toBe(false);
    expect(snap.disabled).toBe(true);
    expect(snap.errorKind).toBe("QuickViewDisabled");
    // CoreError message joins reason + action — surface that honestly.
    expect(snap.error).toContain(reason);
    expect(snap.error).toContain(action);
    expect(snap.path).toBeNull();
    expect(snap.textLines).toBeNull();
    // Must not look like a successful empty window.
    expect(snap.error).not.toBeNull();
    expect(snap.errorKind).not.toBeNull();
  });

  it("cursor-change reload re-queries and replaces content from the new fixture", async () => {
    const fileA = textFixture({
      path: "/a.txt",
      payload: {
        Text: {
          exhausted: true,
          indexed_lines: 3,
          lines: [{ byte_offset: 0, line_index: 0, text: "content-of-a" }],
          spans: [],
        },
      },
    });
    const fileB = textFixture({
      path: "/b.txt",
      payload: {
        Text: {
          exhausted: true,
          indexed_lines: 3,
          lines: [{ byte_offset: 0, line_index: 0, text: "content-of-b" }],
          spans: [],
        },
      },
    });
    // Discriminating losers: A and B must differ on path and line text.
    expect(fileA.path).not.toBe(fileB.path);
    const aText =
      "Text" in fileA.payload ? fileA.payload.Text.lines[0]!.text : "";
    const bText =
      "Text" in fileB.payload ? fileB.payload.Text.lines[0]!.text : "";
    expect(aText).not.toBe(bText);

    let call = 0;
    const queries: Query[] = [];
    const runQuery = vi.fn(async (q: Query): Promise<QueryResult> => {
      queries.push(q);
      call += 1;
      return { View: call === 1 ? fileA : fileB };
    });

    const qv = createQuickViewController({ query: runQuery });
    await qv.load();
    expect(qv.snapshot().path).toBe(fileA.path);
    expect(qv.snapshot().textLines![0]!.text).toBe(aText);

    // Cursor moved → caller reloads (same load API; new fixture answer).
    await qv.load();

    expect(runQuery).toHaveBeenCalledTimes(2);
    assertEveryQuickViewQueryBounded(queries);
    expect(queries[1]).toEqual({
      QuickView: { offset: 0, len: QUICKVIEW_WINDOW_LEN },
    });

    const snap = qv.snapshot();
    expect(snap.path).toBe(fileB.path);
    expect(snap.path).not.toBe(fileA.path);
    expect(snap.textLines![0]!.text).toBe(bText);
    expect(snap.textLines![0]!.text).not.toBe(aText);
    expect(snap.error).toBeNull();
    expect(snap.disabled).toBe(false);
  });

  it("exposes QUICKVIEW_WINDOW_LEN as a finite first-window size (not whole-file)", () => {
    expect(QUICKVIEW_WINDOW_LEN).toBeGreaterThan(0);
    expect(Number.isFinite(QUICKVIEW_WINDOW_LEN)).toBe(true);
    // CLI `query quick-view` uses length 50 — keep the shell on the same bound.
    expect(QUICKVIEW_WINDOW_LEN).toBe(50);
  });
});

/**
 * Vitest cannot render Solid JSX in the node env. Structural guards mirror the
 * viewer overlay source-shape tests: prove QuickView is inactive-pane content
 * (not a dialog) and drives Query::QuickView only via the controller.
 */
describe("QuickView source shape", () => {
  const componentPath = fileURLToPath(
    new URL("./QuickViewPane.tsx", import.meta.url),
  );

  function code(): string {
    return readFileSync(componentPath, "utf8")
      .split("\n")
      .filter((line) => {
        const t = line.trim();
        return !t.startsWith("*") && !t.startsWith("//") && !t.startsWith("/*");
      })
      .join("\n");
  }

  it("is inactive-pane content, not a modal dialog", () => {
    const source = code();
    expect(source).toContain('data-testid="quick-view"');
    expect(source).toContain("class=");
    // Must not open a shell dialog — chords stay live (task 3.2 wires toggle).
    expect(source).not.toContain("<dialog");
    expect(source).not.toContain("showModal");
    expect(source).not.toContain("closeShellDialog");
    expect(source).not.toContain('class="shell-overlay"');
  });

  it("uses createQuickViewController from quickview.ts and does not issue QuickView queries inline", () => {
    const source = code();
    expect(source).toContain("createQuickViewController");
    expect(source).toContain('from "./quickview"');
    expect(source).toContain("load");
    expect(source).not.toContain("QuickView: {");
    expect(source).not.toContain("View: {");
    expect(source).not.toContain("suppress");
  });

  it("renders session meta and text/hex/image surfaces from the snapshot", () => {
    const source = code();
    expect(source).toMatch(/path|fileSize|encoding|mode/);
    expect(source).toContain("textLines");
    expect(source).toContain("hexRows");
    expect(source).toContain("imageInfo");
    expect(source).toContain("too-large");
  });
});

/**
 * Task 3.2 — pure shell helpers for toggle / inactive pane / revision bump.
 * Discriminating fixtures: left≠right, enabled≠disabled, toggle≠cursor.
 */
describe("quick-view shell toggle helpers", () => {
  it("inactiveSide is the opposite of active_side", () => {
    expect(inactiveSide("left")).toBe("right");
    expect(inactiveSide("right")).toBe("left");
    // Discriminating: must not return the active side itself.
    expect(inactiveSide("left")).not.toBe("left");
    expect(inactiveSide("right")).not.toBe("right");
  });

  it("paneShowsQuickView only on the inactive pane while enabled", () => {
    expect(paneShowsQuickView(true, "right", "left")).toBe(true);
    expect(paneShowsQuickView(true, "left", "right")).toBe(true);
    // Losers: active pane, or disabled.
    expect(paneShowsQuickView(true, "left", "left")).toBe(false);
    expect(paneShowsQuickView(true, "right", "right")).toBe(false);
    expect(paneShowsQuickView(false, "right", "left")).toBe(false);
    expect(paneShowsQuickView(false, "left", "right")).toBe(false);
  });

  it("view.quick_toggle flips enabled and resets revision to 0", () => {
    const off = { enabled: false, revision: 0 };
    const on = applyQuickViewShellCommand(off, "view.quick_toggle");
    expect(on).toEqual({ enabled: true, revision: 0 });
    expect(on.enabled).not.toBe(off.enabled);

    // Prior bumps must not leak across a toggle-off / toggle-on cycle.
    const bumped = { enabled: true, revision: 7 };
    const offAgain = applyQuickViewShellCommand(bumped, "view.quick_toggle");
    expect(offAgain).toEqual({ enabled: false, revision: 0 });
    expect(offAgain.revision).not.toBe(bumped.revision);

    const onAgain = applyQuickViewShellCommand(offAgain, "view.quick_toggle");
    expect(onAgain).toEqual({ enabled: true, revision: 0 });
  });

  it("while enabled, cursor/selection/path commands bump revision; disabled is a no-op", () => {
    const enabled = { enabled: true, revision: 0 };
    const afterCursor = applyQuickViewShellCommand(enabled, "cursor.down");
    expect(afterCursor).toEqual({ enabled: true, revision: 1 });
    // Discriminating loser: selection must also bump (not only cursor.*).
    const afterSelect = applyQuickViewShellCommand(afterCursor, "select.toggle");
    expect(afterSelect.revision).toBe(2);
    expect(afterSelect.revision).not.toBe(afterCursor.revision);
    // Path-changing (nav) also bumps — same rule, different id.
    const afterNav = applyQuickViewShellCommand(afterSelect, "nav.parent");
    expect(afterNav.revision).toBe(3);
    expect(afterNav.revision).not.toBe(afterSelect.revision);

    // Disabled: cursor must not invent a revision.
    const disabled = { enabled: false, revision: 0 };
    expect(applyQuickViewShellCommand(disabled, "cursor.down")).toEqual(disabled);
    expect(applyQuickViewShellCommand(disabled, "nav.parent")).toEqual(disabled);
    // Ordinary command must not flip enabled.
    expect(applyQuickViewShellCommand(disabled, "cursor.down").enabled).toBe(false);
    expect(applyQuickViewShellCommand(enabled, "cursor.down").enabled).toBe(true);
  });

  it("toggle itself does not bump revision (mount loads at revision 0)", () => {
    const off = { enabled: false, revision: 0 };
    const on = applyQuickViewShellCommand(off, "view.quick_toggle");
    expect(on.revision).toBe(0);
    // Contrast: a subsequent cursor move does bump.
    const moved = applyQuickViewShellCommand(on, "cursor.up");
    expect(moved.revision).toBe(1);
    expect(moved.revision).not.toBe(on.revision);
  });
});

/**
 * Task 3.2 wiring shape — main swaps inactive pane; suppress stays untouched.
 */
describe("quick-view toggle wiring source shape", () => {
  const mainPath = fileURLToPath(new URL("../main.tsx", import.meta.url));
  const suppressPath = fileURLToPath(new URL("./suppress.ts", import.meta.url));

  function stripComments(source: string): string {
    return source
      .split("\n")
      .filter((line) => {
        const t = line.trim();
        return !t.startsWith("*") && !t.startsWith("//") && !t.startsWith("/*");
      })
      .join("\n");
  }

  it("main.tsx wires view.quick_toggle via shell helpers and renders QuickView", () => {
    const source = stripComments(readFileSync(mainPath, "utf8"));
    expect(source).toContain("applyQuickViewShellCommand");
    expect(source).toContain("paneShowsQuickView");
    expect(source).toContain("QuickView");
    expect(source).toContain('from "./overlays/QuickViewPane"');
    expect(source).toContain('from "./overlays/quickview"');
    expect(source).toContain("showQuickView");
    expect(source).toContain("quickViewRevision");
    // Must not treat toggle as a modal overlay target.
    expect(source).not.toMatch(/shellOverlayForCommand\([^)]*quick/);
  });

  it("does not register quick-view in chord suppress", () => {
    const suppress = stripComments(readFileSync(suppressPath, "utf8"));
    const main = stripComments(readFileSync(mainPath, "utf8"));
    expect(suppress).not.toMatch(/quickView|quick_view|quickview/i);
    expect(main).not.toMatch(/quickViewEnabled:\s*quickView/);
    // OverlayChordState feed must not gain a quick-view flag.
    expect(main).not.toContain("quickViewOpen:");
  });
});
