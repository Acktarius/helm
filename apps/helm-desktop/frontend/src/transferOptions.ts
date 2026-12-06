import type { TransferFilter, VerifyAvailability } from "./generated/api";

export const SPEED_LIMIT_RANGE = "Use 64 KB/s to 100 GB/s, or type off.";
export const VERIFY_LABEL = "Verify copies";
export const VERIFY_HELP = "Read each copied file back and compare it before it replaces anything. Copies take about twice as long.";
export const GLOBAL_LIMIT_LABEL = "Speed limit for all transfers";
export const GLOBAL_LIMIT_HELP = "Caps the combined speed of all copies and moves. Applies at once to running transfers.";

export function parseSpeedLimit(text: string): { value: number | null } | { error: string } {
  const input = text.trim();
  if (input.toLowerCase() === "off") return { value: null };
  const match = /^\+?(\d+)([kmg])?$/i.exec(input);
  if (!match) return { error: "Enter bytes per second with an optional K, M or G suffix, or type off." };
  const power = match[2] ? "kmg".indexOf(match[2].toLowerCase()) + 1 : 0;
  const rate = Number(match[1]) * 1024 ** power;
  return rate >= 64 * 1024 && rate <= 100 * 1024 ** 3 ? { value: rate } : { error: SPEED_LIMIT_RANGE };
}

export function speedLimitText(rate: number | null | undefined): string {
  if (rate == null) return "No limit";
  for (const [unit, scale] of [["GB", 1024 ** 3], ["MB", 1024 ** 2], ["KB", 1024]] as const) {
    if (rate % scale === 0) return `${rate / scale} ${unit}/s`;
  }
  return `${rate} B/s`;
}

export function filterText(filter: TransferFilter): string {
  const show = (patterns: string[] | undefined, fallback: string) =>
    patterns?.length ? patterns.map(pattern => /\s/.test(pattern) ? JSON.stringify(pattern) : pattern).join(", ") : fallback;
  return `Include files: ${show(filter.include, "all")} · Exclude files: ${show(filter.exclude_files, "none")} · Exclude folders: ${show(filter.exclude_folders, "none")}`;
}

export function verifyUnavailable(availability: VerifyAvailability | null | undefined): string | undefined {
  if (availability == null || availability === "Available") return undefined;
  return availability.Unavailable.reason === "StagedReadbackUnsupported"
    ? "This destination cannot read a staged copy back."
    : "Verification is unavailable until the destination is ready.";
}
