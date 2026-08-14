import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type {
  ApiError,
  Command,
  EnumerationPhase,
  FindResult,
  Query,
  QueryResult,
  Row,
} from "../generated/api";
import { readFileSync } from "node:fs";

import {
  FIND_POLL_MS,
  FIND_WINDOW_LEN,
  createFindController,
  defaultFindForm,
  dismissFind,
  findFooterLabel,
} from "./find";

function hitRow(name: string): Row {
  return {
    name,
    is_dir: false,
    is_hidden: false,
    is_symlink: false,
    selected: false,
    size: 1,
  };
}

function findFixture(
  overrides: {
    rows?: Row[];
    total?: number;
    complete?: boolean;
    phase?: EnumerationPhase;
    listing_error?: ApiError | null;
    find_cursor?: number;
    generation?: number;
  } = {},
): FindResult {
  const rows = overrides.rows ?? [];
  return {
    find_cursor: overrides.find_cursor ?? 0,
    scanned: 0,
    window: {
      rows,
      total: overrides.total ?? rows.length,
      complete: overrides.complete ?? false,
      enumeration_phase: overrides.phase ?? "Streaming",
      generation: overrides.generation ?? 1,
      listing_error: overrides.listing_error ?? null,
      cursor_index: null,
    },
  };
}

function assertEveryFindQueryBounded(calls: Query[]): void {
  for (const q of calls) {
    expect(q).toHaveProperty("Find");
    if (typeof q === "object" && "Find" in q) {
      expect(q.Find.len).toBe(FIND_WINDOW_LEN);
      expect(q.Find.len).toBeLessThanOrEqual(FIND_WINDOW_LEN);
      expect(q.Find.len).not.toBeGreaterThan(FIND_WINDOW_LEN);
    }
  }
}

describe("defaultFindForm / prefill", () => {
  it("prefills root and leaves name/content empty", () => {
    const form = defaultFindForm("/search");
    expect(form.root).toBe("/search");
    expect(form.name).toBe("");
    expect(form.content).toBe("");
  });
});

