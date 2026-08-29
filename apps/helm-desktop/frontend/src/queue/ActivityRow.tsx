/**
 * Workspace-global activity chrome: queue progress and the one-step undo.
 *
 * The caller supplies the authoritative `Query::Undo` result and command
 * callback. This component owns presentation only; it never derives a slot
 * from jobs or pane focus.
 */
import { Show } from "solid-js";

import type { JobInfo, UndoInfo } from "../generated/api";
import { PHOSPHOR_VIEWBOX, phosphorPaths } from "../icons/phosphor";
import { aggregateProgress, type AggregateProgress } from "./aggregate";
import { canActivateUndo, undoPresentation } from "./activityRow";

export interface ActivityRowProps {
  jobs: JobInfo[];
  panelOpen: boolean;
  undo: UndoInfo | undefined;
  onTogglePanel: () => void;
  onUndo: () => void;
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

export function ActivityRow(props: ActivityRowProps) {
  const aggregate = () => aggregateProgress(props.jobs);
  const undo = () => undoPresentation(props.undo);

  return (
    <div class="activity-row" data-testid="global-activity-row">
      <button
        type="button"
        class="activity-row__progress"
        classList={{
          "activity-row__progress--open": props.panelOpen,
          "activity-row__progress--idle": aggregate().kind === "idle",
          "activity-row__progress--indeterminate": aggregate().kind === "indeterminate",
        }}
        aria-expanded={props.panelOpen}
        aria-controls="job-panel"
        onClick={() => props.onTogglePanel()}
      >
        <span class="activity-row__track" aria-hidden="true">
          <Show when={aggregate().kind === "indeterminate"}>
            <span class="activity-row__bar activity-row__bar--indeterminate" />
          </Show>
          <Show when={aggregate().kind === "bytes" || aggregate().kind === "items"}>
            <span class="activity-row__bar" style={{ width: barWidth(aggregate()) }} />
          </Show>
        </span>
        <span class="activity-row__label">{labelFor(aggregate())}</span>
      </button>

      <span class="activity-row__undo-control">
        <button
          type="button"
          class="activity-row__undo-button"
          classList={{ "activity-row__undo-button--ready": undo().enabled }}
          data-testid="global-undo"
          aria-disabled={!undo().enabled}
          aria-label={undo().explanation}
          aria-describedby="global-undo-explanation"
          title={undo().explanation}
          onClick={() => {
            if (canActivateUndo(props.undo)) props.onUndo();
          }}
        >
          <svg viewBox={PHOSPHOR_VIEWBOX} fill="currentColor" aria-hidden="true">
            <path d={phosphorPaths.arrowCounterClockwise} />
          </svg>
        </button>
        <span
          id="global-undo-explanation"
          class="activity-row__undo-tooltip"
          role="tooltip"
        >
          {undo().explanation}
        </span>
      </span>
    </div>
  );
}
