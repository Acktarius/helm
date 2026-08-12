import type { WindowResult } from "../generated/api";

/** Match copy derived only from the committed filter and displayed bounded window. */
export function filterMatchStatus(committedFilter: string | null, window: WindowResult | null): string {
  return committedFilter != null && committedFilter.length > 0 && window != null
    ? `${window.total} matches`
    : "";
}

/** Pure duplicate gate: the callback runs exactly once per changed message. */
export function createStatusController(write: (message: string) => void) {
  let current = "";
  let work = 0;
  return {
    publish(message: string): boolean {
      if (message === current) return false;
      current = message;
      work += 1;
      write(message);
      return true;
    },
    workCount: () => work,
  };
}
