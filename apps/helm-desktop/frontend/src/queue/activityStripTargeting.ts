/**
 * Pure model for who the activity strip's inline controls address
 * (workspace-shell-redesign, queue-ui spec: "Reference activity strip
 * preserves truthful job controls").
 *
 * With exactly one active job, the strip may show state-valid controls
 * addressed to that job's opaque id. With zero or two-or-more active jobs,
 * the strip must not guess a target: it shows idle or aggregate progress and
 * sends the user to the job panel for per-job control. There is no
 * "kind" that carries a control without a job id attached, by construction.
 *
 * "Active" is `isActiveJob` from `aggregate.ts` — the same predicate the
 * progress aggregate uses, so the strip can never claim a single target while
 * the bar is summing a different set. Which controls are valid is
 * `controlsFor` from `controls.ts` (recovered `Queued` jobs get
 * `resumeRecovered`, never `resume`); this module does not re-derive either.
 */
import type { JobInfo } from "../generated/api";
import { isActiveJob } from "./aggregate";
import { controlsFor, type JobAction } from "./controls";

export type ActivityStripTarget =
  | { kind: "idle" }
  | { kind: "single"; jobId: number; controls: readonly JobAction[] }
  | { kind: "aggregate"; activeCount: number };

/** The jobs the strip speaks for — terminal jobs are not among them. */
export function activeJobs(jobs: readonly JobInfo[]): JobInfo[] {
  return jobs.filter((job) => isActiveJob(job.state));
}

/**
 * Jobs that finished with failures and have not been acknowledged.
 *
 * `isActiveJob` calls `CompletedWithErrors` terminal, which is right for
 * progress arithmetic — an errored job contributes nothing to a percentage.
 * It was wrong for the strip: with no running job the strip read "Queue idle"
 * while a failed job sat in the panel, and `controlsFor` returns
 * `["showErrors"]` for that state, so the one control that opens the failure
 * list was unreachable by construction. queue-ui requires that "errors ...
 * remain visible and actionable"; one click into the job panel is not that.
 * Found by the group-02 review (finding 4), fixed here rather than deferred.
 */
export function erroredJobs(jobs: readonly JobInfo[]): JobInfo[] {
  // `Failed` belongs here too: a job that failed outright is at least as
  // worth surfacing as one that finished with some errors, and matching only
  // `CompletedWithErrors` left a hard failure invisible — the strip read
  // "Queue idle" with nothing anywhere to say the work did not happen.
  // Found by the task 3.4 sweep, immediately after this function was added.
  return jobs.filter((job) => job.state === "CompletedWithErrors" || job.state === "Failed");
}

export function activityStripTarget(jobs: readonly JobInfo[]): ActivityStripTarget {
  const active = activeJobs(jobs);
  if (active.length === 0) {
    // Nothing running, but a failure still needs somewhere to be seen. One
    // errored job addresses its own controls exactly like one active job;
    // several go to the panel, because the strip must not guess which failure
    // an unlabelled control means — the same rule as the aggregate case.
    const errored = erroredJobs(jobs);
    const [failed] = errored;
    if (errored.length === 1 && failed) {
      return { kind: "single", jobId: failed.id, controls: controlsFor(failed) };
    }
    if (errored.length > 1) {
      return { kind: "aggregate", activeCount: errored.length };
    }
    return { kind: "idle" };
  }
  // The one active job, which is not necessarily `jobs[0]`: the opaque id
  // travels with the controls so a Pause can never land on another job.
  const [job] = active;
  if (active.length === 1 && job) {
    return { kind: "single", jobId: job.id, controls: controlsFor(job) };
  }
  return { kind: "aggregate", activeCount: active.length };
}
