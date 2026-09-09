/**
 * Bounded Files-tab presentation for the transfer details dialog.
 * `FileOutcomeRow` has no transferred-byte fields — current-file bytes come
 * only from `Observation.current_item` when the paths match.
 *
 * Runtime caller: `TransferDetails.tsx` Files/Issues tabs.
 */
import type { CurrentItem, FileOutcomeRow, FileOutcomeWindow } from "../generated/api";
import { formatBytes } from "../panel/format";

export const MAX_FILE_OUTCOME_WINDOW_LEN = 128;
export const FILE_OUTCOME_PAGE_SIZE = 50;

function basename(path: string): string {
  const segments = path.split(/[/\\]+/).filter((segment) => segment.length > 0);
  return segments[segments.length - 1] ?? path;
}

function rowPath(row: FileOutcomeRow): string | undefined {
  if (row === "Expired") return undefined;
  if ("Pending" in row) return row.Pending.path;
  return row.Settled.path;
}

export function fileOutcomeName(row: FileOutcomeRow): string {
  const path = rowPath(row);
  return path ? basename(path) : "—";
}

function succeededLabel(verb: string): string {
  if (verb === "copy") return "Copied";
  if (verb === "move") return "Moved";
  return "Done";
}

function transferringLabel(verb: string): string {
  if (verb === "copy") return "Copying";
  if (verb === "move") return "Moving";
  return "Working";
}

export function fileOutcomeState(
  row: FileOutcomeRow,
  opts: { verb: string; currentPath?: string },
): string {
  if (row === "Expired") return "Expired";
  if ("Pending" in row) {
    return opts.currentPath === row.Pending.path ? transferringLabel(opts.verb) : "Waiting";
  }
  switch (row.Settled.result) {
    case "Succeeded":
      return succeededLabel(opts.verb);
    case "Skipped":
      return "Skipped";
    case "Failed":
      return "Failed";
  }
}

export function fileOutcomeTransferred(row: FileOutcomeRow, current?: CurrentItem): string {
  if (!current || current.total === "Unknown" || current.transferred === "Unknown") return "—";
  const path = rowPath(row);
  if (path !== current.path) return "—";
  return `${formatBytes(current.transferred.Known)} / ${formatBytes(current.total.Known)}`;
}

export function retainedRangeText(page: FileOutcomeWindow): string {
  return `${page.rows.length} of ${page.total} loaded · retained from ${page.retained_from}`;
}

export function filesTabLabel(total: number): string {
  return `Files ${total}`;
}

export function issuesTabLabel(total: number): string {
  return `Issues ${total}`;
}

export function hasMoreFileOutcomes(page: FileOutcomeWindow): boolean {
  return page.rows.length < page.total;
}
