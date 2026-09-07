import type { PaneCapacity } from "../generated/api";
import { formatBytes } from "./format";

export interface PaneCapacityPresentation {
  state: "known" | "pending" | "unavailable";
  totalBytes: number | null;
  availableBytes: number | null;
  usedBytes: number | null;
  usedRatio: number | null;
  usedCopy: string | null;
  freeCopy: string | null;
  totalCopy: string | null;
  wideCopy: string;
  narrowCopy: string;
  meterText: string | null;
}

export function paneCapacityPresentation(
  capacity?: PaneCapacity | null,
  pending = false,
): PaneCapacityPresentation {
  if (capacity == null) {
    const copy = pending ? "Checking space…" : "Space unavailable";
    return {
      state: pending ? "pending" : "unavailable",
      totalBytes: null,
      availableBytes: null,
      usedBytes: null,
      usedRatio: null,
      usedCopy: null,
      freeCopy: null,
      totalCopy: null,
      wideCopy: copy,
      narrowCopy: copy,
      meterText: null,
    };
  }

  const totalBytes = capacity.total_bytes;
  const availableBytes = capacity.available_bytes;
  const usedBytes = Math.max(0, totalBytes - availableBytes);
  const usedRatio = totalBytes > 0 ? Math.min(1, usedBytes / totalBytes) : null;
  const usedCopy = formatBytes(usedBytes);
  const freeCopy = formatBytes(availableBytes);
  const totalCopy = formatBytes(totalBytes);

  return {
    state: "known",
    totalBytes,
    availableBytes,
    usedBytes,
    usedRatio,
    usedCopy: `${usedCopy} used`,
    freeCopy: `${freeCopy} free`,
    totalCopy,
    wideCopy: `${freeCopy} free of ${totalCopy}`,
    narrowCopy: `${freeCopy} free`,
    meterText: usedRatio == null ? null : `${usedCopy} used, ${freeCopy} free, ${totalCopy} total`,
  };
}

export interface PaneCapacityHydration {
  hydrate: () => Promise<void>;
  settle: () => void;
  reportFailure: (error: unknown) => void;
}

/** Run the one startup probe without letting its failure abort desktop startup. */
export async function runPaneCapacityHydration(options: PaneCapacityHydration): Promise<void> {
  try {
    await options.hydrate();
  } catch (error) {
    options.reportFailure(error);
  } finally {
    options.settle();
  }
}
