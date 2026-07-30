/**
 * Queue query store — Jobs / Job / JobErrors, refreshed on invalidation.
 *
 * `JobUpdated` is an address: this store re-queries. Progress, conflicts, and
 * outcomes come from query results, never from the event payload alone.
 */
import { createSignal, type Accessor } from "solid-js";

import type { JobErrorWindow, JobInfo, Query, QueryResult } from "../generated/api";

const JOB_ERRORS_WINDOW = 50;

export type QueueQueryFn = (q: Query) => Promise<QueryResult>;

export interface QueueStore {
  jobs: Accessor<JobInfo[]>;
  job: (id: number) => Accessor<JobInfo | null | undefined>;
  jobErrors: (id: number) => Accessor<JobErrorWindow | undefined>;
  panelOpen: Accessor<boolean>;
  openPanel: () => void;
  closePanel: () => void;
  refreshJobs: () => Promise<JobInfo[]>;
  refreshJob: (id: number) => Promise<JobInfo | null>;
  refreshJobErrors: (id: number) => Promise<JobErrorWindow>;
  /** Invalidate from `JobUpdated`: Jobs + Job; JobErrors only if already visible. */
  onJobUpdated: (jobId: number) => Promise<void>;
}

export function createQueueStore(deps: { query: QueueQueryFn }): QueueStore {
  const [jobs, setJobs] = createSignal<JobInfo[]>([]);
  const [jobById, setJobById] = createSignal<Record<number, JobInfo | null>>({});
  const [errorsById, setErrorsById] = createSignal<Record<number, JobErrorWindow>>({});
  const [panelOpen, setPanelOpen] = createSignal(false);
  /** Job ids for which the errors view has been opened (failures visible). */
  const visibleErrors = new Set<number>();

  async function refreshJobs(): Promise<JobInfo[]> {
    const result = await deps.query("Jobs");
    if (!("Jobs" in result)) {
      throw new Error(`expected a Jobs result, got ${Object.keys(result)[0]}`);
    }
    setJobs(result.Jobs);
    return result.Jobs;
  }

  async function refreshJob(id: number): Promise<JobInfo | null> {
    const result = await deps.query({ Job: { job: id } });
    if (!("Job" in result)) {
      throw new Error(`expected a Job result, got ${Object.keys(result)[0]}`);
    }
    setJobById((prev) => ({ ...prev, [id]: result.Job }));
    return result.Job;
  }

  async function refreshJobErrors(id: number): Promise<JobErrorWindow> {
    const result = await deps.query({
      JobErrors: { job: id, offset: 0, len: JOB_ERRORS_WINDOW },
    });
    if (!("JobErrors" in result)) {
      throw new Error(`expected a JobErrors result, got ${Object.keys(result)[0]}`);
    }
    visibleErrors.add(id);
    setErrorsById((prev) => ({ ...prev, [id]: result.JobErrors }));
    return result.JobErrors;
  }

  async function onJobUpdated(jobId: number): Promise<void> {
    const tasks: Promise<unknown>[] = [refreshJobs(), refreshJob(jobId)];
    if (visibleErrors.has(jobId)) {
      tasks.push(refreshJobErrors(jobId));
    }
    await Promise.all(tasks);
  }

  return {
    jobs,
    job: (id) => () => jobById()[id],
    jobErrors: (id) => () => errorsById()[id],
    panelOpen,
    openPanel: () => setPanelOpen(true),
    closePanel: () => setPanelOpen(false),
    refreshJobs,
    refreshJob,
    refreshJobErrors,
    onJobUpdated,
  };
}
