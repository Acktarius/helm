import { describe, expect, it, vi } from "vitest";

import type { JobErrorWindow, JobInfo, Query, QueryResult } from "../generated/api";
import { createQueueStore } from "./store";

function progress() {
  return { items_done: 0, items_total: 0, bytes_done: 0, bytes_total: 0 };
}

function job(id: number, state: JobInfo["state"] = "Running"): JobInfo {
  return {
    id,
    verb: "copy",
    state,
    progress: progress(),
    generation: 1,
    failure_count: 0,
    skipped: 0,
    parked_on: null,
    awaiting_resume: false,
  };
}

describe("createQueueStore", () => {
  it("loads Jobs from the query surface and stores them", async () => {
    const listed = [job(1), job(2, "Completed")];
    const runQuery = vi.fn(async (q: Query): Promise<QueryResult> => {
      expect(q).toBe("Jobs");
      return { Jobs: listed };
    });

    const store = createQueueStore({ query: runQuery });
    await store.refreshJobs();

    expect(store.jobs()).toEqual(listed);
    expect(runQuery).toHaveBeenCalledTimes(1);
  });

  it("loads one Job by id", async () => {
    const one = job(7, "Paused");
    const runQuery = vi.fn(async (q: Query): Promise<QueryResult> => {
      expect(q).toEqual({ Job: { job: 7 } });
      return { Job: one };
    });

    const store = createQueueStore({ query: runQuery });
    const got = await store.refreshJob(7);

    expect(got).toEqual(one);
    expect(store.job(7)()).toEqual(one);
  });

  it("loads JobErrors only when asked (failures visible)", async () => {
    const window_: JobErrorWindow = {
      errors: [{ path: "/a", reason: "denied" }],
      total: 1,
    };
    const runQuery = vi.fn(async (q: Query): Promise<QueryResult> => {
      expect(q).toEqual({ JobErrors: { job: 3, offset: 0, len: 50 } });
      return { JobErrors: window_ };
    });

    const store = createQueueStore({ query: runQuery });
    const got = await store.refreshJobErrors(3);

    expect(got).toEqual(window_);
    expect(store.jobErrors(3)()).toEqual(window_);
  });

  it("onJobUpdated refreshes Jobs and the affected Job, and JobErrors when visible", async () => {
    const listed = [job(3)];
    const one = job(3, "Running");
    const errors: JobErrorWindow = { errors: [], total: 0 };
    const runQuery = vi.fn(async (q: Query): Promise<QueryResult> => {
      if (q === "Jobs") return { Jobs: listed };
      if (typeof q === "object" && "Job" in q) return { Job: one };
      if (typeof q === "object" && "JobErrors" in q) return { JobErrors: errors };
      throw new Error(`unexpected query ${JSON.stringify(q)}`);
    });

    const store = createQueueStore({ query: runQuery });
    // Failures are visible once JobErrors has been loaded for this job.
    await store.refreshJobErrors(3);
    runQuery.mockClear();

    await store.onJobUpdated(3);

    const kinds = runQuery.mock.calls.map(([q]) =>
      q === "Jobs" ? "Jobs" : typeof q === "object" && "Job" in q ? "Job" : "JobErrors",
    );
    expect(kinds).toContain("Jobs");
    expect(kinds).toContain("Job");
    expect(kinds).toContain("JobErrors");
  });

  it("onJobUpdated does not refresh JobErrors when failures are not visible", async () => {
    const runQuery = vi.fn(async (q: Query): Promise<QueryResult> => {
      if (q === "Jobs") return { Jobs: [] };
      if (typeof q === "object" && "Job" in q) return { Job: null };
      throw new Error(`JobErrors must not be queried: ${JSON.stringify(q)}`);
    });

    const store = createQueueStore({ query: runQuery });
    await store.onJobUpdated(9);

    const askedErrors = runQuery.mock.calls.some(
      ([q]) => typeof q === "object" && q !== null && "JobErrors" in q,
    );
    expect(askedErrors).toBe(false);
  });

  it("exposes panelOpen toggled by openPanel / closePanel", () => {
    const store = createQueueStore({
      query: async () => {
        throw new Error("unused");
      },
    });
    expect(store.panelOpen()).toBe(false);
    store.openPanel();
    expect(store.panelOpen()).toBe(true);
    store.closePanel();
    expect(store.panelOpen()).toBe(false);
  });
});
