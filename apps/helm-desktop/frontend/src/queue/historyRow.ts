/**
 * Presentation for one History row — OPERATIONS.md "Expanded queue":
 * "History ... Show outcome, destination when known, finish time and
 * Details; history rows need no full progress controls."
 *
 * `headline`/`destination` reuse the same already-tested pure helpers the
 * band uses for terminal jobs (`bandText.ts`'s `headline`,
 * `routeDestination.ts`'s route — never `parked_on`, which is the conflict
 * target).
 *
 * `finishTime` renders `JobInfo.finish_time` — wall-clock milliseconds since
 * the Unix epoch, written by `helm-ops`'s `Shared::note_order` the moment a
 * job settles in this session and mapped onto the wire by `helm-core`'s
 * `to_api_job_info`/`to_api_finish_time` — as a local time. `"Time
 * unavailable"` is reserved for the genuinely honest gap design decision 1
 * names: "legacy records without a finish timestamp" — a job recovered from
 * a journal written before this field existed, which `JobRecord::recovered`
 * leaves `None` rather than inventing a value from the recovery time. It is
 * no longer shown for every row.
 */
import type { JobInfo, Observation } from "../generated/api";
import { headline } from "./bandText";
import { routeDestination } from "./routeDestination";

export interface HistoryRowPresentation {
  headline: string;
  destination: string;
  finishTime: string;
}

/**
 * `finish_time` as `Intl`'s locale-aware hour:minute — the reader's own
 * local wall clock, matching what "finished at 14:32" means to them, not a
 * fixed zone. No seconds: History is a finished-first list, not a stopwatch.
 */
function formatFinishTime(finishTimeMs: number): string {
  return new Date(finishTimeMs).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
}

export function historyRowPresentation(
  job: JobInfo,
  observation?: Observation,
): HistoryRowPresentation {
  return {
    headline: headline(job, observation),
    destination: routeDestination(observation),
    finishTime: job.finish_time == null ? "Time unavailable" : formatFinishTime(job.finish_time),
  };
}
