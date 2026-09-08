import { describe, expect, it } from "vitest";

import type { JobInfo, JobState } from "../generated/api";
import { activityStripTarget, erroredJobs } from "./activityStripTargeting";
import { controlsForState } from "./controls";

function job(id: number, state: JobState, extras: Partial<JobInfo> = {}): JobInfo {
  return {
    id,
    verb: "copy",
    state,
    progress: { items_done: 2, items_total: 10, bytes_done: 100, bytes_total: 500 },
    generation: 1,
    failure_count: 0,
    skipped: 0,
    parked_on: null,
    awaiting_resume: false,
    ...extras,
  };
}

/**
 * Group-02 review finding 4, fixed rather than deferred.
 *
 * `isActiveJob` treats `CompletedWithErrors` as terminal — correct for progress
 * arithmetic, since a failed job contributes nothing to a percentage. But the
 * strip used the same predicate to decide what to SHOW, so with nothing running
 * it read "Queue idle" while a failed job sat in the panel, and `controlsFor`
 * returns `["showErrors"]` for that state — the one control that opens the
 * failure list was unreachable by construction.
 *
 * queue-ui: "Idle, indeterminate, errors, conflicts and recovered jobs SHALL
 * remain visible and actionable." One click into the job panel is not that.
 *
 * Expected controls come from `controlsForState`, never a literal, so this
 * moves with that contract instead of drifting from it.
 */
describe("activityStripTarget — a failed job is visible and actionable", () => {
  it("addresses the strip to a single errored job when nothing is running", () => {
    const jobs = [job(4, "Completed"), job(9, "CompletedWithErrors")];
    expect(activityStripTarget(jobs)).toEqual({
      kind: "single",
      jobId: 9,
      controls: controlsForState("CompletedWithErrors"),
    });
  });

  it("carries the Errors control, so the failure list is reachable from the strip", () => {
    const target = activityStripTarget([job(9, "CompletedWithErrors")]);
    expect(target.kind).toBe("single");
    if (target.kind !== "single") throw new Error("expected the single variant");
    expect(target.controls).toContain("showErrors");
  });

  it("addresses the errored job's own id, not the first entry", () => {
    // A terminal, non-errored job sits first with a different id: an
    // implementation reaching for `jobs[0]` addresses the wrong job.
    const target = activityStripTarget([job(1, "Cancelled"), job(77, "CompletedWithErrors")]);
    expect(target.kind).toBe("single");
    if (target.kind !== "single") throw new Error("expected the single variant");
    expect(target.jobId).toBe(77);
  });

  it("sends several failures to the panel rather than guessing which one a control means", () => {
    const jobs = [job(1, "CompletedWithErrors"), job(2, "CompletedWithErrors")];
    const target = activityStripTarget(jobs);
    expect(target).toEqual({ kind: "aggregate", activeCount: 2 });
    expect("jobId" in target).toBe(false);
    expect("controls" in target).toBe(false);
  });

  it("still prefers a running job over a past failure", () => {
    // A live operation is what the user is watching; the failure stays in the
    // panel until the queue is quiet again.
    const jobs = [job(9, "CompletedWithErrors"), job(3, "Running")];
    expect(activityStripTarget(jobs)).toEqual({
      kind: "single",
      jobId: 3,
      controls: controlsForState("Running"),
    });
  });

  it("is still idle when every job finished cleanly", () => {
    expect(activityStripTarget([job(1, "Completed"), job(2, "Cancelled")])).toEqual({
      kind: "idle",
    });
  });

  it("counts a hard failure as errored too, not just a partial one", () => {
    // Matching only `CompletedWithErrors` left `Failed` invisible: the strip
    // read "Queue idle" with nothing anywhere saying the work did not happen.
    const jobs = [
      job(1, "Completed"),
      job(2, "Failed"),
      job(3, "CompletedWithErrors"),
      job(4, "Cancelled"),
    ];
    expect(erroredJobs(jobs).map((j) => j.id)).toEqual([2, 3]);
  });

  it("surfaces a lone hard failure in the strip", () => {
    const target = activityStripTarget([job(1, "Completed"), job(8, "Failed")]);
    expect(target).toEqual({
      kind: "single",
      jobId: 8,
      controls: controlsForState("Failed"),
    });
  });
});
