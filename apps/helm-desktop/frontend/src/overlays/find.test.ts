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
  relativeHitParent,
  splitNameMatch,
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
    current_dir?: string | null;
    generation?: number;
  } = {},
): FindResult {
  const rows = overrides.rows ?? [];
  return {
    find_cursor: overrides.find_cursor ?? 0,
    scanned: overrides.scanned ?? 0,
    current_dir: overrides.current_dir ?? null,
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
      Execute: { id: "find.cancel" },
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

  it("carries the walk's current directory into the snapshot; null once settled", async () => {
    const walking = findFixture({
      rows: [hitRow("/search/a.txt")],
      total: 1,
      complete: false,
      phase: "Streaming",
      scanned: 340,
      current_dir: "/search/big/dir",
    });
    const settled = findFixture({
      rows: [hitRow("/search/a.txt")],
      total: 1,
      complete: true,
      phase: "Complete",
      scanned: 341,
      current_dir: null,
    });
    // Discriminating: the two polls differ on exactly the field under test.
    expect(walking.current_dir).not.toBe(settled.current_dir);

    let calls = 0;
    const find = createFindController({
      query: async (): Promise<QueryResult> => {
        calls += 1;
        return { Find: calls === 1 ? walking : settled };
      },
      dispatch: async () => null,
    });
    find.setOpen(true);
    find.setForm({ name: "*", root: "/search" });
    await find.start();

    expect(find.snapshot().currentDir).toBe("/search/big/dir");

    await vi.advanceTimersByTimeAsync(FIND_POLL_MS);
    expect(find.snapshot().currentDir).toBeNull();
    expect(find.snapshot().complete).toBe(true);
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

    expect(commands).toEqual([{ Execute: { id: "find.stop" } }]);
    // Discriminating: stop is not cancel — no find.cancel, polling continues
    // so the final counts still land, and rows stay on screen.
    expect(commands).not.toContainEqual({
      Execute: { id: "find.cancel" },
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
      currentDir: "/no-such-root",
      loading: false,
      polling: false,
    });
    expect(label).toContain("Failed");
    expect(label).toContain("root missing");
    expect(label).not.toMatch(/^0 hits$/);
    expect(label).not.toContain("Complete · 0 hits");
    // Failure copy names the error, not progress counters.
    expect(label).not.toContain("scanned");
    // …and never a stale progress directory.
    expect(label).not.toContain("/no-such-root");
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
        currentDir: null,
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
        currentDir: null,
        loading: false,
        polling: true,
      }),
    ).toBe("Searching… 12 hits · 340 scanned");
  });

  it("names the directory being listed while searching, never once complete", () => {
    expect(
      findFooterLabel({
        failed: false,
        error: null,
        complete: false,
        phase: "Streaming",
        total: 12,
        scanned: 340,
        currentDir: "/tmp/big/dir",
        loading: false,
        polling: true,
      }),
    ).toBe("Searching… 12 hits · 340 scanned · /tmp/big/dir");
    expect(
      findFooterLabel({
        failed: false,
        error: null,
        complete: false,
        phase: "Slow",
        total: 12,
        scanned: 340,
        currentDir: "/tmp/big/dir",
        loading: false,
        polling: true,
      }),
    ).toBe("Slow · 12 hits · 340 scanned · /tmp/big/dir");
    // Settled copy is unchanged even if a stale dir were still attached.
    expect(
      findFooterLabel({
        failed: false,
        error: null,
        complete: true,
        phase: "Complete",
        total: 12,
        scanned: 340,
        currentDir: "/tmp/big/dir",
        loading: false,
        polling: false,
      }),
    ).toBe("Complete · 12 hits · 340 scanned");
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
        currentDir: null,
        loading: false,
        polling: false,
      }),
    ).toBe("Complete · 1 hit · 5 scanned");
  });
});

describe("relativeHitParent", () => {
  it("strips the root prefix, tolerating a trailing separator either way", () => {
    expect(relativeHitParent("/tmp/root/sub/file.txt", "/tmp/root")).toBe("sub");
    expect(relativeHitParent("/tmp/root/sub/file.txt", "/tmp/root/")).toBe("sub");
    expect(relativeHitParent("/tmp/root/a/b/file.txt", "/tmp/root")).toBe("a/b");
  });

  it("renders a hit directly under the root as the root itself", () => {
    expect(relativeHitParent("/tmp/root/file.txt", "/tmp/root")).toBe(".");
    expect(relativeHitParent("/tmp/root/file.txt", "/tmp/root/")).toBe(".");
  });

  it("falls back to the absolute parent for an unrelated root or no root", () => {
    expect(relativeHitParent("/elsewhere/sub/file.txt", "/tmp/root")).toBe(
      "/elsewhere/sub",
    );
    expect(relativeHitParent("/tmp/root/sub/file.txt", "")).toBe("/tmp/root/sub");
    // The root itself as a hit: its parent is unrelated to the root.
    expect(relativeHitParent("/tmp/root", "/tmp/root")).toBe("/tmp");
  });

  it("does not strip a mere string-prefix root that is not a path ancestor", () => {
    expect(relativeHitParent("/tmp/rooted/file.txt", "/tmp/root")).toBe(
      "/tmp/rooted",
    );
  });

  it("handles a filesystem root as the search root", () => {
    expect(relativeHitParent("/etc/hosts", "/")).toBe("etc");
  });
});

