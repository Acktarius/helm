/**
 * Shared size/date formatting for listing rows — the panel grid and the
 * find-overlay hit list render the same `Row` DTO, so both format through
 * these helpers rather than drifting into two conventions.
 */
import type { Row } from "../generated/api";

/**
 * Format a byte count for the size column.
 *
 * Directories always render as "—", never as a number. See FINDING-1 in this
 * change's `findings.md`: `Row.size` documents a directory as `0` until
 * `select.toggle_size` computes a recursive size, but `LocalProvider` passes
 * the provider's raw metadata through, which on ext4 is the 4096-byte inode
 * size. The wire carries no flag distinguishing the two, so a frontend cannot
 * tell a *computed* directory size from an inode size — and "4.0 KB" beside
 * every folder reads as content size to a user deciding what to copy.
 *
 * Showing nothing is the only honest option until the contract can say which
 * it is. This is deliberately not worked around by guessing (e.g. treating
 * 4096 as "probably an inode"), because that would be the frontend inventing
 * a semantic the API declined to provide.
 */
export function formatSize(row: Row): string {
  if (row.is_dir) {
    return "—";
  }
  return formatBytes(row.size);
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let value = bytes / 1024;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${value < 10 ? value.toFixed(1) : Math.round(value)} ${units[unit]}`;
}

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"] as const;

/** Format provider mtime from the generated Row DTO; absent metadata stays honest. */
export function formatModified(mtime: number | null | undefined): string {
  if (mtime == null) return "—";
  const date = new Date(mtime * 1000);
  if (Number.isNaN(date.getTime())) return "—";
  const day = String(date.getDate()).padStart(2, "0");
  const month = MONTHS[date.getMonth()];
  const year = date.getFullYear();
  const hours = String(date.getHours()).padStart(2, "0");
  const minutes = String(date.getMinutes()).padStart(2, "0");
  return `${day} ${month} ${year} ${hours}:${minutes}`;
}
