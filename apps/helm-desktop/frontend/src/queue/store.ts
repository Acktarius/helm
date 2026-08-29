/**
 * Queue query store — Jobs / Job / JobErrors / Undo, refreshed on invalidation.
 *
 * `JobUpdated` is an address: this store re-queries. Progress, conflicts, and
 * outcomes come from query results, never from the event payload alone.
 *
 * Startup is show-and-wait: `refreshJobs` lists recovered work and never
 * dispatches resume. Conflict focus auto-opens from query results.
 */
import { createSignal, type Accessor } from "solid-js";

import type {
  Command,
  ConflictDecision,
  JobErrorWindow,
  JobInfo,
  Query,
  QueryResult,
  UndoInfo,
} from "../generated/api";
import { createConflictFocus, remainingParkedCount, resolveConflictCommand } from "./conflict";
import { commandForAction, type JobAction } from "./controls";

const JOB_ERRORS_WINDOW = 50;

export type QueueQueryFn = (q: Query) => Promise<QueryResult>;
export type QueueDispatchFn = (command: Command) => Promise<QueryResult | null>;

export interface QueueStore {
  jobs: Accessor<JobInfo[]>;
  /** Authoritative global undo status; undefined only until the first query lands. */
  undo: Accessor<UndoInfo | undefined>;
  job: (id: number) => Accessor<JobInfo | null | undefined>;
  jobErrors: (id: number) => Accessor<JobErrorWindow | undefined>;
  panelOpen: Accessor<boolean>;
  openPanel: () => void;
  closePanel: () => void;
  focusedConflictId: Accessor<number | null>;
  remainingParked: Accessor<number>;
  refreshJobs: () => Promise<JobInfo[]>;
  refreshUndo: () => Promise<UndoInfo>;
  refreshJob: (id: number) => Promise<JobInfo | null>;
  refreshJobErrors: (id: number) => Promise<JobErrorWindow>;
  /** Dispatch the shared command only for an authoritative Ready state. */
  runUndo: () => Promise<boolean>;
  /** Invalidate from `JobUpdated`: Jobs + Job + Undo; JobErrors only if already visible. */
  onJobUpdated: (jobId: number) => Promise<void>;
  pauseJob: (id: number) => Promise<void>;
  resumeJob: (id: number) => Promise<void>;
  resumeRecoveredJob: (id: number) => Promise<void>;
  cancelJob: (id: number) => Promise<void>;
  runJobAction: (job: JobInfo, action: JobAction) => Promise<void>;
  resolveConflict: (
    jobId: number,
    decision: ConflictDecision,
    applyToAll: boolean,
  ) => Promise<void>;
  dismissConflict: () => void;
  reopenConflict: (jobId: number) => void;
}

export function createQueueStore(deps: {
  query: QueueQueryFn;
  dispatch?: QueueDispatchFn;
}): QueueStore {
  const [jobs, setJobs] = createSignal<JobInfo[]>([]);
  const [undo, setUndo] = createSignal<UndoInfo>();
  const [jobById, setJobById] = createSignal<Record<number, JobInfo | null>>({});
  const [errorsById, setErrorsById] = createSignal<Record<number, JobErrorWindow>>({});
  const [panelOpen, setPanelOpen] = createSignal(false);
  /** Job ids for which the errors view has been opened (failures visible). */
  const visibleErrors = new Set<number>();
  const conflict = createConflictFocus();

  async function send(command: Command): Promise<void> {
    if (!deps.dispatch) {
      throw new Error("queue store: dispatch is not configured");
    }
    await deps.dispatch(command);
  }

  async function refreshJobs(): Promise<JobInfo[]> {
    const result = await deps.query("Jobs");
    if (!("Jobs" in result)) {
      throw new Error(`expected a Jobs result, got ${Object.keys(result)[0]}`);
    }
    setJobs(result.Jobs);
    conflict.observe(result.Jobs);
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

  async function refreshUndo(): Promise<UndoInfo> {
    const result = await deps.query("Undo");
    if (!("Undo" in result)) {
      throw new Error(`expected an Undo result, got ${Object.keys(result)[0]}`);
    }
    setUndo(result.Undo);
    return result.Undo;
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
    const tasks: Promise<unknown>[] = [refreshJobs(), refreshJob(jobId), refreshUndo()];
    if (visibleErrors.has(jobId)) {
      tasks.push(refreshJobErrors(jobId));
    }
    await Promise.all(tasks);
  }

  async function runJobAction(info: JobInfo, action: JobAction): Promise<void> {
    if (action === "showErrors") {
      await refreshJobErrors(info.id);
      return;
    }
    if (action === "reopenConflict") {
      conflict.reopen(info.id);
      return;
    }
    const command = commandForAction(info.id, action);
    if (command) {
      await send(command);
    }
  }

  async function runUndo(): Promise<boolean> {
    if (undo()?.state !== "Ready") return false;
    await send({ Execute: { id: "file.undo" } });
    await Promise.all([refreshJobs(), refreshUndo()]);
    return true;
  }

  async function resolveConflict(
    jobId: number,
    decision: ConflictDecision,
    applyToAll: boolean,
  ): Promise<void> {
    await send(resolveConflictCommand(jobId, decision, applyToAll));
    conflict.clearAfterResolve(jobId);
  }

  return {
    jobs,
    undo,
    job: (id) => () => jobById()[id],
    jobErrors: (id) => () => errorsById()[id],
    panelOpen,
    openPanel: () => setPanelOpen(true),
    closePanel: () => setPanelOpen(false),
    focusedConflictId: conflict.focusedId,
    remainingParked: () => remainingParkedCount(jobs(), conflict.focusedId()),
    refreshJobs,
    refreshUndo,
    refreshJob,
    refreshJobErrors,
    runUndo,
    onJobUpdated,
    pauseJob: (id) => send({ PauseJob: { job: id } }),
    resumeJob: (id) => send({ ResumeJob: { job: id } }),
    resumeRecoveredJob: (id) => send({ ResumeRecovered: { job: id } }),
    cancelJob: (id) => send({ CancelJob: { job: id } }),
    runJobAction,
    resolveConflict,
    dismissConflict: () => conflict.dismiss(),
    reopenConflict: (jobId) => conflict.reopen(jobId),
  };
}
