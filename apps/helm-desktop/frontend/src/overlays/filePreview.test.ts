import { describe, expect, it, vi } from "vitest";

import type { Query, QueryResult, ViewResult } from "../generated/api";
import {
  createFilePreviewController,
  segmentWindowLines,
  HEX_ROW_BYTES,
  PREVIEW_RELOAD_DEBOUNCE_MS,
} from "./filePreview";

function textView(overrides: {
  path?: string;
  lines: { line_index: number; byte_offset: number; text: string }[];
  spans?: { start: number; end: number; kind: "keyword" | "comment" | "string" }[];
  indexed_lines: number;
  exhausted?: boolean;
  file_size?: number;
}): ViewResult {
  return {
    path: overrides.path ?? "/f.txt",
    mode: "text",
    encoding: "utf8",
    file_size: overrides.file_size ?? 1000,
    payload: {
      Text: {
        lines: overrides.lines,
        spans: overrides.spans ?? [],
        exhausted: overrides.exhausted ?? false,
        indexed_lines: overrides.indexed_lines,
      },
    },
  };
}

describe("segmentWindowLines", () => {
  it("splits lines into plain and styled runs from concatenated-text spans", () => {
    const lines = [
      { line_index: 0, byte_offset: 0, text: "let x = 1; // note" },
      { line_index: 1, byte_offset: 19, text: 'say("hi")' },
    ];
    // "let" keyword [0,3); comment [11,18); string on line 2: concatenated
    // offset of '"hi"' = 19 (line 2 start) + 4 = 23 .. 27.
    const rows = segmentWindowLines(lines, [
      { start: 0, end: 3, kind: "keyword" },
      { start: 11, end: 18, kind: "comment" },
      { start: 23, end: 27, kind: "string" },
    ]);
    expect(rows[0]!.segments).toEqual([
      { text: "let", kind: "keyword" },
      { text: " x = 1; ", kind: "plain" },
      { text: "// note", kind: "comment" },
    ]);
    expect(rows[1]!.segments).toEqual([
      { text: "say(", kind: "plain" },
      { text: '"hi"', kind: "string" },
      { text: ")", kind: "plain" },
    ]);
    // Re-joining segments always reproduces the line exactly.
    for (const [i, row] of rows.entries()) {
      expect(row.segments.map((s) => s.text).join("")).toBe(lines[i]!.text);
    }
  });

  it("renders an empty line as one empty plain segment", () => {
    const rows = segmentWindowLines([{ line_index: 4, byte_offset: 9, text: "" }], []);
    expect(rows[0]!.segments).toEqual([{ text: "", kind: "plain" }]);
  });

  it("clips a span that crosses a line boundary to each line", () => {
    const lines = [
      { line_index: 0, byte_offset: 0, text: "/* open" },
      { line_index: 1, byte_offset: 8, text: "close */" },
    ];
    // One comment span across the whole window (0..16, spanning the \n).
    const rows = segmentWindowLines(lines, [{ start: 0, end: 16, kind: "comment" }]);
    expect(rows[0]!.segments).toEqual([{ text: "/* open", kind: "comment" }]);
    expect(rows[1]!.segments).toEqual([{ text: "close */", kind: "comment" }]);
  });
});

