/**
 * Presentation helpers for retained folder space-usage scans (`WindowResult.usage`).
 *
 * Core owns every byte total, share (`share_bps`), state, and progress counter.
 * This module only formats those wire values for the Size column and pane footer.
 */
import type { Row, UsageEntry, UsageWindow } from "../generated/api";
import { formatBytes, formatSize } from "./format";

export interface UsageCellView {
  text: string;
  spinning: boolean;
  muted: boolean;
  sharePercent: number | null;
}

function sharePercentOf(shareBps: number | null | undefined): number | null {
  if (shareBps == null || !Number.isFinite(shareBps)) return null;
  return Math.max(0, Math.min(100, shareBps / 100));
}

/**
 * Format one listing row's Size cell when space usage is active.
 *
 * When `entry` is absent (no active scan or a row outside the scan), falls
 * back to plain {@link formatSize} with no share bar or spinner.
 */
export function formatUsageCell(
  row: Row,
  entry: UsageEntry | null | undefined,
): UsageCellView {
  if (entry == null) {
    return {
      text: formatSize(row),
      spinning: false,
      muted: false,
      sharePercent: null,
    };
  }

  const sharePercent = sharePercentOf(entry.share_bps);
  switch (entry.state) {
    case "queued":
      return {
        text: "queued",
        spinning: false,
        muted: true,
        sharePercent: null,
      };
    case "scanning":
      return {
        text: formatBytes(entry.bytes),
        spinning: true,
        muted: false,
        sharePercent: null,
      };
    case "incomplete":
      return {
        text: `≥ ${formatBytes(entry.bytes)}`,
        spinning: false,
        muted: true,
        sharePercent: null,
      };
    case "excluded":
      return {
        text: "excluded",
        spinning: false,
        muted: true,
        sharePercent: null,
      };
    case "stale":
      return {
        text: `~${formatBytes(entry.bytes)}`,
        spinning: false,
        muted: false,
        sharePercent,
      };
    case "done":
      return {
        text: entry.approximate ? `~${formatBytes(entry.bytes)}` : formatBytes(entry.bytes),
        spinning: false,
        muted: false,
        sharePercent,
      };
  }
}

/**
 * Format the pane footer's space-usage summary:
 * `"n / m folders · scanned hh:mm"` (or `"scanning"` while running), with an
 * explicit notice when the 1M-record cap omitted subfolder detail.
 */
export function formatUsageFooter(
  usage: UsageWindow | null | undefined,
): string | null {
  if (usage == null) return null;

  const progress = `${usage.subfolders_done} / ${usage.subfolders_total} folders`;
  let status: string;
  if (usage.scan === "running") {
    status = "scanning";
  } else if (usage.scan === "cancelled") {
    status = "cancelled";
  } else if (usage.finished_at != null) {
    const date = new Date(usage.finished_at);
    if (Number.isNaN(date.getTime())) {
      status = "scanned";
    } else {
      const hh = String(date.getHours()).padStart(2, "0");
      const mm = String(date.getMinutes()).padStart(2, "0");
      status = `scanned ${hh}:${mm}`;
    }
  } else {
    status = "scanned";
  }

  const parts = [progress, status];
  if (!usage.detail_retained) {
    parts.push("detail not retained");
  }
  return parts.join(" · ");
}