describe("createFindController", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("start dispatches find.start then queries a bounded Find window", async () => {
    const rows = [hitRow("/search/alpha.txt"), hitRow("/search/bravo.txt")];
    const fixture = findFixture({
      rows,
      total: rows.length,
      complete: true,
      phase: "Complete",
      find_cursor: 0,
    });
    const queries: Query[] = [];
    const commands: Command[] = [];
    const runQuery = vi.fn(async (q: Query): Promise<QueryResult> => {
      queries.push(q);
      return { Find: fixture };
    });
    const dispatch = vi.fn(async (c: Command): Promise<QueryResult | null> => {
      commands.push(c);
      return null;
    });

    const find = createFindController({ query: runQuery, dispatch });
    find.setForm({ name: "*.txt", content: "needle", root: "/search" });
    find.setOpen(true);
    await find.start();

    expect(commands).toEqual([
      {
        Execute: {
          id: "find.start",
          args: { name: "*.txt", content: "needle", root: "/search" },
        },
      },
    ]);
    expect(runQuery).toHaveBeenCalledTimes(1);
    expect(queries[0]).toEqual({
      Find: { offset: 0, len: FIND_WINDOW_LEN },
    });
    assertEveryFindQueryBounded(queries);

    const snap = find.snapshot();
    expect(snap.loading).toBe(false);
    expect(snap.error).toBeNull();
    expect(snap.failed).toBe(false);
    expect(snap.rows).toEqual(rows);
    expect(snap.rows[0]!.name).not.toBe(snap.rows[1]!.name);
    expect(snap.total).toBe(rows.length);
    expect(snap.phase).toBe("Complete");
    expect(snap.complete).toBe(true);
    expect(snap.findCursor).toBe(0);
    expect(snap.offset).toBe(0);
    expect(snap.polling).toBe(false);
  });

  it("polls Query::Find every FIND_POLL_MS while open until complete", async () => {
    const pageStreaming = findFixture({
      rows: [hitRow("/search/a.txt")],
      total: 1,
      complete: false,
      phase: "Streaming",
    });
    const pageDone = findFixture({
      rows: [hitRow("/search/a.txt"), hitRow("/search/b.txt")],
      total: 2,
      complete: true,
      phase: "Complete",
      find_cursor: 1,
    });
    // Discriminating: totals and row counts differ across polls.
    expect(pageStreaming.window.total).not.toBe(pageDone.window.total);
    expect(pageStreaming.window.rows).toHaveLength(1);
    expect(pageDone.window.rows).toHaveLength(2);

    let calls = 0;
    const queries: Query[] = [];
    const runQuery = vi.fn(async (q: Query): Promise<QueryResult> => {
      queries.push(q);
      calls += 1;
      if (calls === 1) return { Find: pageStreaming };
      return { Find: pageDone };
    });

    const find = createFindController({
      query: runQuery,
      dispatch: async () => null,
    });
    find.setForm({ name: "*.txt", root: "/search" });
    find.setOpen(true);
    await find.start();

    expect(find.snapshot().complete).toBe(false);
    expect(find.snapshot().phase).toBe("Streaming");
    expect(find.snapshot().total).toBe(pageStreaming.window.total);
    expect(find.snapshot().polling).toBe(true);
    expect(runQuery).toHaveBeenCalledTimes(1);

    await vi.advanceTimersByTimeAsync(FIND_POLL_MS - 1);
    expect(runQuery).toHaveBeenCalledTimes(1);

    await vi.advanceTimersByTimeAsync(1);
    expect(runQuery).toHaveBeenCalledTimes(2);
    assertEveryFindQueryBounded(queries);

    const snap = find.snapshot();
    expect(snap.complete).toBe(true);
    expect(snap.phase).toBe("Complete");
    expect(snap.total).toBe(pageDone.window.total);
    expect(snap.rows).toHaveLength(pageDone.window.rows.length);
    expect(snap.rows[1]!.name).toBe("/search/b.txt");
    expect(snap.findCursor).toBe(1);
    expect(snap.polling).toBe(false);

    // No further polls after complete.
    await vi.advanceTimersByTimeAsync(FIND_POLL_MS * 3);
    expect(runQuery).toHaveBeenCalledTimes(2);
  });

  it("page requests the window at the new offset with the same len bound", async () => {
    const page0 = findFixture({
      rows: [hitRow("/search/zero.txt")],
      total: FIND_WINDOW_LEN + 1,
      complete: true,
      phase: "Complete",
    });
    const page1Rows = [hitRow("/search/page-one.txt")];
    const page1 = findFixture({
      rows: page1Rows,
      total: FIND_WINDOW_LEN + 1,
      complete: true,
      phase: "Complete",
      find_cursor: FIND_WINDOW_LEN,
    });
    expect(page0.window.rows[0]!.name).not.toBe(page1.window.rows[0]!.name);

    const queries: Query[] = [];
    const runQuery = vi.fn(async (q: Query): Promise<QueryResult> => {
      queries.push(q);
      if (typeof q === "object" && "Find" in q && q.Find.offset === 0) {
        return { Find: page0 };
      }
      return { Find: page1 };
    });

    const find = createFindController({
      query: runQuery,
      dispatch: async () => null,
    });
    find.setOpen(true);
    find.setForm({ name: "*", root: "/search" });
    await find.start();
    await find.page(FIND_WINDOW_LEN);

    expect(queries).toHaveLength(2);
    expect(queries[1]).toEqual({
      Find: { offset: FIND_WINDOW_LEN, len: FIND_WINDOW_LEN },
    });
    assertEveryFindQueryBounded(queries);

    const snap = find.snapshot();
    expect(snap.offset).toBe(FIND_WINDOW_LEN);
    expect(snap.rows).toEqual(page1Rows);
    expect(snap.findCursor).toBe(FIND_WINDOW_LEN);
  });

  it("failed-root phase Failed sets failed+error from listing_error, not silent zero hits", async () => {
    const reason = "path not found: /no-such-root";
    const listingError: ApiError = {
      kind: "Vfs",
      reason,
      target: "/no-such-root",
    };
    const fixture = findFixture({
      rows: [],
      total: 0,
      complete: true,
      phase: "Failed",
      listing_error: listingError,
    });
    // A buggy "0 hits success" would still have total===0 and empty rows —
    // the guard is failed + reason string, not emptiness alone.
    expect(fixture.window.total).toBe(0);
    expect(fixture.window.rows).toHaveLength(0);

    const find = createFindController({
      query: async () => ({ Find: fixture }),
      dispatch: async () => null,
    });
    find.setOpen(true);
    find.setForm({ name: "*.txt", root: "/no-such-root" });
    await find.start();

    const snap = find.snapshot();
    expect(snap.phase).toBe("Failed");
    expect(snap.complete).toBe(true);
    expect(snap.failed).toBe(true);
    expect(snap.error).toBe(reason);
    expect(snap.total).toBe(0);
    expect(snap.rows).toHaveLength(0);
    expect(snap.polling).toBe(false);
  });

  it("stopPolling / setOpen(false) stops further Find queries", async () => {
    const streaming = findFixture({
      rows: [hitRow("/search/a.txt")],
      total: 1,
      complete: false,
      phase: "Streaming",
    });
    const runQuery = vi.fn(async (): Promise<QueryResult> => ({
      Find: streaming,
    }));

    const find = createFindController({
      query: runQuery,
      dispatch: async () => null,
    });
    find.setOpen(true);
    find.setForm({ name: "*", root: "/search" });
    await find.start();
    expect(runQuery).toHaveBeenCalledTimes(1);
    expect(find.snapshot().polling).toBe(true);

    find.stopPolling();
    expect(find.snapshot().polling).toBe(false);

    await vi.advanceTimersByTimeAsync(FIND_POLL_MS * 3);
    expect(runQuery).toHaveBeenCalledTimes(1);

    // Resume: open + incomplete → polling again after an explicit resume fetch.
    find.setOpen(true);
    await find.resume();
    expect(runQuery).toHaveBeenCalledTimes(2);
    expect(find.snapshot().polling).toBe(true);

    find.setOpen(false);
    expect(find.snapshot().polling).toBe(false);
    await vi.advanceTimersByTimeAsync(FIND_POLL_MS * 3);
    expect(runQuery).toHaveBeenCalledTimes(2);
  });

  it("cancel dispatches find.cancel and stops polling", async () => {
    const streaming = findFixture({
      rows: [],
      total: 0,
      complete: false,
      phase: "Streaming",
    });
    const commands: Command[] = [];
    const runQuery = vi.fn(async (): Promise<QueryResult> => ({
      Find: streaming,
    }));
    const dispatch = vi.fn(async (c: Command): Promise<QueryResult | null> => {
      commands.push(c);
      return null;
    });

    const find = createFindController({ query: runQuery, dispatch });
    find.setOpen(true);
    find.setForm({ name: "x", root: "/search" });
    await find.start();
    expect(find.snapshot().polling).toBe(true);

    await find.cancel();

    expect(commands.at(-1)).toEqual({
      Execute: { id: "find.cancel", args: {} },
    });
    expect(find.snapshot().polling).toBe(false);
    await vi.advanceTimersByTimeAsync(FIND_POLL_MS * 2);
    // start + no more polls after cancel
    expect(runQuery).toHaveBeenCalledTimes(1);
  });

  it("query rejection sets error state, not silent empty success", async () => {
    const find = createFindController({
      query: async () => {
        throw new Error("bridge down");
      },
      dispatch: async () => null,
    });
    find.setOpen(true);
    find.setForm({ name: "x", root: "/search" });
    await find.start();

    const snap = find.snapshot();
    expect(snap.loading).toBe(false);
    expect(snap.error).toBe("bridge down");
    expect(snap.failed).toBe(false);
    expect(snap.rows).toHaveLength(0);
    expect(snap.polling).toBe(false);
  });

  it("omits empty content from find.start args", async () => {
    const commands: Command[] = [];
    const find = createFindController({
      query: async () => ({
        Find: findFixture({ complete: true, phase: "Complete" }),
      }),
      dispatch: async (c) => {
        commands.push(c);
        return null;
      },
    });
    find.setOpen(true);
    find.setForm({ name: "x", content: "", root: "/search" });
    await find.start();

    expect(commands[0]).toEqual({
      Execute: {
        id: "find.start",
        args: { name: "x", root: "/search" },
      },
    });
  });
});

