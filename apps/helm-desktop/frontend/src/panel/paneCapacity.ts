import type { PaneCapacity } from "../generated/api";
import { formatBinaryBytes } from "./paneLocations";

export interface PaneCapacityPresentation {
  state: "known" | "unavailable";
  totalBytes: number | null;
  availableBytes: number | null;
  usedBytes: number | null;
  usedRatio: number | null;
  usedCopy: string | null;
  freeCopy: string | null;
  wideCopy: string;
  narrowCopy: string;
  meterText: string | null;
}

export function paneCapacityPresentation(capacity?: PaneCapacity | null): PaneCapacityPresentation {
  if (capacity == null) {
    return {
      state: "unavailable",
      totalBytes: null,
      availableBytes: null,
      usedBytes: null,
      usedRatio: null,
      usedCopy: null,
      freeCopy: null,
      wideCopy: "Space unavailable",
      narrowCopy: "Space unavailable",
      meterText: null,
    };
  }

  const totalBytes = capacity.total_bytes;
  const availableBytes = capacity.available_bytes;
  const usedBytes = Math.max(0, totalBytes - availableBytes);
  const usedRatio = totalBytes > 0 ? Math.min(1, usedBytes / totalBytes) : null;
  const usedCopy = formatBinaryBytes(usedBytes);
  const freeCopy = formatBinaryBytes(availableBytes);
  const totalCopy = formatBinaryBytes(totalBytes);

  return {
    state: "known",
    totalBytes,
    availableBytes,
    usedBytes,
    usedRatio,
    usedCopy: `${usedCopy} used`,
    freeCopy: `${freeCopy} free`,
    wideCopy: `${usedCopy} used · ${freeCopy} free`,
    narrowCopy: `${freeCopy} free`,
    meterText: usedRatio == null ? null : `${usedCopy} used, ${freeCopy} free, ${totalCopy} total`,
  };
}
