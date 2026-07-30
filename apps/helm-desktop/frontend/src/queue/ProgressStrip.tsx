/**
 * Always-on queue progress strip.
 *
 * Aggregate comes from {@link aggregateProgress} over `Query::Jobs` results.
 * Click opens the job panel shell (group 5 fills the list UI).
 */
import { Show } from "solid-js";

import { aggregateProgress, type AggregateProgress } from "./aggregate";
import type { JobInfo } from "../generated/api";

export interface ProgressStripProps {
  jobs: JobInfo[];
  panelOpen: boolean;
  onTogglePanel: () => void;
}

function formatRatio(done: number, total: number): string {
  if (total <= 0) return "—";
  const pct = Math.min(100, Math.round((done / total) * 100));
  return `${pct}%`;
}

function labelFor(agg: AggregateProgress): string {
  switch (agg.kind) {
    case "idle":
      return "Queue idle";
    case "bytes":
      return `Queue ${formatRatio(agg.done, agg.total)}`;
    case "items":
      return `Queue ${formatRatio(agg.done, agg.total)} · items`;
    case "indeterminate":
      return "Queue working…";
  }
}

function barWidth(agg: AggregateProgress): string | undefined {
  if (agg.kind === "bytes" || agg.kind === "items") {
    if (agg.total <= 0) return "0%";
    return `${Math.min(100, (agg.done / agg.total) * 100)}%`;
  }
  return undefined;
}

export function ProgressStrip(props: ProgressStripProps) {
  const agg = () => aggregateProgress(props.jobs);

  return (
    <button
      type="button"
      class="progress-strip"
      classList={{
        "progress-strip--open": props.panelOpen,
        "progress-strip--idle": agg().kind === "idle",
        "progress-strip--indeterminate": agg().kind === "indeterminate",
      }}
      aria-expanded={props.panelOpen}
      aria-controls="job-panel"
      onClick={() => props.onTogglePanel()}
    >
      <span class="progress-strip__track" aria-hidden="true">
        <Show when={agg().kind === "indeterminate"}>
          <span class="progress-strip__bar progress-strip__bar--indeterminate" />
        </Show>
        <Show when={agg().kind === "bytes" || agg().kind === "items"}>
          <span class="progress-strip__bar" style={{ width: barWidth(agg()) }} />
        </Show>
      </span>
      <span class="progress-strip__label">{labelFor(agg())}</span>
    </button>
  );
}