describe("findFooterLabel", () => {
  it("names Failed with the listing error — never \"0 hits\"", () => {
    const label = findFooterLabel({
      failed: true,
      error: "root missing",
      complete: true,
      phase: "Failed",
      total: 0,
      loading: false,
      polling: false,
    });
    expect(label).toContain("Failed");
    expect(label).toContain("root missing");
    expect(label).not.toMatch(/^0 hits$/);
    expect(label).not.toContain("Complete · 0 hits");
  });

  it("shows Complete with the fixture hit count", () => {
    const total = 3;
    expect(
      findFooterLabel({
        failed: false,
        error: null,
        complete: true,
        phase: "Complete",
        total,
        loading: false,
        polling: false,
      }),
    ).toBe(`Complete · ${total} hits`);
  });
});

describe("jump / feedToListbox / dismissFind", () => {
  it("jump dispatches find.jump with the absolute index", async () => {
    const commands: Command[] = [];
    const find = createFindController({
      query: async () => ({
        Find: findFixture({
          rows: [hitRow("/a/x.txt"), hitRow("/a/y.txt")],
          total: 2,
          complete: true,
          phase: "Complete",
        }),
      }),
      dispatch: async (c) => {
        commands.push(c);
        return null;
      },
    });
    find.setOpen(true);
    find.setForm({ name: "*.txt", root: "/a" });
    await find.start();
    commands.length = 0;

    await find.jump(1);
    expect(commands).toEqual([
      { Execute: { id: "find.jump", args: { index: 1 } } },
    ]);
    // Discriminating: index 0 must not be what jump(1) sent.
    expect(commands[0]).not.toEqual({
      Execute: { id: "find.jump", args: { index: 0 } },
    });
  });

  it("feedToListbox dispatches find.feed_to_listbox", async () => {
    const commands: Command[] = [];
    const find = createFindController({
      query: async () => ({
        Find: findFixture({ complete: true, phase: "Complete" }),
      }),
      dispatch: async (c) => {
        commands.push(c);
        return null;
      },
    });
    await find.feedToListbox();
    expect(commands).toEqual([
      { Execute: { id: "find.feed_to_listbox", args: {} } },
    ]);
  });

  it("dismissFind with cancel=true executes find.cancel then clears and focuses", async () => {
    const executed: string[] = [];
    let cleared = false;
    let focused = false;
    await dismissFind({
      execute: async (id) => {
        executed.push(id);
      },
      clearOpen: () => {
        cleared = true;
      },
      focusPane: () => {
        focused = true;
      },
      cancel: true,
    });
    expect(executed).toEqual(["find.cancel"]);
    expect(cleared).toBe(true);
    expect(focused).toBe(true);
  });

  it("dismissFind with cancel=false skips find.cancel (reopen/resume path)", async () => {
    const executed: string[] = [];
    await dismissFind({
      execute: async (id) => {
        executed.push(id);
      },
      clearOpen: () => {},
      focusPane: () => {},
      cancel: false,
    });
    expect(executed).toEqual([]);
    // Discriminating: must not have cancelled.
    expect(executed).not.toContain("find.cancel");
  });
});

describe("FindOverlay.tsx source shape", () => {
  function code(): string {
    return readFileSync(new URL("./FindOverlay.tsx", import.meta.url), "utf8");
  }

  it("is a native shell-overlay dialog wired to createFindController", () => {
    const source = code();
    expect(source).toContain('class="shell-overlay"');
    expect(source).toContain('data-testid="find-overlay"');
    expect(source).toContain("createFindController");
    expect(source).toContain('from "./find"');
  });

  it("exposes form fields, results list, honest footer, jump and feed actions", () => {
    const source = code();
    expect(source).toContain('data-testid="find-form"');
    expect(source).toContain('data-testid="find-name-input"');
    expect(source).toContain('data-testid="find-root-input"');
    expect(source).toContain('data-testid="find-results"');
    expect(source).toContain('data-testid="find-footer"');
    expect(source).toContain("findFooterLabel");
    expect(source).toContain("jump");
    expect(source).toContain("feedToListbox");
    // Commands live in find.ts — overlay must not inline Execute shapes.
    expect(source).not.toContain('"find.start"');
    expect(source).not.toContain('"find.jump"');
    expect(source).not.toContain('"find.cancel"');
  });
});