describe("the file-preview controller", () => {
  it("attaches, maps a text window, and reports extent and position", async () => {
    const controller = createFilePreviewController({
      source: "view",
      query: () =>
        Promise.resolve({
          View: textView({
            lines: [{ line_index: 0, byte_offset: 0, text: "hello" }],
            indexed_lines: 40,
            file_size: 2000,
          }),
        }),
    });
    let notified = 0;
    controller.subscribe(() => {
      notified += 1;
    });
    await controller.attach();
    const snap = controller.snapshot();
    expect(snap.textRows?.[0]?.segments[0]?.text).toBe("hello");
    expect(snap.totalRows).toBe(40);
    expect(snap.position).toBe(0);
    expect(snap.loading).toBe(false);
    expect(notified).toBeGreaterThan(0);
  });

  it("computes hex totals from file size and reports byte position", async () => {
    const view: ViewResult = {
      path: "/f.bin",
      mode: "hex",
      encoding: null,
      file_size: 100,
      payload: {
        Hex: {
          rows: [{ offset: 32, hex: "..", ascii: ".." }],
        },
      },
    };
    const controller = createFilePreviewController({
      source: "view",
      query: () => Promise.resolve({ View: view }),
    });
    await controller.attach();
    const snap = controller.snapshot();
    expect(snap.totalRows).toBe(Math.ceil(100 / HEX_ROW_BYTES));
    expect(snap.position).toBeCloseTo(0.32);
  });

  it("treats a missing session as a blank slate, not an error", async () => {
    const controller = createFilePreviewController({
      source: "quick-view",
      query: () =>
        Promise.reject(
          Object.assign(new Error("no viewer session"), {
            api: { kind: "NoViewerSession", reason: "no viewer session", target: null, action: null },
          }),
        ),
    });
    await controller.attach();
    const snap = controller.snapshot();
    expect(snap.missing).toBe(true);
    expect(snap.error).toBeNull();
  });

  it("single-flights scroll fetches with one trailing rerun at the last viewport", async () => {
    const requests: { offset: number; len: number }[] = [];
    const resolvers: Array<(r: QueryResult) => void> = [];
    const controller = createFilePreviewController({
      source: "view",
      query: (q: Query) => {
        const args = typeof q === "object" && "View" in q ? q.View : null;
        requests.push({ offset: args!.offset, len: args!.len });
        return new Promise((resolve) => resolvers.push(resolve));
      },
    });
    const attached = controller.attach();
    // The serialized chain issues the fetch a microtask later.
    await Promise.resolve();
    await Promise.resolve();
    resolvers[0]!({
      View: textView({
        lines: [{ line_index: 0, byte_offset: 0, text: "l0" }],
        indexed_lines: 10_000,
      }),
    });
    await attached;
    expect(requests.length).toBe(1);

    // A burst of scroll events while a fetch is in flight: exactly one
    // fetch runs, and one trailing rerun lands at the LAST viewport.
    const viewport = (top: number) => ({ heightPx: 220, scrollTopPx: top, rowHeightPx: 22 });
    controller.ensureWindow(viewport(50_000));
    await Promise.resolve();
    await Promise.resolve();
    expect(requests.length).toBe(2);
    controller.ensureWindow(viewport(60_000));
    controller.ensureWindow(viewport(80_000));
    controller.ensureWindow(viewport(110_000));
    expect(requests.length).toBe(2);

    resolvers[1]!({
      View: textView({
        lines: [{ line_index: 2233, byte_offset: 22_330, text: "deep" }],
        indexed_lines: 10_000,
        file_size: 100_000,
      }),
    });
    await Promise.resolve();
    await Promise.resolve();
    await Promise.resolve();
    expect(requests.length).toBe(3);
    const last = requests[2]!;
    // The trailing rerun serves the LAST viewport (row ~5000), not the
    // intermediate ones.
    expect(last.offset).toBeGreaterThan(4000);
    resolvers[2]!({
      View: textView({
        lines: [{ line_index: last.offset, byte_offset: last.offset * 10, text: "x" }],
        indexed_lines: 10_000,
        file_size: 100_000,
      }),
    });
  });

  it("a superseded fetch's landing never paints; the newer attach wins", async () => {
    const resolvers: Array<(r: QueryResult) => void> = [];
    const controller = createFilePreviewController({
      source: "quick-view",
      query: () => new Promise((resolve) => resolvers.push(resolve)),
    });
    const first = controller.attach();
    // Let A's fetch actually go out, then supersede it with B.
    await Promise.resolve();
    await Promise.resolve();
    expect(resolvers.length).toBe(1);
    const second = controller.attach();
    // A lands AFTER being superseded — the generation guard drops it, and
    // the serialized chain only then issues B's fetch.
    resolvers[0]!({
      View: textView({
        path: "/a.txt",
        lines: [{ line_index: 0, byte_offset: 0, text: "A" }],
        indexed_lines: 1,
      }),
    });
    await first;
    expect(controller.snapshot().path, "stale A must not paint").not.toBe("/a.txt");
    await Promise.resolve();
    await Promise.resolve();
    expect(resolvers.length).toBe(2);
    resolvers[1]!({
      View: textView({
        path: "/b.txt",
        lines: [{ line_index: 0, byte_offset: 0, text: "B" }],
        indexed_lines: 1,
      }),
    });
    await second;
    expect(controller.snapshot().path).toBe("/b.txt");
    expect(controller.snapshot().textRows?.[0]?.segments[0]?.text).toBe("B");
  });

  it("coalesces debounced reload bursts into one attach", async () => {
    vi.useFakeTimers();
    try {
      let queries = 0;
      const controller = createFilePreviewController({
        source: "quick-view",
        query: () => {
          queries += 1;
          return Promise.resolve({
            View: textView({
              lines: [{ line_index: 0, byte_offset: 0, text: "x" }],
              indexed_lines: 1,
            }),
          });
        },
      });
      for (let i = 0; i < 12; i++) {
        controller.attachDebounced();
        await vi.advanceTimersByTimeAsync(30);
      }
      await vi.advanceTimersByTimeAsync(PREVIEW_RELOAD_DEBOUNCE_MS + 10);
      expect(queries).toBe(1);
    } finally {
      vi.useRealTimers();
    }
  });
});

