import { describe, expect, it } from "vitest";

import type { CurrentItem, FileOutcomeRow, FileOutcomeWindow } from "../generated/api";
import { formatBytes } from "../panel/format";
import {
  FILE_OUTCOME_PAGE_SIZE,
  MAX_FILE_OUTCOME_WINDOW_LEN,
  fileOutcomeName,
  fileOutcomeState,
  fileOutcomeTransferred,
  filesTabLabel,
  issuesTabLabel,
  retainedRangeText,
} from "./fileOutcomes";

function window_(rows: FileOutcomeRow[], extras: Partial<FileOutcomeWindow> = {}): FileOutcomeWindow {
  return {
    rows,
    total: extras.total ?? rows.length,
    retained_from: extras.retained_from ?? 0,
    generation: extras.generation ?? 1,
  };
}

describe("file outcome state — Expired is never Waiting or Copied", () => {
  it("labels an Expired row Expired", () => {
    expect(fileOutcomeState("Expired", { verb: "copy" })).toBe("Expired");
  });

  it("does not relabel Expired as Waiting or Copied", () => {
    const label = fileOutcomeState("Expired", { verb: "copy" });
    expect(label).not.toBe("Waiting");
    expect(label).not.toBe("Copied");
    expect(label).not.toBe("Copying");
  });

  it("Pending is Waiting unless it is the current transferring path", () => {
    const pending: FileOutcomeRow = { Pending: { path: "/dst/notes.txt" } };
    expect(fileOutcomeState(pending, { verb: "copy" })).toBe("Waiting");
    expect(fileOutcomeState(pending, { verb: "copy", currentPath: "/dst/notes.txt" })).toBe("Copying");
    expect(fileOutcomeState(pending, { verb: "copy", currentPath: "/dst/other.txt" })).toBe("Waiting");
  });

  it("Settled Succeeded is Copied for a copy job, Skipped/Failed stay truthful", () => {
    expect(fileOutcomeState({ Settled: { path: "/a", result: "Succeeded" } }, { verb: "copy" })).toBe("Copied");
    expect(fileOutcomeState({ Settled: { path: "/a", result: "Skipped" } }, { verb: "copy" })).toBe("Skipped");
    expect(fileOutcomeState({ Settled: { path: "/a", result: "Failed" } }, { verb: "copy" })).toBe("Failed");
  });
});

describe("file outcome transferred bytes — never fabricated", () => {
  it("shows — for a settled or pending row with no current_item bytes", () => {
    expect(fileOutcomeTransferred({ Settled: { path: "/a.jpg", result: "Succeeded" } }, undefined)).toBe("—");
    expect(fileOutcomeTransferred({ Pending: { path: "/b.mp4" } }, undefined)).toBe("—");
    expect(fileOutcomeTransferred("Expired", undefined)).toBe("—");
  });

  it("shows current_item bytes only for the transferring path, derived from the fixture", () => {
    const current: CurrentItem = {
      path: "/Movies/sample-movie.mp4",
      total: { Known: 800_000_000 },
      transferred: { Known: 440_000_000 },
    };
    const transferring: FileOutcomeRow = { Pending: { path: current.path } };
    const other: FileOutcomeRow = { Pending: { path: "/Movies/notes.txt" } };
    const expected = `${formatBytes(current.transferred !== "Unknown" ? current.transferred.Known : 0)} / ${formatBytes(current.total !== "Unknown" ? current.total.Known : 0)}`;
    expect(fileOutcomeTransferred(transferring, current)).toBe(expected);
    expect(fileOutcomeTransferred(other, current)).toBe("—");
  });
});

describe("Expired rows have no filename to invent", () => {
  it("names Expired as — rather than a placeholder path", () => {
    expect(fileOutcomeName("Expired")).toBe("—");
    expect(fileOutcomeName({ Pending: { path: "/dst/notes.txt" } })).toBe("notes.txt");
  });
});

describe("bounded paging — page size is under the API cap and loaded/total is visible", () => {
  it("uses a page size at most MAX_FILE_OUTCOME_WINDOW_LEN", () => {
    expect(MAX_FILE_OUTCOME_WINDOW_LEN).toBe(128);
    expect(FILE_OUTCOME_PAGE_SIZE).toBeLessThanOrEqual(MAX_FILE_OUTCOME_WINDOW_LEN);
    expect(FILE_OUTCOME_PAGE_SIZE).toBeGreaterThan(0);
  });

  it("reports retained range from the window fields, not a guessed slice", () => {
    const page = window_(["Expired", { Settled: { path: "/kept.txt", result: "Succeeded" } }], {
      total: 40,
      retained_from: 12,
    });
    const text = retainedRangeText(page);
    expect(text).toContain(String(page.retained_from));
    expect(text).toContain(String(page.rows.length));
    expect(text).toContain(String(page.total));
  });
});

describe("tab labels carry the authoritative counts", () => {
  it("Files uses the outcome window total and Issues uses the error window total", () => {
    expect(filesTabLabel(4)).toBe("Files 4");
    expect(issuesTabLabel(0)).toBe("Issues 0");
    expect(issuesTabLabel(2)).toBe("Issues 2");
  });
});
