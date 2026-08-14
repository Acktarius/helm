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
  buildFindStartArgs,
  createFindController,
  defaultFindForm,
  dismissFind,
  findFooterLabel,
  parseSizeInput,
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
    scanned?: number;
    generation?: number;
  } = {},
): FindResult {
  const rows = overrides.rows ?? [];
  return {
    find_cursor: overrides.find_cursor ?? 0,
    scanned: overrides.scanned ?? 0,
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

  it("marshals the full criteria set through start (regex, target, sizes, depth)", async () => {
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
    find.setForm({
      name: "^report-\\d+$",
      content: "needle",
      root: "/search",
      matchCase: true,
      regex: true,
      wholeWords: true,
      target: "files",
      sizeMin: "500K",
      sizeMax: "10M",
      modified: "30",
      maxDepth: "2",
    });
    await find.start();

    expect(commands[0]).toEqual({
      Execute: {
        id: "find.start",
        args: {
          name: "^report-\\d+$",
          content: "needle",
          root: "/search",
          match_case: true,
          regex: true,
          whole_words: true,
          target: "files",
          size_min: 512000,
          size_max: 10 * 1024 * 1024,
          modified_within_days: 30,
          max_depth: 2,
        },
      },
    });
  });

  it("refuses to start on malformed size input — no dispatch, inline error", async () => {
    const dispatch = vi.fn(async (): Promise<QueryResult | null> => null);
    const find = createFindController({
      query: async () => ({
        Find: findFixture({ complete: true, phase: "Complete" }),
      }),
      dispatch,
    });
    find.setOpen(true);
    find.setForm({ name: "x", root: "/search", sizeMin: "abc" });
    await find.start();

    expect(dispatch).not.toHaveBeenCalled();
    const snap = find.snapshot();
    expect(snap.error).toBe("Invalid minimum size: abc");
    expect(snap.failed).toBe(false);
    expect(snap.loading).toBe(false);
  });

  it("a rejected find.start dispatch (invalid regex) surfaces via the error path", async () => {
    const find = createFindController({
      query: async () => ({
        Find: findFixture({ complete: true, phase: "Complete" }),
      }),
      dispatch: async () => {
        throw new Error("invalid regex: unclosed group");
      },
    });
    find.setOpen(true);
    find.setForm({ name: "(", regex: true, root: "/search" });
    await find.start();

    const snap = find.snapshot();
    expect(snap.error).toBe("invalid regex: unclosed group");
    expect(snap.failed).toBe(false);
    expect(snap.loading).toBe(false);
    expect(snap.polling).toBe(false);
  });

  it("carries the scanned count from the Find result into the snapshot", async () => {
    const find = createFindController({
      query: async () => ({
        Find: findFixture({
          rows: [hitRow("/search/a.txt")],
          total: 1,
          complete: false,
          phase: "Streaming",
          scanned: 340,
        }),
      }),
      dispatch: async () => null,
    });
    find.setOpen(true);
    find.setForm({ name: "*", root: "/search" });
    await find.start();

    expect(find.snapshot().scanned).toBe(340);
  });

  it("stop dispatches find.stop and keeps the session queryable", async () => {
    const streaming = findFixture({
      rows: [hitRow("/search/a.txt")],
      total: 1,
      complete: false,
      phase: "Streaming",
      scanned: 12,
    });
    const commands: Command[] = [];
    const find = createFindController({
      query: async () => ({ Find: streaming }),
      dispatch: async (c) => {
        commands.push(c);
        return null;
      },
    });
    find.setOpen(true);
    find.setForm({ name: "x", root: "/search" });
    await find.start();
    commands.length = 0;

    await find.stop();

    expect(commands).toEqual([{ Execute: { id: "find.stop", args: {} } }]);
    // Discriminating: stop is not cancel — no find.cancel, polling continues
    // so the final counts still land, and rows stay on screen.
    expect(commands).not.toContainEqual({
      Execute: { id: "find.cancel", args: {} },
    });
    expect(find.snapshot().rows).toHaveLength(1);
    expect(find.snapshot().polling).toBe(true);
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
      scanned: 340,
      loading: false,
      polling: false,
    });
    expect(label).toContain("Failed");
    expect(label).toContain("root missing");
    expect(label).not.toMatch(/^0 hits$/);
    expect(label).not.toContain("Complete · 0 hits");
    // Failure copy names the error, not progress counters.
    expect(label).not.toContain("scanned");
  });

  it("shows Complete with the hit count and the scanned count", () => {
    expect(
      findFooterLabel({
        failed: false,
        error: null,
        complete: true,
        phase: "Complete",
        total: 3,
        scanned: 340,
        loading: false,
        polling: false,
      }),
    ).toBe("Complete · 3 hits · 340 scanned");
  });

  it("shows Searching with hit and scanned counts while streaming", () => {
    expect(
      findFooterLabel({
        failed: false,
        error: null,
        complete: false,
        phase: "Streaming",
        total: 12,
        scanned: 340,
        loading: false,
        polling: true,
      }),
    ).toBe("Searching… 12 hits · 340 scanned");
  });

  it("singularizes a lone hit", () => {
    expect(
      findFooterLabel({
        failed: false,
        error: null,
        complete: true,
        phase: "Complete",
        total: 1,
        scanned: 5,
        loading: false,
        polling: false,
      }),
    ).toBe("Complete · 1 hit · 5 scanned");
  });
});

