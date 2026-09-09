/**
 * Truthful presentation for the job-addressed transfer details dialog —
 * OPERATIONS.md "Transfer details dialog". Percents, paths, counts and
 * timing are derived from `Observation` (and `JobInfo` counters that
 * Observation names), never from the current panes or `parked_on`.
 *
 * Runtime caller: `TransferDetails.tsx`, mounted from `main.tsx`.
 */
import type { JobInfo, Observation, RouteSummary } from "../generated/api";
import { formatBytes } from "../panel/format";
import { bytesText, headline } from "./bandText";

export const OVERALL_PROGRESS_LABEL = "Overall progress";
export const CURRENT_FILE_TRACK_LABEL = "Current file";

export type DetailsTrackKind = "known" | "indeterminate" | "omitted";

export interface DetailsTrack {
  kind: DetailsTrackKind;
  label: string;
  percent?: number;
  bytesText?: string;
  name?: string;
  phaseNote?: string;
}

export interface RouteLeg {
  path: string;
}

export interface DetailsPresentation {
  title: string;
  stateLabel: string;
  from?: RouteLeg;
  to?: RouteLeg;
  overall: DetailsTrack;
  currentFile: DetailsTrack;
  outcomeCounts?: string;
  speed?: string;
  remaining?: string;
  elapsed?: string;
}

function basename(path: string): string {
  const segments = path.split(/[/\\]+/).filter((segment) => segment.length > 0);
  return segments[segments.length - 1] ?? path;
}

function capitalize(value: string): string {
  if (value.length === 0) return value;
  return value[0]!.toUpperCase() + value.slice(1);
}

function gerund(verb: string): string {
  if (verb.endsWith("e") && !verb.endsWith("ee")) return `${verb.slice(0, -1)}ing`;
  return `${verb}ing`;
}

export function overallPercent(job: JobInfo, observation: Observation | undefined): number | undefined {
  if (!observation || observation.total === "Unknown") return undefined;
  const total = observation.total.Known;
  if (total <= 0) return undefined;
  const done = observation.unit === "Bytes" ? job.progress.bytes_done : job.progress.items_done;
  return Math.min(100, Math.round((done / total) * 100));
}

export function currentFilePercent(observation: Observation | undefined): number | undefined {
  const item = observation?.current_item;
  if (!item || item.total === "Unknown" || item.transferred === "Unknown") return undefined;
  if (item.total.Known <= 0) return undefined;
  return Math.min(100, Math.round((item.transferred.Known / item.total.Known) * 100));
}

function routeLegs(route: RouteSummary | undefined): { from?: RouteLeg; to?: RouteLeg } {
  if (!route) return {};
  if ("Transfer" in route) {
    return { from: { path: route.Transfer.sources.representative }, to: { path: route.Transfer.destination } };
  }
  if ("Rename" in route) {
    return { from: { path: route.Rename.from }, to: { path: route.Rename.to } };
  }
  if ("MultiRename" in route) {
    return {
      from: { path: route.MultiRename.pairs.representative },
      to: { path: route.MultiRename.representative_to },
    };
  }
  if ("Remove" in route) {
    return { from: { path: route.Remove.targets.representative } };
  }
  if ("Create" in route) {
    return { to: { path: route.Create.path } };
  }
  return {};
}

function detailsTitle(job: JobInfo, observation: Observation | undefined): string {
  const verb = capitalize(gerund(job.verb));
  if (!observation) return verb;
  const route = observation.route;
  if ("Transfer" in route) {
    const count = route.Transfer.sources.count;
    const dest = basename(route.Transfer.destination);
    const unit = count === 1 ? "file" : "files";
    return `${verb} ${count} ${unit} to ${dest}`;
  }
  if ("Rename" in route) return `${verb} ${basename(route.Rename.from)}`;
  if ("Remove" in route) {
    const count = route.Remove.targets.count;
    return `${verb} ${count} ${count === 1 ? "item" : "items"}`;
  }
  if ("Create" in route) return `${verb} ${basename(route.Create.path)}`;
  if ("MultiRename" in route) {
    const count = route.MultiRename.pairs.count;
    return `${verb} ${count} ${count === 1 ? "item" : "items"}`;
  }
  return verb;
}

