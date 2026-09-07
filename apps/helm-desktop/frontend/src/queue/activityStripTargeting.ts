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
 * NOT YET IMPLEMENTED — group-1 red half of the red/green cycle; the real
 * projection (and its wiring into `ActivityRow.tsx`) lands in group 2
 * (tasks.md 2.4). The throw exists only so the test file compiles against a
 * real shape.
 */
import type { JobInfo } from "../generated/api";
import type { JobAction } from "./controls";

export type ActivityStripTarget =
  | { kind: "idle" }
  | { kind: "single"; jobId: number; controls: readonly JobAction[] }
  | { kind: "aggregate"; activeCount: number };

export function activityStripTarget(_jobs: readonly JobInfo[]): ActivityStripTarget {
  throw new Error("activity strip single/multi-job targeting is not implemented yet (group 2)");
}