describe("splitNameMatch", () => {
  const base = { name: "report", matchCase: false, regex: false };

  it("splits the first case-insensitive match for a plain substring pattern", () => {
    expect(splitNameMatch("annual-Report-2026.pdf", base)).toEqual({
      pre: "annual-",
      match: "Report",
      post: "-2026.pdf",
    });
  });

  it("honours Match case", () => {
    expect(
      splitNameMatch("annual-Report-2026.pdf", { ...base, matchCase: true }),
    ).toBeNull();
    expect(
      splitNameMatch("annual-Report-2026.pdf", {
        ...base,
        name: "Report",
        matchCase: true,
      }),
    ).toEqual({ pre: "annual-", match: "Report", post: "-2026.pdf" });
  });

  it("highlights the first matching part of a multi-pattern", () => {
    expect(
      splitNameMatch("notes.md", { ...base, name: "report; notes" }),
    ).toEqual({ pre: "", match: "notes", post: ".md" });
  });

  it("skips glob and regex patterns — no honest literal run to mark", () => {
    expect(splitNameMatch("report-2026.pdf", { ...base, name: "report*" })).toBeNull();
    expect(splitNameMatch("report-2026.pdf", { ...base, name: "rep?rt" })).toBeNull();
    expect(
      splitNameMatch("report-2026.pdf", { ...base, name: "report; *.pdf" }),
    ).toBeNull();
    expect(
      splitNameMatch("report-2026.pdf", { ...base, regex: true }),
    ).toBeNull();
  });

  it("returns null when the pattern does not occur or is empty", () => {
    expect(splitNameMatch("notes.md", base)).toBeNull();
    expect(splitNameMatch("report.pdf", { ...base, name: "" })).toBeNull();
    expect(splitNameMatch("report.pdf", { ...base, name: " ; " })).toBeNull();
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
    expect(commands).toEqual([{ Execute: { id: "find.feed_to_listbox" } }]);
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

  it("names content search in the header hint and the content field placeholder", () => {
    const source = code();
    expect(source).toContain("Search by name or file content — Alt+F7");
    expect(source).toContain('placeholder="text inside files…"');
  });

  it("presents hits with a marked match, a root-relative parent, and live progress", () => {
    const source = code();
    // Matched-text highlight in the name cell (plain patterns only).
    expect(source).toContain("splitNameMatch");
    expect(source).toContain('class="find-overlay__hit-match"');
    expect(source).toContain("<mark");
    // Parent path relative to the search root.
    expect(source).toContain("relativeHitParent");
    // Live walk directory in the one-line footer, as its own truncatable span.
    expect(source).toContain('class="shell-overlay__hint find-overlay__footer"');
    expect(source).toContain('class="find-overlay__footer-dir"');
    expect(source).toContain("footerDir");
    expect(source).toContain("currentDir");
  });
});

describe("FilePanel find-results badge source shape", () => {
  const panel = readFileSync(
    new URL("../panel/FilePanel.tsx", import.meta.url),
    "utf8",
  );
  const styles = readFileSync(
    new URL("../styles/base.css", import.meta.url),
    "utf8",
  );

  it("renders an unmistakable accent chip when the pane is fed find results", () => {
    expect(panel).toContain('snapshot().listing_kind === "find_results"');
    expect(panel).toContain("snapshot().find_results ?? null");
    expect(panel).toContain("panel__find-badge");
    expect(panel).toContain("data-testid={`pane-${props.side}-find-badge`}");
    expect(panel).toContain("Find results");
    // The chip names the query: pattern, root, and hit count.
    expect(panel).toContain("info().pattern");
    expect(panel).toContain("info().root");
    expect(panel).toContain("info().total");
  });

  it("keeps the existing provider and breadcrumb testids alongside the badge", () => {
    expect(panel).toContain("data-testid={`pane-${props.side}-provider`}");
    expect(panel).toContain("data-testid={`pane-${props.side}-breadcrumbs`}");
  });

  it("styles the chip from tokens with the accent fill, no literals", () => {
    expect(styles).toMatch(/\.panel__find-badge-label\s*\{[^}]*background:\s*var\(--accent\)/s);
    expect(styles).toMatch(/\.panel__find-badge-label\s*\{[^}]*color:\s*var\(--accent-ink\)/s);
    // The truncating footer pieces and the match highlight exist too.
    expect(styles).toContain(".find-overlay__footer-dir");
    expect(styles).toContain(".find-overlay__hit-match");
  });
});

describe("subscription — polls must reach the renderer", () => {
  it("notifies a subscriber for every state change, including poll landings", async () => {
    vi.useFakeTimers();
    try {
      const results: QueryResult[] = [
        { Find: findFixture({ total: 0, scanned: 100, complete: false }) },
        { Find: findFixture({ total: 2, scanned: 500, complete: false }) },
        { Find: findFixture({ total: 3, scanned: 900, complete: true }) },
      ];
      let call = 0;
      const controller = createFindController({
        query: () => Promise.resolve(results[Math.min(call++, results.length - 1)]!),
        dispatch: () => Promise.resolve(null),
      });
      let notified = 0;
      const unsubscribe = controller.subscribe(() => {
        notified += 1;
      });

      controller.setOpen(true);
      await controller.start();
      const afterStart = notified;
      expect(afterStart).toBeGreaterThan(0);
      expect(controller.snapshot().scanned).toBe(100);

      // Two poll ticks land two fresh windows; each must notify, or the
      // overlay freezes at the first window for the whole search.
      await vi.advanceTimersByTimeAsync(FIND_POLL_MS);
      expect(controller.snapshot().scanned).toBe(500);
      expect(notified).toBeGreaterThan(afterStart);

      const beforeComplete = notified;
      await vi.advanceTimersByTimeAsync(FIND_POLL_MS);
      expect(controller.snapshot().scanned).toBe(900);
      expect(controller.snapshot().complete).toBe(true);
      expect(controller.snapshot().polling).toBe(false);
      expect(notified).toBeGreaterThan(beforeComplete);

      unsubscribe();
      const afterUnsubscribe = notified;
      controller.setForm({ name: "x" });
      expect(notified).toBe(afterUnsubscribe);
    } finally {
      vi.useRealTimers();
    }
  });
});

describe("fresh panel resume without a session", () => {
  it("treats core's NoFindSession refusal as a blank slate, not an error", async () => {
    // The wrapped shape the real bridge throws: an Error carrying `.api`.
    const wrapped = Object.assign(
      new Error("no find session is active — start a find with find.start first"),
      {
        api: {
          kind: "NoFindSession",
          reason: "no find session is active",
          target: null,
          action: "start a find with find.start first",
        },
      },
    );
    const controller = createFindController({
      query: () => Promise.reject(wrapped),
      dispatch: () => Promise.resolve(null),
    });
    controller.setForm({ root: "/somewhere" });
    await controller.resume();
    const snap = controller.snapshot();
    expect(snap.error).toBeNull();
    expect(snap.failed).toBe(false);
    expect(snap.loading).toBe(false);
    expect(snap.polling).toBe(false);
    expect(snap.open).toBe(true);
    expect(snap.form.root).toBe("/somewhere");
  });
});

describe("poll landings never flash a not-searching frame", () => {
  it("keeps polling-or-loading true in every notified state while the walk runs", async () => {
    vi.useFakeTimers();
    try {
      const results: QueryResult[] = [
        { Find: findFixture({ total: 0, scanned: 100, complete: false }) },
        { Find: findFixture({ total: 1, scanned: 500, complete: false }) },
        { Find: findFixture({ total: 1, scanned: 800, complete: false }) },
        { Find: findFixture({ total: 2, scanned: 900, complete: true }) },
      ];
      let call = 0;
      const controller = createFindController({
        query: () => Promise.resolve(results[Math.min(call++, results.length - 1)]!),
        dispatch: () => Promise.resolve(null),
      });
      // The overlay's progress bar unmounts the moment a notified state has
      // neither polling nor loading while the walk is incomplete — a single
      // such frame restarts the animation from zero on every poll.
      const flashes: number[] = [];
      controller.subscribe(() => {
        const s = controller.snapshot();
        if (s.open && !s.complete && !s.failed && !s.polling && !s.loading && s.phase != null) {
          flashes.push(s.scanned);
        }
      });

      controller.setOpen(true);
      await controller.start();
      await vi.advanceTimersByTimeAsync(FIND_POLL_MS);
      await vi.advanceTimersByTimeAsync(FIND_POLL_MS);
      await vi.advanceTimersByTimeAsync(FIND_POLL_MS);

      expect(controller.snapshot().complete).toBe(true);
      expect(controller.snapshot().polling).toBe(false);
      expect(flashes).toEqual([]);
    } finally {
      vi.useRealTimers();
    }
  });
});
