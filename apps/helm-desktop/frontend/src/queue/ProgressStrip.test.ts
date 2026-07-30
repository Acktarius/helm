import { describe, expect, it } from "vitest";

import { aggregateProgress } from "./aggregate";
import type { JobInfo } from "../generated/api";

/**
 * ProgressStrip renders from aggregateProgress. Assert the strip's inputs
 * map to the same aggregate the component will show — UI chrome is group-5
 * territory; this guards the click contract's data path.
 */
describe("progress strip aggregate input", () => {
  function job(partial: Partial<JobInfo> & Pick<JobInfo, "id" | "state">): JobInfo {
    return {
      verb: "copy",
      progress: { items_done: 0, items_total: 0, bytes_done: 0, bytes_total: 0 },
      generation: 1,
      failure_count: 0,
      skipped: 0,
      parked_on: null,
    awaiting_resume: false,
      ...partial,
    };
  }

  it("feeds indeterminate when totals are unknown so the strip cannot fake 0%", () => {
    const jobs = [job({ id: 1, state: "Running" })];
    expect(aggregateProgress(jobs).kind).toBe("indeterminate");
  });
});
