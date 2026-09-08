/**
 * Workspace-global activity chrome: queue progress, the state-valid controls
 * for a single active job, and the one-step undo.
 *
 * The caller supplies the authoritative `Query::Undo` result and command
 * callback. This component owns presentation only; it never derives a slot
 * from jobs or pane focus.
 *
 * Who the inline controls address is `activityStripTarget` — one active job
 * means controls carrying that job's opaque id, two or more means aggregate
 * progress and the job panel. The strip never guesses a target, so there is
 * no unaddressed global Pause here (queue-ui spec: "Reference activity strip
 * preserves truthful job controls"). Dispatch goes back out through
 * `onJobAction` to the same `queue.runJobAction` route the job panel uses.
 */
import { For, Show } from "solid-js";

import type { JobInfo, UndoInfo } from "../generated/api";
import { PHOSPHOR_VIEWBOX, phosphorPaths } from "../icons/phosphor";
import { formatBytes } from "../panel/format";
import { aggregateProgress, type AggregateProgress } from "./aggregate";
import { canActivateUndo, undoPresentation } from "./activityRow";
import { activityStripTarget } from "./activityStripTargeting";
import {
  operationSummary,
  stateNote,
  verbIconRole,
  type VerbIconRole,
} from "./activitySummary";
import type { JobAction } from "./controls";

/**
 * The vendored glyph for each verb role (`activitySummary.ts` picks the role).
 *
 * `trash` and `rename` deliberately share the generic file glyph: the identity
 * set has no trash or rename artwork, and authoring one here would add another
 * hand-matched SVG to the eight already awaiting upstream verification
 * (deferral `02-1-toolbar-frame`). The ROLES are still distinguished in the
 * model, so vendoring a real `trash.svg` later is a one-line change here rather
 * than a hunt through the component. The wording carries the distinction in the
 * meantime — a trash job reads "Moving to Trash", not "Trash".
 */
const VERB_GLYPH: Record<VerbIconRole, string> = {
  copy: phosphorPaths.copy,
  move: phosphorPaths.arrowRight,
  trash: phosphorPaths.file,
  mkdir: phosphorPaths.folderPlus,
  rename: phosphorPaths.file,
  generic: phosphorPaths.file,
};


export interface ActivityRowProps {
  jobs: JobInfo[];
  panelOpen: boolean;
  undo: UndoInfo | undefined;
  onTogglePanel: () => void;
  onUndo: () => void;
  /** Run a control against the addressed job — the job panel's dispatch route. */
  onJobAction: (jobId: number, action: JobAction) => void;
}

function formatRatio(done: number, total: number): string {
  if (total <= 0) return "—";
  const pct = Math.min(100, Math.round((done / total) * 100));
  return `${pct}%`;
}