describe("parseSizeInput", () => {
  it("parses plain bytes and K/M/G suffixes (case-insensitive, optional space)", () => {
    expect(parseSizeInput("1024")).toBe(1024);
    expect(parseSizeInput("500K")).toBe(512000);
    expect(parseSizeInput("500 k")).toBe(512000);
    expect(parseSizeInput("10M")).toBe(10 * 1024 * 1024);
    expect(parseSizeInput("2G")).toBe(2 * 1024 * 1024 * 1024);
    // Discriminating: distinct suffixes must not collapse to one multiplier.
    expect(parseSizeInput("10M")).not.toBe(parseSizeInput("10K"));
    expect(parseSizeInput("2G")).not.toBe(parseSizeInput("2M"));
  });

  it("treats empty input as no bound (null), malformed input as invalid (undefined)", () => {
    expect(parseSizeInput("")).toBeNull();
    expect(parseSizeInput("   ")).toBeNull();
    expect(parseSizeInput("abc")).toBeUndefined();
    expect(parseSizeInput("10X")).toBeUndefined();
    expect(parseSizeInput("-5")).toBeUndefined();
    expect(parseSizeInput("1.5M")).toBeUndefined();
  });
});

describe("buildFindStartArgs", () => {
  it("marshals only non-default fields onto the wire", () => {
    const built = buildFindStartArgs({
      ...defaultFindForm("/search"),
      name: "*.rs",
    });
    expect(built).toEqual({ args: { name: "*.rs", root: "/search" } });
    // Discriminating: defaults must NOT appear.
    const args = (built as { args: Record<string, unknown> }).args;
    expect(args).not.toHaveProperty("match_case");
    expect(args).not.toHaveProperty("regex");
    expect(args).not.toHaveProperty("whole_words");
    expect(args).not.toHaveProperty("target");
    expect(args).not.toHaveProperty("size_min");
    expect(args).not.toHaveProperty("size_max");
    expect(args).not.toHaveProperty("modified_within_days");
    expect(args).not.toHaveProperty("max_depth");
  });

  it("marshals every set criterion, with target dirs and parsed size bounds", () => {
    const built = buildFindStartArgs({
      ...defaultFindForm("/search"),
      name: "*.rs; README*",
      content: "needle",
      matchCase: true,
      regex: true,
      wholeWords: true,
      target: "dirs",
      sizeMin: "500K",
      sizeMax: "10M",
      modified: "7",
      maxDepth: "3",
    });
    expect(built).toEqual({
      args: {
        name: "*.rs; README*",
        content: "needle",
        root: "/search",
        match_case: true,
        regex: true,
        whole_words: true,
        target: "dirs",
        size_min: 512000,
        size_max: 10 * 1024 * 1024,
        modified_within_days: 7,
        max_depth: 3,
      },
    });
  });

  it("sends whole_words only when set", () => {
    const unset = buildFindStartArgs({ ...defaultFindForm(), name: "x" });
    expect(unset).toEqual({ args: { name: "x" } });
    const set = buildFindStartArgs({
      ...defaultFindForm(),
      name: "x",
      wholeWords: true,
    });
    expect(set).toEqual({ args: { name: "x", whole_words: true } });
  });

  it("refuses malformed size and depth input before any dispatch", () => {
    const badSize = buildFindStartArgs({
      ...defaultFindForm(),
      name: "x",
      sizeMax: "lots",
    });
    expect(badSize).toEqual({ error: "Invalid maximum size: lots" });
    const badDepth = buildFindStartArgs({
      ...defaultFindForm(),
      name: "x",
      maxDepth: "-1",
    });
    expect(badDepth).toEqual({ error: "Invalid max depth: -1" });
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

  it("is a wide native shell-overlay dialog wired to createFindController", () => {
    const source = code();
    expect(source).toContain('class="shell-overlay find-overlay"');
    expect(source).toContain('data-testid="find-overlay"');
    expect(source).toContain("createFindController");
    expect(source).toContain('from "./find"');
  });

  it("exposes the full criteria form: fields, flags, segmented target, advanced section", () => {
    const source = code();
    expect(source).toContain('data-testid="find-form"');
    expect(source).toContain('data-testid="find-name-input"');
    expect(source).toContain('data-testid="find-content-input"');
    expect(source).toContain('data-testid="find-root-input"');
    expect(source).toContain('data-testid="find-root-current"');
    expect(source).toContain('data-testid="find-match-case"');
    expect(source).toContain('data-testid="find-regex"');
    expect(source).toContain('data-testid="find-whole-words"');
    expect(source).toContain('data-testid="find-target-files"');
    expect(source).toContain('data-testid="find-target-dirs"');
    expect(source).toContain('data-testid="find-target-all"');
    expect(source).toContain('data-testid="find-advanced-toggle"');
    expect(source).toContain("aria-expanded");
    expect(source).toContain('data-testid="find-size-min"');
    expect(source).toContain('data-testid="find-size-max"');
    expect(source).toContain('data-testid="find-modified"');
    expect(source).toContain('data-testid="find-max-depth"');
  });

  it("exposes the results table, honest footer, and start/stop/jump/feed actions", () => {
    const source = code();
    expect(source).toContain('data-testid="find-results"');
    expect(source).toContain('data-testid="find-footer"');
    expect(source).toContain('data-testid="find-error"');
    expect(source).toContain('data-testid="find-start"');
    expect(source).toContain('data-testid="find-cancel"');
    expect(source).toContain('data-testid="find-close"');
    expect(source).toContain('data-testid="find-feed"');
    expect(source).toContain('data-testid="find-jump"');
    expect(source).toContain("findFooterLabel");
    expect(source).toContain("jump");
    expect(source).toContain("feedToListbox");
    // Start/Stop are the same button — the controller owns both commands.
    expect(source).toContain("controller.stop");
    expect(source).toContain("controller.start");
    // Commands live in find.ts — overlay must not inline Execute shapes.
    expect(source).not.toContain('"find.start"');
    expect(source).not.toContain('"find.stop"');
    expect(source).not.toContain('"find.jump"');
    expect(source).not.toContain('"find.cancel"');
  });
});
