import { describe, expect, it, vi } from "vitest";
import type { Row, UsageEntry, UsageWindow } from "../generated/api";
import { affectedJob, affectedTab, routeCoreEvent } from "../events";
import { chordFromEvent } from "../keys/chord";
import { formatUsageCell, formatUsageFooter } from "./spaceUsage";

function makeRow(partial: Partial<Row> = {}): Row {
  return {
    name: "item",
    size: 0,
    is_dir: true,
    is_symlink: false,
    is_hidden: false,
    mtime: null,
    selected: false,
    pending_cut: false,
    is_parent: false,
    dir_size_computed: false,
    ...partial,
  };
}

describe("spaceUsage formatting", () => {
  it("formats every UsageState honestly and computes share bar percentages", () => {
    const cases: Array<{
      name: string;
      row: Row;
      entry: UsageEntry;
      expectedText: string;
      expectedSpinning: boolean;
      expectedMuted: boolean;
      expectedShare: number | null;
    }> = [
      {
        name: "queued directory",
        row: makeRow({ name: "a", is_dir: true }),
        entry: { state: "queued", bytes: 0, share_bps: null, approximate: false },
        expectedText: "queued",
        expectedSpinning: false,
        expectedMuted: true,
        expectedShare: null,
      },
      {
        name: "scanning directory with bytes so far",
        row: makeRow({ name: "b", is_dir: true }),
        entry: { state: "scanning", bytes: 2048, share_bps: null, approximate: false },
        expectedText: "2.0 KB",
        expectedSpinning: true,
        expectedMuted: false,
        expectedShare: null,
      },
      {
        name: "done directory with share bar",
        row: makeRow({ name: "c", is_dir: true, size: 5120, dir_size_computed: true }),
        entry: { state: "done", bytes: 5120, share_bps: 4200, approximate: false },
        expectedText: "5.0 KB",
        expectedSpinning: false,
        expectedMuted: false,
        expectedShare: 42,
      },
      {
        name: "incomplete directory with lower-bound prefix",
        row: makeRow({ name: "d", is_dir: true }),
        entry: { state: "incomplete", bytes: 640 * 1024 * 1024, share_bps: null, approximate: false },
        expectedText: "≥ 640 MB",
        expectedSpinning: false,
        expectedMuted: true,
        expectedShare: null,
      },
      {
        name: "excluded symlink or other volume",
        row: makeRow({ name: "link", is_dir: false, is_symlink: true }),
        entry: { state: "excluded", bytes: 0, share_bps: null, approximate: false },
        expectedText: "excluded",
        expectedSpinning: false,
        expectedMuted: true,
        expectedShare: null,
      },
      {
        name: "stale directory with approximate prefix and share",
        row: makeRow({ name: "old", is_dir: true }),
        entry: { state: "stale", bytes: 4 * 1024 * 1024, share_bps: 2500, approximate: true },
        expectedText: "~4.0 MB",
        expectedSpinning: false,
        expectedMuted: false,
        expectedShare: 25,
      },
      {
        name: "regular file inside a stale folder gets approximate share bar",
        row: makeRow({ name: "big.iso", is_dir: false, size: 1024 * 1024 }),
        entry: { state: "done", bytes: 1024 * 1024, share_bps: 4000, approximate: true },
        expectedText: "~1.0 MB",
        expectedSpinning: false,
        expectedMuted: false,
        expectedShare: 40,
      },
    ];

    for (const tc of cases) {
      const cell = formatUsageCell(tc.row, tc.entry);
      expect(cell.text, tc.name).toBe(tc.expectedText);
      expect(cell.spinning, tc.name).toBe(tc.expectedSpinning);
      expect(cell.muted, tc.name).toBe(tc.expectedMuted);
      expect(cell.sharePercent, tc.name).toBe(tc.expectedShare);
    }
  });

  it("falls back to plain formatSize when no usage entry applies", () => {
    const dir = formatUsageCell(makeRow({ is_dir: true, size: 4096, dir_size_computed: false }), null);
    expect(dir.text).toBe("—");
    expect(dir.sharePercent).toBeNull();
    expect(dir.spinning).toBe(false);

    const file = formatUsageCell(makeRow({ is_dir: false, size: 512 }), undefined);
    expect(file.text).toBe("512 B");
    expect(file.sharePercent).toBeNull();
  });

  it("formats the footer as 'n / m folders · scanned hh:mm' and handles running/unretained states", () => {
    const finishedAt = new Date(2026, 5, 1, 14, 2, 0).getTime();
    const base: UsageWindow = {
      scan: "finished",
      finished_at: finishedAt,
      detail_retained: true,
      folder: { state: "done", bytes: 1000, share_bps: 10000, approximate: false },
      subfolders_done: 12,
      subfolders_total: 38,
      rows: [],
    };
    expect(formatUsageFooter(base)).toBe("12 / 38 folders · scanned 14:02");
    expect(formatUsageFooter({ ...base, scan: "running", finished_at: null })).toBe(
      "12 / 38 folders · scanning",
    );
    expect(formatUsageFooter({ ...base, scan: "cancelled", finished_at: null })).toBe(
      "12 / 38 folders · cancelled",
    );
    expect(formatUsageFooter({ ...base, detail_retained: false })).toBe(
      "12 / 38 folders · scanned 14:02 · detail not retained",
    );
    expect(formatUsageFooter(null)).toBeNull();
  });

  it("transcribes Alt+Shift+Enter and routes SpaceUsageChanged without inventing a tab", () => {
    expect(
      chordFromEvent({ key: "Enter", ctrlKey: false, altKey: true, shiftKey: true }),
    ).toBe("Alt+Shift+Enter");

    const event = { SpaceUsageChanged: { generation: 9 } } as const;
    expect(affectedTab(event)).toBeNull();
    expect(affectedJob(event)).toBeNull();

    const onListing = vi.fn();
    const onJob = vi.fn();
    const onLocations = vi.fn();
    const onSpaceUsage = vi.fn();
    routeCoreEvent(event, { onListing, onJob, onLocations, onSpaceUsage });
    expect(onSpaceUsage).toHaveBeenCalledWith(9);
    expect(onListing).not.toHaveBeenCalled();
    expect(onJob).not.toHaveBeenCalled();
    expect(onLocations).not.toHaveBeenCalled();
  });
});
