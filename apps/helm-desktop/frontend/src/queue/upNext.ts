/**
 * "Queued · Up next" — OPERATIONS.md, Controls and states: only when
 * execution order is genuinely known; otherwise plain "Queued".
 *
 * `queueOrdering.ts`'s `splitQueue` mirrors `Engine::queue_window`'s Active
 * ordering exactly: needs-decision, recovered-awaiting-resume, running,
 * paused, then plain queued, ties broken by stable submission order (that
 * module's own doc comment records this was verified against the engine
 * source). This module reads one further fact confirmed by the same source
 * read: `Engine::start_next`/`start_ready` pick the next job to run by
 * scanning the engine's job map — a `BTreeMap<u64, JobRecord>`, so iteration
 * is ascending-id order, which is submission order since ids come from a
 * monotonic counter — for the first `startable` record (plain `Queued`, not
 * `awaiting_resume`, not already running). That is the *same* scan order as
 * the Active window's queued group. So the first plain-Queued job in Active
 * order is not a guessed position; it is literally the job the engine will
 * start next. A recovered job awaiting resume never qualifies here even
 * though it sorts earlier in Active order — it needs an explicit resume
 * command and `startable` excludes it, so it is not what "up next" promises.
 */
import type { JobInfo } from "../generated/api";
import { splitQueue } from "./queueOrdering";

/** The id of the first plain-Queued job in Active order, or undefined when none. */
export function upNextJobId(jobs: readonly JobInfo[]): number | undefined {
  const { active } = splitQueue(jobs);
  return active.find((job) => job.state === "Queued" && !job.awaiting_resume)?.id;
}