function formatClock(ms: number): string {
  const totalSeconds = Math.round(ms / 1000);
  if (totalSeconds < 60) return `${totalSeconds} sec`;
  const totalMinutes = Math.round(totalSeconds / 60);
  if (totalMinutes < 60) return `${totalMinutes} min`;
  return `${Math.round(totalMinutes / 60)} hr`;
}

function suppressSpeedEta(job: JobInfo): boolean {
  return job.state === "Paused" || job.state === "AwaitingDecision";
}

function outcomeCountsText(job: JobInfo, observation: Observation): string | undefined {
  const outcomes = observation.file_outcomes;
  if (!outcomes.split_known) return "Unavailable";
  const total = outcomes.succeeded + outcomes.skipped + outcomes.failed + outcomes.pending;
  const noun = job.verb === "copy" || job.verb === "move" ? "files copied" : "items";
  return `${outcomes.succeeded} of ${total} ${noun}`;
}

function currentFileBytes(observation: Observation): string | undefined {
  const item = observation.current_item;
  if (!item) return undefined;
  if (item.total === "Unknown" || item.transferred === "Unknown") return "Size unknown";
  return `${formatBytes(item.transferred.Known)} of ${formatBytes(item.total.Known)}`;
}

export function detailsPresentation(
  job: JobInfo,
  observation: Observation | undefined,
): DetailsPresentation {
  const percent = overallPercent(job, observation);
  const filePercent = currentFilePercent(observation);
  const legs = routeLegs(observation?.route);
  const overall: DetailsTrack = {
    label: OVERALL_PROGRESS_LABEL,
    kind: observation == null ? "omitted" : percent == null ? "indeterminate" : "known",
    percent: percent,
    bytesText: observation ? bytesText(job, observation) : undefined,
  };

  const finalizing = observation?.phase === "Finalizing";
  const currentFile: DetailsTrack = {
    label: CURRENT_FILE_TRACK_LABEL,
    kind: observation?.current_item == null && !finalizing ? "omitted" : filePercent == null ? "indeterminate" : "known",
    percent: filePercent,
    bytesText: observation ? currentFileBytes(observation) : undefined,
    name: finalizing ? undefined : observation?.current_item ? basename(observation.current_item.path) : undefined,
    phaseNote: finalizing ? "Finalizing…" : undefined,
  };

  let speed: string | undefined;
  let remaining: string | undefined;
  let elapsed: string | undefined;
  if (!observation) {
    elapsed = "Unavailable";
  } else {
    elapsed = observation.timing.elapsed === "Unavailable"
      ? "Unavailable"
      : formatClock(observation.timing.elapsed.KnownMs);
    if (!suppressSpeedEta(job) && observation.unit === "Bytes") {
      if (observation.timing.rate_bytes_per_sec != null) {
        speed = `${formatBytes(observation.timing.rate_bytes_per_sec)}/s`;
      } else if (job.state === "Running") {
        speed = "Calculating…";
      }
      if (observation.timing.eta_ms != null) {
        remaining = `About ${formatClock(observation.timing.eta_ms)}`;
      } else if (job.state === "Running" && observation.timing.rate_bytes_per_sec == null) {
        remaining = "Calculating…";
      }
    }
  }

  return {
    title: detailsTitle(job, observation),
    stateLabel: headline(job, observation),
    from: legs.from,
    to: legs.to,
    overall,
    currentFile,
    outcomeCounts: observation ? outcomeCountsText(job, observation) : undefined,
    speed,
    remaining,
    elapsed,
  };
}

/** Writes the path the dialog already displays — VPath never carries a password. */
export async function copyDisplayedPath(
  path: string,
  writeText: (text: string) => Promise<void> = (text) => navigator.clipboard.writeText(text),
): Promise<void> {
  await writeText(path);
}
