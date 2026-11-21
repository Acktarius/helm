/** @vitest-environment jsdom */
/**
 * UX-28 — Ctrl+Q on a folder shows core's bounded folder summary (counts and
 * total size, with a counting state) instead of "Nothing to preview.", and a
 * later file preview drops it.
 */
import { afterEach, describe, expect, it } from "vitest";
import { render } from "solid-js/web";

import type { Query, QueryResult, QuickViewFolderSummary } from "../generated/api";
import { createFilePreviewController, type FilePreviewController } from "./filePreview";
import { FilePreview, folderCountsLabel, folderStateLabel } from "./FilePreview.tsx";

const disposers: (() => void)[] = [];

afterEach(() => {
  for (const dispose of disposers.splice(0)) dispose();
});

function mount(controller: FilePreviewController): HTMLElement {
  const host = document.createElement("div");
  document.body.append(host);
  const dispose = render(() => FilePreview({ controller, testIdPrefix: "quick-view" }), host);
  disposers.push(() => {
    dispose();
    host.remove();
  });
  return host;
}

function summary(overrides: Partial<QuickViewFolderSummary> = {}): QuickViewFolderSummary {
  return {
    path: "/work/docs",
    files: 12,
    folders: 3,
    total_bytes: 2048,
    state: "complete",
    ...overrides,
  };
}

describe("quick view folder summary (UX-28)", () => {
  it("labels counts, size and progress", () => {
    expect(folderCountsLabel(summary())).toBe("12 files · 3 folders · 2.0 KiB");
    expect(folderCountsLabel(summary({ files: 1, folders: 1, total_bytes: 5 }))).toBe(
      "1 file · 1 folder · 5 B",
    );
    expect(folderStateLabel(summary({ state: "counting" }))).toBe("Counting…");
    expect(folderStateLabel(summary())).toBeNull();
  });

  it("shows the summary instead of 'Nothing to preview.' and drops it for a file", async () => {
    let onFolder = true;
    const asked: Query[] = [];
    const controller = createFilePreviewController({
      source: "quick-view",
      query: (q: Query): Promise<QueryResult> => {
        asked.push(q);
        if (q === "QuickViewFolder") {
          return Promise.resolve({ QuickViewFolder: summary({ state: "counting" }) });
        }
        if (onFolder) return Promise.reject({ kind: "NoViewerSession", reason: "directory" });
        return Promise.resolve({
          View: {
            path: "/work/a.txt",
            mode: "text",
            encoding: "utf8",
            file_size: 3,
            payload: {
              Text: {
                lines: [{ line_index: 0, byte_offset: 0, text: "abc" }],
                spans: [],
                exhausted: true,
                indexed_lines: 1,
                match_spans: [],
              },
            },
          },
        });
      },
    });
    await controller.attach();
    expect(asked).toContain("QuickViewFolder");

    const host = mount(controller);
    const card = host.querySelector('[data-testid="quick-view-folder-summary"]');
    expect(card).not.toBeNull();
    expect(card!.textContent).toContain("docs");
    expect(card!.textContent).toContain("12 files · 3 folders · 2.0 KiB");
    expect(card!.textContent).toContain("Counting…");
    expect(host.querySelector('[data-testid="quick-view-empty"]')).toBeNull();

    onFolder = false;
    await controller.attach();
    expect(controller.snapshot().folder).toBeNull();
    expect(host.querySelector('[data-testid="quick-view-folder-summary"]')).toBeNull();
  });

  it("the F3 viewer never asks for a folder summary", async () => {
    const asked: Query[] = [];
    const controller = createFilePreviewController({
      source: "view",
      query: (q: Query): Promise<QueryResult> => {
        asked.push(q);
        return Promise.reject({ kind: "NoViewerSession", reason: "none" });
      },
    });
    await controller.attach();
    expect(asked).not.toContain("QuickViewFolder");
    expect(controller.snapshot().missing).toBe(true);
    expect(controller.snapshot().folder).toBeNull();
  });
});