describe("review remediation coverage", () => {
  it("maps an over-cap image to a too-large-capable snapshot (image honesty)", async () => {
    const controller = createFilePreviewController({
      source: "view",
      query: () =>
        Promise.resolve({
          View: {
            path: "/big.png",
            mode: "image",
            encoding: null,
            file_size: 9_000_000,
            payload: {
              Image: { format: "png", width: 8000, height: 6000, preview: null },
            },
          },
        }),
    });
    await controller.attach();
    const snap = controller.snapshot();
    expect(snap.imageInfo?.preview ?? null).toBeNull();
    expect(snap.imageInfo?.width).toBe(8000);
    expect(snap.totalRows).toBe(0);
  });

  it("surfaces a typed non-missing error honestly (kind + reason)", async () => {
    const controller = createFilePreviewController({
      source: "view",
      query: () =>
        Promise.reject(
          Object.assign(new Error("read denied — check permissions"), {
            api: { kind: "Vfs", reason: "read denied", target: "/f", action: "check permissions" },
          }),
        ),
    });
    await controller.attach();
    const snap = controller.snapshot();
    expect(snap.error).toBe("read denied");
    expect(snap.errorKind).toBe("Vfs");
    expect(snap.missing).toBe(false);
  });

  it("an error is recoverable by scrolling (F8): the next ensureWindow refetches", async () => {
    let calls = 0;
    const controller = createFilePreviewController({
      source: "view",
      query: () => {
        calls += 1;
        if (calls === 1) return Promise.reject(new Error("transient"));
        return Promise.resolve({
          View: textView({
            lines: [{ line_index: 0, byte_offset: 0, text: "recovered" }],
            indexed_lines: 50,
          }),
        });
      },
    });
    await controller.attach();
    expect(controller.snapshot().error).toBe("transient");
    controller.ensureWindow({ heightPx: 200, scrollTopPx: 0, rowHeightPx: 20 });
    await new Promise((r) => setTimeout(r, 0));
    await new Promise((r) => setTimeout(r, 0));
    expect(controller.snapshot().error).toBeNull();
    expect(controller.snapshot().textRows?.[0]?.segments[0]?.text).toBe("recovered");
  });

  it("a persistent failure never loops: one query per real viewport move (re-review F8)", async () => {
    // Mirrors the real component: every commit notification synchronously
    // re-enters ensureWindow with the current viewport, exactly like the
    // repaint effect does. Before the fix, the error commit reset the held
    // window, so this re-entry saw needsRefetch === true and the enqueue
    // loop refetched the same failing window forever (one query per
    // microtask turn, bounded only by unmount).
    let calls = 0;
    const controller = createFilePreviewController({
      source: "view",
      query: () => {
        calls += 1;
        if (calls === 1) {
          return Promise.resolve({
            View: textView({
              lines: [{ line_index: 0, byte_offset: 0, text: "loaded" }],
              indexed_lines: 10_000,
              file_size: 100_000,
            }),
          });
        }
        return Promise.reject(new Error("mount dropped"));
      },
    });
    let viewport = { heightPx: 220, scrollTopPx: 0, rowHeightPx: 22 };
    await controller.attach();
    expect(controller.snapshot().textRows).not.toBeNull();
    // Subscribe once content is up — the scroller (and thus the repaint
    // effect's ensureWindow) only exists after the first window renders.
    controller.subscribe(() => controller.ensureWindow(viewport));

    // Scroll into failing territory and give the loop plenty of turns.
    viewport = { heightPx: 220, scrollTopPx: 50_000, rowHeightPx: 22 };
    controller.ensureWindow(viewport);
    for (let round = 0; round < 40; round++) {
      await new Promise((r) => setTimeout(r, 0));
    }
    expect(calls, "a persistent failure must cost one query, not a loop").toBe(2);
    // The error overlays the still-held window instead of blanking it.
    const snap = controller.snapshot();
    expect(snap.error).toBe("mount dropped");
    expect(snap.textRows?.[0]?.segments[0]?.text).toBe("loaded");
    expect(snap.held).not.toBeNull();

    // A REAL further scroll (a different window) retries exactly once more…
    viewport = { heightPx: 220, scrollTopPx: 80_000, rowHeightPx: 22 };
    controller.ensureWindow(viewport);
    for (let round = 0; round < 10; round++) {
      await new Promise((r) => setTimeout(r, 0));
    }
    expect(calls).toBe(3);

    // …and a fresh attach (cursor move) clears the guard and queries again
    // (its own reload plus the viewport re-entry — a couple of queries, each
    // failing once), then goes quiescent instead of looping.
    await controller.attach();
    for (let round = 0; round < 10; round++) {
      await new Promise((r) => setTimeout(r, 0));
    }
    const settled = calls;
    expect(settled).toBeGreaterThanOrEqual(4);
    expect(settled).toBeLessThanOrEqual(6);
    for (let round = 0; round < 40; round++) {
      await new Promise((r) => setTimeout(r, 0));
    }
    expect(calls, "must be quiescent once the attach settles").toBe(settled);
  });

  it("never runs two fetches concurrently, even across attach and scroll (F5)", async () => {
    let inFlight = 0;
    let maxInFlight = 0;
    const resolvers: Array<(r: QueryResult) => void> = [];
    const controller = createFilePreviewController({
      source: "view",
      query: () => {
        inFlight += 1;
        maxInFlight = Math.max(maxInFlight, inFlight);
        return new Promise((resolve) =>
          resolvers.push((r) => {
            inFlight -= 1;
            resolve(r);
          }),
        );
      },
    });
    const landing = (line: number) => ({
      View: textView({
        lines: [{ line_index: line, byte_offset: line * 10, text: `l${line}` }],
        indexed_lines: 10_000,
        file_size: 100_000,
      }),
    });

    const first = controller.attach();
    await Promise.resolve();
    await Promise.resolve();
    resolvers[0]!(landing(0));
    await first;

    // Deep scroll starts a fetch; while it is in flight, a new attach
    // supersedes it, and a further scroll arrives. The old race let the
    // attach fetch overlap the pump fetch.
    controller.ensureWindow({ heightPx: 220, scrollTopPx: 50_000, rowHeightPx: 22 });
    const second = controller.attach();
    controller.ensureWindow({ heightPx: 220, scrollTopPx: 80_000, rowHeightPx: 22 });
    // Drain whatever lands, in order: after each macrotask flush, resolve
    // the newest issued fetch until the chain runs dry.
    let resolved = 1;
    for (let round = 0; round < 20; round++) {
      await new Promise((r) => setTimeout(r, 0));
      if (resolved < resolvers.length) {
        resolvers[resolved]!(landing(resolved));
        resolved += 1;
      }
    }
    await second;
    expect(maxInFlight, "the chain must keep fetches strictly serial").toBe(1);
  });
});
