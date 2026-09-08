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

export function activityStripTarget(jobs: readonly JobInfo[]): ActivityStripTarget {
  const active = activeJobs(jobs);
  if (active.length === 0) {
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
