import { describe, expect, it } from "vitest";

import type { JobInfo, Observation } from "../generated/api";
import { historyRowPresentation } from "./historyRow";

function job(partial: Partial<JobInfo> & { state: JobInfo["state"] }): JobInfo {
  return {
    id: 1,
    verb: "copy",
    progress: { items_done: 4, items_total: 4, bytes_done: 400, bytes_total: 400 },
    generation: 1,
    failure_count: 0,
    skipped: 0,
    parked_on: null,
    awaiting_resume: false,
    ...partial,
  };
}

describe("historyRowPresentation — outcome text reuses the same headline rule as the band", () => {
  it("Completed", () => {
    expect(historyRowPresentation(job({ state: "Completed" })).headline).toBe("Completed");
  });

  it("CompletedWithErrors names the exact failure count, singular", () => {
    expect(historyRowPresentation(job({ state: "CompletedWithErrors", failure_count: 1 })).headline).toBe(
      "Finished with 1 error",
    );
  });

  it("CompletedWithErrors names the exact failure count, plural", () => {
    expect(historyRowPresentation(job({ state: "CompletedWithErrors", failure_count: 4 })).headline).toBe(
      "Finished with 4 errors",
    );
  });

  it("Failed never reads as success", () => {
    expect(historyRowPresentation(job({ state: "Failed" })).headline).toBe("Failed");
  });

  it("Cancelled", () => {
    expect(historyRowPresentation(job({ state: "Cancelled" })).headline).toBe("Cancelled");
  });
});

describe("historyRowPresentation — destination, when known, from Observation.route", () => {
  it("is the Transfer destination, never the parked conflict target", () => {
    const routeDest = "/Archive/Backup";
    const parkedTarget = "/conflict/notes.txt";
    const j = job({
      state: "Completed",
      parked_on: { target: parkedTarget, existing_is_dir: false, existing_size: 10, source: "/a/notes.txt" },
    });
    const obs: Observation = {
      generation: 1,
      phase: "Settled",
      route: { Transfer: { destination: routeDest, sources: { count: 1, representative: "notes.txt" } } },
      total: { Known: 400 },
      unit: "Bytes",
      timing: { elapsed: { KnownMs: 1 }, eta_ms: null, rate_bytes_per_sec: null },
      file_outcomes: { succeeded: 1, skipped: 0, failed: 0, pending: 0, split_known: true },
      current_item: null,
    };
    expect(historyRowPresentation(j, obs).destination).toBe(routeDest);
    expect(historyRowPresentation(j, obs).destination).not.toBe(parkedTarget);
  });

  it("is the honest placeholder when Observation has not loaded — never a guess", () => {
    expect(historyRowPresentation(job({ state: "Completed" })).destination).toBe("—");
  });
});

describe("historyRowPresentation — finish time: rendered when the wire has one, honest when it does not", () => {
  it("renders JobInfo.finish_time as a real local time, not the placeholder", () => {
    // A fixed, arbitrary instant — the exact wall-clock value is irrelevant
    // to this test, which recomputes the same local-time formatting from
    // the same epoch milliseconds rather than asserting a hardcoded string,
    // so it does not depend on the test runner's own timezone.
    const finishMs = Date.UTC(2024, 0, 1, 12, 34);
    const rendered = historyRowPresentation(job({ state: "Completed", finish_time: finishMs })).finishTime;
    expect(rendered).not.toBe("Time unavailable");
    const expected = new Date(finishMs).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
    expect(rendered).toBe(expected);
  });

  it("renders a CompletedWithErrors/Failed job's finish_time exactly like a clean Completed one", () => {
    const finishMs = Date.UTC(2024, 5, 15, 3, 5);
    const expected = new Date(finishMs).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
    expect(
      historyRowPresentation(job({ state: "CompletedWithErrors", failure_count: 1, finish_time: finishMs }))
        .finishTime,
    ).toBe(expected);
    expect(historyRowPresentation(job({ state: "Failed", finish_time: finishMs })).finishTime).toBe(expected);
  });

  it("reports 'Time unavailable' for the genuinely honest gap — a job with no wire finish_time (not yet terminal, or recovered/legacy)", () => {
    // `JobRecord::recovered` leaves `finish_time: None` for a job whose
    // journal predates this field, and `to_api_finish_time` maps that
    // straight through as `null` — never a fabricated recovery-time or
    // zero value (`helm_ops::engine`'s `a_recovered_terminal_job_reports_no_finish_time`
    // is the engine-side proof of the identical fact).
    expect(historyRowPresentation(job({ state: "Completed", finish_time: null })).finishTime).toBe(
      "Time unavailable",
    );
    expect(historyRowPresentation(job({ state: "Failed", finish_time: undefined })).finishTime).toBe(
      "Time unavailable",
    );
  });
});
