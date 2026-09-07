/**
 * Appearance's live sample is a bounded synthetic listing (six rows, mixed
 * dirs and files, independent selection and cursor) — never a mounted
 * workspace. These tests pin `SAMPLE_ENTRIES` before `sampleListing.ts`
 * exists (workspace-settings-redesign).
 */
import { describe, expect, it } from "vitest";

import { SAMPLE_ENTRIES, SAMPLE_LABEL } from "./sampleListing";

describe("SAMPLE_LABEL", () => {
  it("is the contract caption, not the reference-image 'Live preview' wording", () => {
    expect(SAMPLE_LABEL).toBe("Sample listing");
  });
});

describe("SAMPLE_ENTRIES", () => {
  it("is six rows with at least two directories and two files", () => {
    expect(SAMPLE_ENTRIES).toHaveLength(6);
    const dirs = SAMPLE_ENTRIES.filter((entry) => entry.kind === "dir");
    const files = SAMPLE_ENTRIES.filter((entry) => entry.kind === "file");
    expect(dirs.length).toBeGreaterThanOrEqual(2);
    expect(files.length).toBeGreaterThanOrEqual(2);
    expect(dirs.length + files.length).toBe(SAMPLE_ENTRIES.length);
  });

  it("gives every row a unique name", () => {
    const names = SAMPLE_ENTRIES.map((entry) => entry.name);
    expect(new Set(names).size).toBe(names.length);
  });

  it("marks exactly one selected row and exactly one cursor row, on different entries", () => {
    const selected = SAMPLE_ENTRIES.filter((entry) => entry.selected);
    const cursor = SAMPLE_ENTRIES.filter((entry) => entry.cursor);
    expect(selected).toHaveLength(1);
    expect(cursor).toHaveLength(1);
    expect(selected[0]!.name).not.toBe(cursor[0]!.name);
  });

  it("leaves directory rows without an extension", () => {
    for (const entry of SAMPLE_ENTRIES) {
      if (entry.kind === "dir") {
        expect(entry.ext).toBe("");
      }
    }
  });
});
