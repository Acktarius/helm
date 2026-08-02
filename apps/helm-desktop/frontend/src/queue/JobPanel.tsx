/**
 * Expandable job panel — every job's id, kind, state, progress, destination,
 * and state-gated controls. CompletedWithErrors is distinct and loads JobErrors.
 */
import { For, Show } from "solid-js";

import type { JobErrorWindow, JobInfo } from "../generated/api";
import {
  controlsFor,
  destinationSummary,
  formatProgress,
  type JobAction,
} from "./controls";

export interface JobPanelProps {
  open: boolean;
  jobs: JobInfo[];
  remainingParked: number;
  errorsFor: (id: number) => JobErrorWindow | undefined;
  onAction: (job: JobInfo, action: JobAction) => void;
}

/**
 * The empty job-queue icon — a checkmark tray, following the same inline-SVG
 * idiom `FilePanel`'s `EntryIcon` uses (no icon library, no emoji): "the
 * queue is clear" rather than "nothing to see here".
 */
function EmptyQueueIcon() {
  return (
    <svg
      class="empty-state__icon"
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      stroke-width="1.1"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <path d="M2 6.5 3.6 2.5h8.8L14 6.5" />
      <path d="M2 6.5h3.2l.7 1.6h4.2l.7-1.6H14V12.5a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1Z" />
    </svg>
  );
}

function actionLabel(action: JobAction): string {
  switch (action) {
    case "pause":
      return "Pause";
    case "resume":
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

export function JobPanel(props: JobPanelProps) {
  return (
    <Show when={props.open}>
      <aside id="job-panel" class="job-panel" aria-label="Job queue">
        <Show when={props.remainingParked > 0}>
          <p class="job-panel__badge" role="status">
            {props.remainingParked} parked conflict
            {props.remainingParked === 1 ? "" : "s"}
          </p>
        </Show>
        <Show
          when={props.jobs.length > 0}
          fallback={
            <div class="empty-state">
              <EmptyQueueIcon />
              <p class="empty-state__title">Queue is empty</p>
              <p class="empty-state__hint">
                Copy, move, or delete a file to see it appear here.
              </p>
            </div>
          }
        >
          <ul class="job-panel__list">
            <For each={props.jobs}>
              {(job) => {
                const actions = () => controlsFor(job);
                const errors = () => props.errorsFor(job.id);
                return (
                  <li
                    class="job-panel__row"
                    classList={{
                      "job-panel__row--errors": job.state === "CompletedWithErrors",
                      "job-panel__row--parked": job.state === "AwaitingDecision",
                      "job-panel__row--queued": job.state === "Queued",
                    }}
                    data-job-id={job.id}
                    data-job-state={job.state}
                  >
                    <div class="job-panel__meta">
                      <span class="job-panel__id">#{job.id}</span>
                      <span class="job-panel__verb">{job.verb}</span>
                      <span class="job-panel__state">{job.state}</span>
                      <span class="job-panel__progress">{formatProgress(job.progress)}</span>
                      <span class="job-panel__dest" title={destinationSummary(job)}>
                        {destinationSummary(job)}
                      </span>
                    </div>
                    <div class="job-panel__actions">
                      <For each={actions()}>
                        {(action) => (
                          <button
                            type="button"
                            class="job-panel__btn"
                            data-action={action}
                            onClick={() => props.onAction(job, action)}
                          >
                            {actionLabel(action)}
                          </button>
                        )}
                      </For>
                    </div>
                    <Show when={errors()}>
                      {(window_) => (
                        <ul class="job-panel__errors" aria-label={`Errors for job ${job.id}`}>
                          <For each={window_().errors}>
                            {(err) => (
                              <li>
                                {err.path}: {err.reason}
                              </li>
                            )}
                          </For>
                          <Show when={window_().total > window_().errors.length}>
                            <li>… {window_().total} total</li>
                          </Show>
                        </ul>
                      )}
                    </Show>
                  </li>
                );
              }}
            </For>
          </ul>
        </Show>
      </aside>
    </Show>
  );
}