/** The determinate percentage, or undefined while the total is unknown. */
function percentOf(agg: AggregateProgress): string | undefined {
  if (agg.kind === "bytes" || agg.kind === "items") {
    return formatRatio(agg.done, agg.total);
  }
  return undefined;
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

/** What the strip counts to the right of the track for one job. */
function amountFor(agg: AggregateProgress): string {
  switch (agg.kind) {
    case "bytes":
      return `${formatBytes(agg.done)} of ${formatBytes(agg.total)}`;
    case "items":
      return `${agg.done} of ${agg.total} items`;
    case "indeterminate":
      return "Size unknown";
    case "idle":
      return "";
  }
}

function barWidth(agg: AggregateProgress): string | undefined {
  if (agg.kind === "bytes" || agg.kind === "items") {
    if (agg.total <= 0) return "0%";
    return `${Math.min(100, (agg.done / agg.total) * 100)}%`;
  }
  return undefined;
}

function actionLabel(action: JobAction): string {
  switch (action) {
    case "pause":
      return "Pause";
    case "resume":
      return "Resume";
    case "resumeRecovered":
      return "Resume";
    case "cancel":
      return "Cancel";
    case "showErrors":
      return "Errors";
    case "reopenConflict":
      return "Conflict";
  }
}

function actionGlyph(action: JobAction): string {
  switch (action) {
    case "pause":
      return phosphorPaths.pause;
    case "resume":
    case "resumeRecovered":
      return phosphorPaths.caretRight;
    case "cancel":
      return phosphorPaths.close;
    case "showErrors":
    case "reopenConflict":
      return phosphorPaths.warning;
  }
}

export function ActivityRow(props: ActivityRowProps) {
  const aggregate = () => aggregateProgress(props.jobs);
  const target = () => activityStripTarget(props.jobs);
  const single = () => {
    const t = target();
    return t.kind === "single" ? t : undefined;
  };
  const many = () => {
    const t = target();
    return t.kind === "aggregate" ? t : undefined;
  };
  // Resolve by the target's own opaque id, not `activeJobs[0]`: the strip's
  // single state now also covers a job that finished WITH ERRORS, which is
  // terminal to `isActiveJob` and would never appear in that list.
  const singleJob = () => {
    const addressed = single();
    if (!addressed) return undefined;
    return props.jobs.find((job) => job.id === addressed.jobId);
  };
  const undo = () => undoPresentation(props.undo);

  return (
    <div
      class="activity-row"
      classList={{
        "activity-row--idle": target().kind === "idle",
        "activity-row--single": target().kind === "single",
        "activity-row--aggregate": target().kind === "aggregate",
      }}
      data-testid="global-activity-row"
      data-activity={target().kind}
    >
      <button
        type="button"
        class="activity-row__progress"
        classList={{
          "activity-row__progress--open": props.panelOpen,
          // Idle means the STRIP has nothing addressed, not that the
          // aggregate has no percentage. A job that finished with errors is
          // terminal, so it contributes nothing to `aggregateProgress` — it
          // was drawing an idle track under a real, addressed failure.
          "activity-row__progress--idle": target().kind === "idle",
          "activity-row__progress--indeterminate": aggregate().kind === "indeterminate",
        }}
        aria-expanded={props.panelOpen}
        aria-controls="job-panel"
        onClick={() => props.onTogglePanel()}
      >
        <Show when={singleJob()}>
          {(job) => (
            <>
              <svg
                class="activity-row__verb"
                viewBox={PHOSPHOR_VIEWBOX}
                fill="currentColor"
                aria-hidden="true"
              >
                <path d={VERB_GLYPH[verbIconRole(job().verb)]} />
              </svg>
              <span class="activity-row__summary" title={operationSummary(job())}>
                {operationSummary(job())}
              </span>
              <Show when={stateNote(job())}>
                {(note) => <span class="activity-row__state">{note()}</span>}
              </Show>
            </>
          )}
        </Show>
        <Show when={many()}>
          {(busy) => (
            <span class="activity-row__summary">
              {busy().activeCount} jobs · open the panel to act on one
            </span>
          )}
        </Show>
        <span class="activity-row__track" aria-hidden="true">
          <Show when={aggregate().kind === "indeterminate"}>
            <span class="activity-row__bar activity-row__bar--indeterminate" />
          </Show>
          <Show when={aggregate().kind === "bytes" || aggregate().kind === "items"}>
            <span class="activity-row__bar" style={{ width: barWidth(aggregate()) }}>
              <Show when={single() && percentOf(aggregate())}>
                {(pct) => <span class="activity-row__percent">{pct()}</span>}
              </Show>
            </span>
          </Show>
        </span>
        <span class="activity-row__label">
          {single() ? amountFor(aggregate()) : labelFor(aggregate())}
        </span>
      </button>

      <Show when={single()}>
        {(addressed) => (
          <div class="activity-row__controls">
            <For each={addressed().controls}>
              {(action) => (
                <button
                  type="button"
                  class="activity-row__control"
                  classList={{ "activity-row__control--danger": action === "cancel" }}
                  data-action={action}
                  data-job-id={addressed().jobId}
                  aria-label={`${actionLabel(action)} job ${addressed().jobId}`}
                  onClick={() => props.onJobAction(addressed().jobId, action)}
                >
                  <svg viewBox={PHOSPHOR_VIEWBOX} fill="currentColor" aria-hidden="true">
                    <path d={actionGlyph(action)} />
                  </svg>
                  <span>{actionLabel(action)}</span>
                </button>
              )}
            </For>
          </div>
        )}
      </Show>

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
